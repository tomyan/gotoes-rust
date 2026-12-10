package main

import (
	"bufio"
	"context"
	"database/sql"
	"encoding/json"
	"errors"
	"fmt"
	"net"
	"net/http"
	"strconv"
	"strings"
	"sync/atomic"
	"time"

	_ "github.com/lib/pq"

	"github.com/gotoesdev/gotoes"
	"github.com/gotoesdev/gotoes/authorise"
	"github.com/gotoesdev/gotoes/internal/eventclient"
	"github.com/gotoesdev/gotoes/internal/eventserver"
	"github.com/gotoesdev/gotoes/memorystore"
	"github.com/gotoesdev/gotoes/postgresstore"
	"github.com/gotoesdev/gotoes/sse"
)

// The stores measured: a memory store or a PostgreSQL store, used embedded
// or through the Go HTTP server and its client on a loopback port in this
// process. Each case has a store of its own, new and started.

// target is one store reached one way: what a case calls.
type target struct {
	// single appends one event.
	single func(ctx context.Context, params gotoes.EventParams) (int64, error)
	// batch appends a batch; nil when the way the store is reached has no
	// batch append.
	batch func(ctx context.Context, batch gotoes.WorkflowEventBatch) ([]int64, error)
	// read reads one live stream from now and sends what it yields to
	// arrivals until ctx ends.
	read func(ctx context.Context, stream int, arrivals chan<- arrival)
}

// opened is a new store, its close, and the registry it decodes with.
type opened struct {
	store gotoes.EventStore
	close func()
}

// newStore makes a new started store of kind "memory" or "postgres" with
// registry. A Postgres store is on a new table of the cluster at connStr.
func newStore(ctx context.Context, kind, connStr string, registry gotoes.TypeRegistry) (opened, error) {
	if kind == "memory" {
		store := memorystore.New(registry)
		if err := store.Start(ctx); err != nil {
			return opened{}, fmt.Errorf("a memory store did not start: %w", err)
		}
		return opened{store: store, close: func() { _ = store.Close() }}, nil
	}
	db, err := sql.Open("postgres", connStr)
	if err != nil {
		return opened{}, fmt.Errorf("cannot open PostgreSQL: %w", err)
	}
	table := fmt.Sprintf("bench_go_%d_%d", pid, tables.Add(1)-1)
	if err := postgresstore.ApplySchema(ctx, db, table); err != nil {
		_ = db.Close()
		return opened{}, fmt.Errorf("table %s: %w", table, err)
	}
	store, err := postgresstore.NewWithTable(db, connStr, registry, table)
	if err != nil {
		_ = db.Close()
		return opened{}, fmt.Errorf("a PostgreSQL store: %w", err)
	}
	if err := store.Start(ctx); err != nil {
		_ = db.Close()
		return opened{}, fmt.Errorf("a PostgreSQL store did not start: %w", err)
	}
	return opened{store: store, close: func() { _ = store.Close(); _ = db.Close() }}, nil
}

var tables atomic.Int64

// embeddedRaw is store called in this process with each payload encoded
// and its schema type named (eventserver.RawEventPayload), as the HTTP
// server stores it. A store whose registry is
// eventserver.NewFlexibleTypeRegistry then delivers the stored JSON without
// decoding it into QuoteReceived, as the Rust stores deliver theirs.
func embeddedRaw(store gotoes.EventStore) target {
	t := embedded(store)
	t.single = func(ctx context.Context, params gotoes.EventParams) (int64, error) {
		raw, err := rawParams(params)
		if err != nil {
			return 0, err
		}
		return store.AddEvent(ctx, raw)
	}
	t.batch = nil
	return t
}

// embedded is store called in this process.
func embedded(store gotoes.EventStore) target {
	return target{
		single: store.AddEvent,
		batch:  store.AddEventBatch,
		read: func(ctx context.Context, stream int, arrivals chan<- arrival) {
			events := store.QueryEvents(ctx, []gotoes.Filter{{Namespace: namespace}}, gotoes.QueryOptions{FromNow: true, Stream: true})
			defer events.Close()
			if !send(ctx, arrivals, openedArrival(stream)) {
				return
			}
			for {
				evt, state, err := events.Next(ctx)
				at := time.Now()
				switch {
				case err != nil:
					send(ctx, arrivals, arrival{stream: stream, err: fmt.Errorf("stream %d failed: %w", stream, err), at: at})
					return
				case state.Done:
					send(ctx, arrivals, arrival{stream: stream, err: fmt.Errorf("stream %d ended", stream), at: at})
					return
				}
				if !send(ctx, arrivals, arrival{stream: stream, seq: evt.Metadata.Seq, at: at}) {
					return
				}
			}
		},
	}
}

// send sends a to arrivals, and reports false once ctx has ended.
func send(ctx context.Context, arrivals chan<- arrival, a arrival) bool {
	select {
	case arrivals <- a:
		return a.err == nil
	case <-ctx.Done():
		return false
	}
}

// heartbeat is the SSE heartbeat interval: the Rust server's default, 15 s
// (StreamSettings::DEFAULT_HEARTBEAT). Go's handler has no default.
const heartbeat = 15 * time.Second

