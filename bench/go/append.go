package main

import (
	"context"
	"fmt"
	"time"
)

// callDeadline is how long one call may take, as
// crates/gotoes-bench/src/deadline.rs's CALL_DEADLINE: the largest sample
// measured was under one second; thirty seconds means the store, the
// server or the cluster has stopped answering. Each call's context is made
// before its clock starts.
const callDeadline = 30 * time.Second

// measureAppends returns the duration in nanoseconds of each of count
// appends of size events to t, after warmup appends made the same way and
// not counted, as crates/gotoes-bench/src/append.rs does. A size of 1
// appends with AddEvent, any other with AddEventBatch. The events are made
// before the clock starts. Each call must return as many sequences as it
// appended, each above the last returned before it.
func measureAppends(ctx context.Context, t target, size, warmup, count int) ([]int64, error) {
	samples := make([]int64, 0, count)
	last := int64(0)
	for call := 0; call < warmup+count; call++ {
		var sequences []int64
		var took int64
		var err error
		callCtx, cancel := context.WithTimeout(ctx, callDeadline)
		if size == 1 {
			params := quoteParams(call)
			started := time.Now()
			var seq int64
			seq, err = t.single(callCtx, params)
			took = int64(time.Since(started))
			sequences = []int64{seq}
		} else {
			batch := batchParams(call*size, size)
			started := time.Now()
			sequences, err = t.batch(callCtx, batch)
			took = int64(time.Since(started))
		}
		cancel()
		if err != nil {
			return nil, fmt.Errorf("an append failed: %w", err)
		}
		if last, err = checkSequences(last, sequences, size); err != nil {
			return nil, err
		}
		if call >= warmup {
			samples = append(samples, took)
		}
	}
	return samples, nil
}

// checkSequences returns the last of sequences when they are size
// sequences each above the one before, the first above last.
func checkSequences(last int64, sequences []int64, size int) (int64, error) {
	if len(sequences) != size {
		return 0, fmt.Errorf("an append of %d events returned %d sequences", size, len(sequences))
	}
	for _, seq := range sequences {
		if seq <= last {
			return 0, fmt.Errorf("an append returned sequence %d after %d", seq, last)
		}
		last = seq
	}
	return last, nil
}
