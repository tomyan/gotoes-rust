package main

import (
	"math"
	"sort"
	"time"
)

// Summary is a case's samples summed up in nanoseconds, as the Rust harness
// (crates/gotoes-bench/src/stats.rs) sums them up.
type Summary struct {
	Count  int
	Median int64
	P90    int64
	P99    int64
	Max    int64
}

// summarise returns the summary of samples, and false when there are none.
// Each percentile is by the nearest-rank method: the sample at rank
// ceil(p / 100 * n) of the n samples sorted in ascending order, counting
// from 1.
func summarise(samples []int64) (Summary, bool) {
	if len(samples) == 0 {
		return Summary{}, false
	}
	sorted := append([]int64(nil), samples...)
	sort.Slice(sorted, func(i, j int) bool { return sorted[i] < sorted[j] })
	return Summary{
		Count:  len(sorted),
		Median: nearestRank(sorted, 50),
		P90:    nearestRank(sorted, 90),
		P99:    nearestRank(sorted, 99),
		Max:    sorted[len(sorted)-1],
	}, true
}

func nearestRank(sorted []int64, percent int) int64 {
	rank := (percent*len(sorted) + 99) / 100
	if rank < 1 {
		rank = 1
	}
	return sorted[rank-1]
}

// signedNanos is the time from from to to in nanoseconds: below zero when
// to is before from. Both carry the monotonic clock reading time.Now gives.
func signedNanos(from, to time.Time) int64 {
	d := to.Sub(from)
	if d == math.MinInt64 {
		return math.MinInt64 + 1
	}
	return int64(d)
}
