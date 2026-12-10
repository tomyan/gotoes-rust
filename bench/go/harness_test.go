package main

import (
	"encoding/json"
	"testing"
	"time"
)

// The same cases as crates/gotoes-bench's stats and quote tests, so that
// both harnesses are known to sum up and append alike. Run with go test.

func TestSummaryOfAHundredSamplesOutOfOrder(t *testing.T) {
	samples := make([]int64, 0, 100)
	for i := 0; i < 100; i++ {
		samples = append(samples, int64((i*37)%100+1))
	}
	got, ok := summarise(samples)
	want := Summary{Count: 100, Median: 50, P90: 90, P99: 99, Max: 100}
	if !ok || got != want {
		t.Fatalf("got %+v, want %+v", got, want)
	}
}

func TestSummaryRanksAreRoundedUp(t *testing.T) {
	for _, c := range []struct {
		samples          []int64
		median, p90, p99 int64
	}{
		{[]int64{70, 10, 60, 20, 50, 30, 40}, 40, 70, 70},
		{[]int64{11, 10, 9, 8, 7, 6, 5, 4, 3, 2, 1}, 6, 10, 11},
		{[]int64{-5, 3, -20, 1}, -5, 3, 3},
	} {
		got, _ := summarise(c.samples)
		if got.Median != c.median || got.P90 != c.p90 || got.P99 != c.p99 {
			t.Errorf("%v: got %+v", c.samples, got)
		}
	}
	if _, ok := summarise(nil); ok {
		t.Error("a summary of no samples")
	}
}

func TestSignedNanos(t *testing.T) {
	earlier := time.Now()
	later := earlier.Add(250 * time.Microsecond)
	if got := signedNanos(earlier, later); got != 250_000 {
		t.Errorf("forwards: %d", got)
	}
	if got := signedNanos(later, earlier); got != -250_000 {
		t.Errorf("backwards: %d", got)
	}
}

func TestQuoteJSONIsTheRustHarnessText(t *testing.T) {
	data, err := json.Marshal(numbered(4))
	if err != nil {
		t.Fatal(err)
	}
	want := `{"quote_id":"quote-4","carrier":"swift","service":"next-day","price_pence":1148,"currency":"GBP","collection_postcode":"LS1 4AP","delivery_postcode":"M1 1AE"}`
	if string(data) != want {
		t.Errorf("got %s", data)
	}
	prices := [5]uint32{numbered(0).PricePence, numbered(1).PricePence, numbered(135).PricePence, numbered(136).PricePence, numbered(5001).PricePence}
	if prices != [5]uint32{1000, 1037, 5995, 1032, 1037} {
		t.Errorf("prices %v", prices)
	}
	params := quoteParams(12)
	if params.AggregateID != "delivery-12" || params.Namespace != "quotes" || params.AggregateType != "delivery" {
		t.Errorf("quote %+v", params)
	}
	if batch := batchParams(20, 10); len(batch.Events) != 10 || batch.Events[0].AggregateID != "delivery-20" {
		t.Errorf("batch %+v", batch)
	}
}