// serve serves store on a loopback port: the HTTP server of
// internal/eventserver at /events, and the sse package's handler at
// /stream, granting the store's default owner's quotes and streaming from
// now. It returns the base URL and the server's stop.
func serve(store gotoes.EventStore) (string, func(), error) {
	streams, err := sse.NewHandler(sse.Config[string]{
		Store:      store,
		Subscriber: func(*http.Request) (string, error) { return "bench", nil },
		ReadScope: authorise.ReadScopeResolverFunc[string](func(context.Context, string) (authorise.ReadGrant[string], error) {
			return authorise.ReadGrant[string]{Filters: []gotoes.Filter{{Owners: []string{"default"}, Namespace: namespace}}}, nil
		}),
		Heartbeat: heartbeat,
		MarshalData: func(event gotoes.Event) ([]byte, error) {
			if raw, ok := event.Data.(*eventserver.RawEventPayload); ok {
				return raw.Data, nil
			}
			return json.Marshal(event.Data)
		},
		QueryOptions: gotoes.QueryOptions{FromNow: true},
	})
	if err != nil {
		return "", nil, err
	}
	events := eventserver.New(store)
	mux := http.NewServeMux()
	mux.Handle("/events", events)
	mux.Handle("/events/", events)
	mux.Handle("/stream", streams)
	listener, err := net.Listen("tcp", "127.0.0.1:0")
	if err != nil {
		return "", nil, err
	}
	server := &http.Server{Handler: mux}
	go func() { _ = server.Serve(listener) }()
	return "http://" + listener.Addr().String(), func() { _ = server.Close() }, nil
}

// overHTTP is the store served at base, reached through
// internal/eventclient, with live streams read from the sse handler.
func overHTTP(base string) target {
	client := eventclient.New(base)
	return target{
		single: func(ctx context.Context, params gotoes.EventParams) (int64, error) {
			raw, err := rawParams(params)
			if err != nil {
				return 0, err
			}
			return client.AddEvent(ctx, raw)
		},
		read: func(ctx context.Context, stream int, arrivals chan<- arrival) {
			err := readSSE(ctx, base+"/stream", stream, arrivals)
			send(ctx, arrivals, arrival{stream: stream, err: fmt.Errorf("stream %d: %w", stream, err), at: time.Now()})
		},
	}
}

// longPolled is overHTTP with live streams read by internal/eventclient's
// long-polling stream, the only live stream the Go client has. That
// stream starts after SinceSequence and does not read FromNow; each case's
// store is new, so after 0 is from now.
func longPolled(base string) target {
	client := eventclient.New(base)
	t := overHTTP(base)
	t.read = func(ctx context.Context, stream int, arrivals chan<- arrival) {
		after := int64(0)
		events := client.QueryEvents(ctx, []gotoes.Filter{{Namespace: namespace}}, gotoes.QueryOptions{Stream: true, SinceSequence: &after})
		defer events.Close()
		if !send(ctx, arrivals, openedArrival(stream)) {
			return
		}
		for {
			evt, state, err := events.Next(ctx)
			at := time.Now()
			switch {
			case err != nil:
				send(ctx, arrivals, arrival{stream: stream, err: fmt.Errorf("stream %d failed: %w", stream, err), at: at})
				return
			case state.Done:
				send(ctx, arrivals, arrival{stream: stream, err: fmt.Errorf("stream %d ended", stream), at: at})
				return
			case evt.Metadata.Seq == 0:
				// A poll that ended with no event: the client polls again.
				continue
			}
			if !send(ctx, arrivals, arrival{stream: stream, seq: evt.Metadata.Seq, at: at}) {
				return
			}
		}
	}
	return t
}

// readSSE reads the event stream at url, sending each event's sequence
// (its id) as the blank line that ends its frame is read. It returns why
// the stream stopped.
func readSSE(ctx context.Context, url string, stream int, arrivals chan<- arrival) error {
	request, err := http.NewRequestWithContext(ctx, http.MethodGet, url, nil)
	if err != nil {
		return err
	}
	request.Header.Set("Accept", "text/event-stream")
	response, err := http.DefaultClient.Do(request)
	if err != nil {
		return err
	}
	defer response.Body.Close()
	if response.StatusCode != http.StatusOK {
		return fmt.Errorf("status %d", response.StatusCode)
	}
	// The handler sends its headers once the store's query has returned.
	if !send(ctx, arrivals, openedArrival(stream)) {
		return errors.New("stopped")
	}
	lines := bufio.NewReader(response.Body)
	id := ""
	for {
		line, err := lines.ReadString('\n')
		if err != nil {
			return err
		}
		line = strings.TrimSuffix(line, "\n")
		switch {
		case line == "" && id != "":
			at := time.Now()
			seq, err := strconv.ParseInt(id, 10, 64)
			if err != nil {
				return fmt.Errorf("id %q: %w", id, err)
			}
			if !send(ctx, arrivals, arrival{stream: stream, seq: seq, at: at}) {
				return errors.New("stopped")
			}
			id = ""
		case strings.HasPrefix(line, "id: "):
			id = strings.TrimPrefix(line, "id: ")
		}
	}
}
