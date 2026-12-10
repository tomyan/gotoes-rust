package main

import (
	"context"
	"fmt"
	"time"
)

// Live-delivery latency, as crates/gotoes-bench/src/live.rs measures it:
// the time from an append's return to the appended event's arrival on each
// live stream that was open, from now, before the append was made. Each
// stream is read by a goroutine of its own, which takes the time as soon as
// its stream yields an event. No event is appended until every stream's
// query has returned, so has fixed where it starts (through the sse
// handler, once the response's headers are read; the long-polling client
// asks for nothing before its first Next, so its reader reports at once,
// and it starts after sequence 0, so it delivers every event appended).
// Every stream must then deliver every event appended. The events are
// appended one at a time, each livePause after every stream has delivered
// the one before. One more event is appended after the last counted one and
// not counted, so that a second delivery or an error after the last counted
// event is seen.

const (
	// openDeadline is how long the streams' queries have to return.
	openDeadline = 10 * time.Second
	// deliveryDeadline is how long every stream has to deliver an event.
	deliveryDeadline = 5 * time.Second
	// livePause is the wait before each append of a live case, which gives
	// each reader time to ask for its next event.
	livePause = 2 * time.Millisecond
)

// arrival is what a stream's reader reports, and when: that its query
// returned (opened), an event the stream yielded, or the error or end it
// yielded instead.
type arrival struct {
	stream int
	opened bool
	seq    int64
	err    error
	at     time.Time
}

// openedArrival is the report that stream's query has returned.
func openedArrival(stream int) arrival {
	return arrival{stream: stream, opened: true, at: time.Now()}
}

// deliveries are a live case's samples, in nanoseconds from an append's
// return: each stream's delivery of each event, and each event's last.
type deliveries struct {
	each []int64
	last []int64
}

// measureLive opens streams live streams from now through t, then appends
// warmup, then count, then one more quote, waiting livePause before each,
// and measures each event's delivery on every stream; only the count events
// are counted.
func measureLive(ctx context.Context, t target, streams, warmup, count int) (deliveries, error) {
	ctx, cancel := context.WithCancel(ctx)
	defer cancel()
	arrivals := make(chan arrival, 1<<16)
	for stream := 0; stream < streams; stream++ {
		go t.read(ctx, stream, arrivals)
	}
	if err := queried(arrivals, streams, time.Now().Add(openDeadline)); err != nil {
		return deliveries{}, err
	}
	var result deliveries
	for n := 0; n <= warmup+count; n++ {
		time.Sleep(livePause)
		samples, err := deliver(ctx, t, arrivals, streams, n)
		if err != nil {
			return deliveries{}, err
		}
		if n >= warmup && n < warmup+count {
			last := samples[0]
			for _, sample := range samples {
				last = max(last, sample)
			}
			result.last = append(result.last, last)
			result.each = append(result.each, samples...)
		}
	}
	return result, nil
}

// deliver appends quote n and returns, for each stream, the time from the
// append's return to the event's arrival.
func deliver(ctx context.Context, t target, arrivals <-chan arrival, streams int, n int) ([]int64, error) {
	params := quoteParams(n)
	callCtx, cancel := context.WithTimeout(ctx, callDeadline)
	defer cancel()
	seq, err := t.single(callCtx, params)
	returned := time.Now()
	if err != nil {
		return nil, fmt.Errorf("an append failed: %w", err)
	}
	deadline := returned.Add(deliveryDeadline)
	delivered := make([]bool, streams)
	samples := make([]int64, 0, streams)
	for len(samples) < streams {
		a, ok := nextArrival(arrivals, deadline)
		if !ok {
			return nil, fmt.Errorf("sequence %d was not delivered to every stream within %s", seq, deliveryDeadline)
		}
		if a.err != nil {
			return nil, a.err
		}
		if a.opened {
			return nil, fmt.Errorf("stream %d reported its opening twice", a.stream)
		}
		if a.seq != seq || delivered[a.stream] {
			return nil, fmt.Errorf("stream %d delivered sequence %d while sequence %d was awaited", a.stream, a.seq, seq)
		}
		delivered[a.stream] = true
		samples = append(samples, signedNanos(returned, a.at))
	}
	return samples, nil
}

// queried waits until the query of every stream has returned. It fails
// when a stream yields anything first, since nothing has been appended.
func queried(arrivals <-chan arrival, streams int, deadline time.Time) error {
	opened := make([]bool, streams)
	for !all(opened) {
		a, ok := nextArrival(arrivals, deadline)
		if !ok {
			return fmt.Errorf("the live streams did not open within %s", openDeadline)
		}
		if a.err != nil {
			return a.err
		}
		if !a.opened {
			return fmt.Errorf("stream %d delivered sequence %d before any append", a.stream, a.seq)
		}
		opened[a.stream] = true
	}
	return nil
}

// nextArrival is the next arrival before deadline, and false when there is
// none by then.
func nextArrival(arrivals <-chan arrival, deadline time.Time) (arrival, bool) {
	timer := time.NewTimer(time.Until(deadline))
	defer timer.Stop()
	select {
	case a := <-arrivals:
		return a, true
	case <-timer.C:
		return arrival{}, false
	}
}

func all(flags []bool) bool {
	for _, flag := range flags {
		if !flag {
			return false
		}
	}
	return true
}
