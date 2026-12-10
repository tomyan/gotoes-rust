// Command benchlatency is the Go harness for the latency measurements of
// PLAN.md phase H: append latency, one event at a time and in batches of
// 10 and 100, and live-delivery latency to one and to ten streams, on the
// Go memory store and on PostgreSQL, each embedded and through the Go HTTP
// server and its client. It runs the cases of crates/gotoes-bench in the
// same order and writes the same lines of JSON to standard output.
//
//	go run . [-appends N] [-deliveries N] [-warmup N] [-postgres-host DIR] [...]
package main

import (
	"context"
	"encoding/json"
	"flag"
	"fmt"
	"os"
	"time"

	"github.com/gotoesdev/gotoes"
	"github.com/gotoesdev/gotoes/internal/eventserver"
)

var pid = os.Getpid()

type plan struct{ appends, deliveries, warmup int }

func main() {
	var p plan
	flag.IntVar(&p.appends, "appends", 2000, "appends counted in each append case")
	flag.IntVar(&p.deliveries, "deliveries", 1000, "events whose deliveries are counted in each live case")
	flag.IntVar(&p.warmup, "warmup", 100, "calls made first in each case and not counted")
	host := flag.String("postgres-host", "", "the directory of the cluster's socket; without it only the memory store is measured")
	port := flag.Int("postgres-port", 5432, "the cluster's port")
	user := flag.String("postgres-user", "postgres", "the cluster's user")
	flag.Parse()
	if p.appends < 1 || p.deliveries < 1 || p.warmup < 0 {
		fmt.Fprintln(os.Stderr, "benchlatency: the counts must be above zero, the warm-up not below")
		os.Exit(2)
	}
	stores := []string{"memory"}
	connStr := ""
	if *host != "" {
		stores = append(stores, "postgres")
		connStr = fmt.Sprintf("host=%s port=%d user=%s dbname=postgres sslmode=disable connect_timeout=5", *host, *port, *user)
	}
	for _, kind := range stores {
		if err := runStore(context.Background(), kind, connStr, p); err != nil {
			fmt.Fprintf(os.Stderr, "benchlatency: %v\n", err)
			os.Exit(1)
		}
	}
}

// The cases in the order they run, as in crates/gotoes-bench/src/run.rs.
var cases = []struct {
	name string
	size int // events a call for an append case
	live int // streams for a live case
}{
	{"append-1", 1, 0},
	{"append-10", 10, 0},
	{"append-100", 100, 0},
	{"live-1", 0, 1},
	{"live-10", 0, 10},
}

// caseDeadline bounds one case, its store's start, schema and table
// included: the longest, 2100 batches of 100 events on PostgreSQL, takes
// about 30 to 40 s; ten minutes means it will not end.
const caseDeadline = 10 * time.Minute

// runStore runs every case on a store of kind: embedded, then through the
// HTTP server with live streams over SSE, then the live cases through the
// client's long-polling stream, then the live cases embedded with payloads
// kept encoded (embedded-raw), which Go's store then delivers undecoded as
// the Rust stores do. A case the transport cannot make (a batch
// through the Go client) writes no line. A failed long-poll case writes a
// line naming its error; any other failure ends the run.
func runStore(ctx context.Context, kind, connStr string, p plan) error {
	for _, transport := range []string{"embedded", "http", "http-longpoll", "embedded-raw"} {
		for _, c := range cases {
			liveOnly := transport == "http-longpoll" || transport == "embedded-raw"
			if (transport == "http" && c.size > 1) || (liveOnly && c.live == 0) {
				continue
			}
			caseCtx, cancel := context.WithTimeout(ctx, caseDeadline)
			err := runCase(caseCtx, kind, connStr, transport, c.name, c.size, c.live, p)
			cancel()
			if err != nil && transport == "http-longpoll" {
				// The long-polling client sometimes loses an event (TIDY.md,
				// "2026-12-10, slice H3"): the failure is written as a line
				// of its own, and the run goes on.
				err = writeFailure(kind, transport, c.name, err)
			}
			if err != nil {
				return fmt.Errorf("%s %s %s: %w", kind, transport, c.name, err)
			}
		}
	}
	return nil
}

func runCase(ctx context.Context, kind, connStr, transport, name string, size, live int, p plan) error {
	registry := eventserver.NewFlexibleTypeRegistry()
	if transport == "embedded" {
		registry = gotoes.NewTypeRegistry()
		if err := registerQuote(registry); err != nil {
			return err
		}
	}
	store, err := newStore(ctx, kind, connStr, registry)
	if err != nil {
		return err
	}
	defer store.close()
	t := embedded(store.store)
	if transport == "embedded-raw" {
		t = embeddedRaw(store.store)
	}
	if transport == "http" || transport == "http-longpoll" {
		base, stop, err := serve(store.store)
		if err != nil {
			return err
		}
		defer stop()
		t = overHTTP(base)
		if transport == "http-longpoll" {
			t = longPolled(base)
		}
	}
	if live == 0 {
		samples, err := measureAppends(ctx, t, size, p.warmup, p.appends)
		if err != nil {
			return err
		}
		return write(kind, transport, name, samples)
	}
	measured, err := measureLive(ctx, t, live, p.warmup, p.deliveries)
	if err != nil {
		return err
	}
	if err := write(kind, transport, name, measured.each); err != nil || live == 1 {
		return err
	}
	return write(kind, transport, name+"-last", measured.last)
}

// writeFailure writes, as a line of JSON, that a case failed and why.
func writeFailure(kind, transport, name string, failure error) error {
	line, err := json.Marshal(map[string]any{
		"harness":   "go",
		"store":     kind,
		"transport": transport,
		"case":      name,
		"error":     failure.Error(),
	})
	if err != nil {
		return err
	}
	_, err = fmt.Println(string(line))
	return err
}

// write writes the summary of samples as a line of JSON, with the names
// and figures crates/gotoes-bench writes.
func write(kind, transport, name string, samples []int64) error {
	summary, ok := summarise(samples)
	if !ok {
		return fmt.Errorf("a case made no samples")
	}
	line, err := json.Marshal(map[string]any{
		"harness":   "go",
		"store":     kind,
		"transport": transport,
		"case":      name,
		"count":     summary.Count,
		"median_ns": summary.Median,
		"p90_ns":    summary.P90,
		"p99_ns":    summary.P99,
		"max_ns":    summary.Max,
	})
	if err != nil {
		return err
	}
	_, err = fmt.Println(string(line))
	return err
}
