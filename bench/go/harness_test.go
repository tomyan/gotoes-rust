package main

import (
	"context"
	"encoding/json"
	"testing"
	"time"

	"github.com/gotoesdev/gotoes"
)

// The cases of crates/gotoes-bench's stats and quote tests, so that both
// harnesses are known to sum up and append alike, and short runs of the
// measurements on the Go memory store. Run with go test; the gate does not
// run them.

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
		{[]int64{7}, 7, 7, 7},
	} {
		got, _ := summarise(c.samples)
		if got.Median != c.median || got.P90 != c.p90 || got.P99 != c.p99 {
			t.Errorf("%v: got %+v", c.samples, got)
		}
	}
	if _, ok := summarise(nil); ok {
		t.Error("a summary of no samples")
	}
	two := make([]int64, 0, 200)
	for i := int64(1); i <= 200; i++ {
		two = append(two, i)
	}
	if got, _ := summarise(two); got != (Summary{Count: 200, Median: 100, P90: 180, P99: 198, Max: 200}) {
		t.Errorf("200 samples: %+v", got)
	}
	if got, _ := summarise([]int64{-5, 3, -20, 1}); got.Count != 4 || got.Max != 3 {
		t.Errorf("below zero: %+v", got)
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
	if got := signedNanos(later, later); got != 0 {
		t.Errorf("equal: %d", got)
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
	if got := [4]string{numbered(0).Carrier, numbered(1).Carrier, numbered(2).Carrier, numbered(3).Carrier}; got != [4]string{"acme", "swift", "parcelco", "acme"} {
		t.Errorf("carriers %v", got)
	}
	params := quoteParams(12)
	if params.AggregateID != "delivery-12" || params.Namespace != "quotes" || params.AggregateType != "delivery" || params.Owner != "" || params.ID != "" || params.Payload != numbered(12) {
		t.Errorf("quote %+v", params)
	}
	if batch := batchParams(20, 10); len(batch.Events) != 10 || batch.Events[0].AggregateID != "delivery-20" {
		t.Errorf("batch %+v", batch)
	}
	if len(batchParams(0, 100).Events) != 100 || len(batchParams(5, 0).Events) != 0 {
		t.Error("batch sizes")
	}
}

// started is a started Go memory store with QuoteReceived registered.
func started(t *testing.T) gotoes.EventStore {
	t.Helper()
	registry := gotoes.NewTypeRegistry()
	if err := registerQuote(registry); err != nil {
		t.Fatal(err)
	}
	made, err := newStore(context.Background(), "memory", "", registry)
	if err != nil {
		t.Fatal(err)
	}
	t.Cleanup(made.close)
	return made.store
}

func TestMeasureAppendsCountsOnlyTheCountedCalls(t *testing.T) {
	for _, size := range []int{1, 10} {
		store := started(t)
		samples, err := measureAppends(context.Background(), embedded(store), size, 3, 5)
		if err != nil || len(samples) != 5 {
			t.Fatalf("size %d: %d samples, %v", size, len(samples), err)
		}
		last, err := store.AddEvent(context.Background(), quoteParams(99999))
		if err != nil || last != int64(8*size+1) {
			t.Errorf("size %d: %d events appended before, %v", size, last-1, err)
		}
	}
}

func TestMeasureLiveCountsEachDeliveryAndTheLastOfEachEvent(t *testing.T) {
	store := started(t)
	measured, err := measureLive(context.Background(), embedded(store), 3, 1, 4)
	if err != nil {
		t.Fatal(err)
	}
	if len(measured.each) != 12 || len(measured.last) != 4 {
		t.Fatalf("%d and %d samples", len(measured.each), len(measured.last))
	}
	for event, last := range measured.last {
		group := measured.each[event*3 : event*3+3]
		if last != max(group[0], group[1], group[2]) {
			t.Errorf("event %d: last %d of %v", event, last, group)
		}
	}
	// One warm-up, four counted and the uncounted last.
	next, err := store.AddEvent(context.Background(), quoteParams(99999))
	if err != nil || next != 7 {
		t.Errorf("%d events appended, %v", next-1, err)
	}
}
