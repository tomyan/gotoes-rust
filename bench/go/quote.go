package main

import (
	"encoding/json"
	"fmt"

	"github.com/gotoesdev/gotoes"
	"github.com/gotoesdev/gotoes/internal/eventserver"
)

// The events every case appends: delivery quotes from carriers. The Rust
// harness (crates/gotoes-bench/src/quote.rs) appends the same payloads,
// field for field and byte for byte, under the same keys.

const (
	namespace     = "quotes"
	aggregateType = "delivery"
	schemaType    = "quote_received_v1"
)

var carriers = [3]string{"acme", "swift", "parcelco"}

// QuoteReceived is a carrier's quote for a delivery.
type QuoteReceived struct {
	QuoteID            string `json:"quote_id"`
	Carrier            string `json:"carrier"`
	Service            string `json:"service"`
	PricePence         uint32 `json:"price_pence"`
	Currency           string `json:"currency"`
	CollectionPostcode string `json:"collection_postcode"`
	DeliveryPostcode   string `json:"delivery_postcode"`
}

// numbered is the nth quote: its carrier is the next in turn, and its price
// is between £10.00 and £59.99.
func numbered(n int) QuoteReceived {
	return QuoteReceived{
		QuoteID:            fmt.Sprintf("quote-%d", n),
		Carrier:            carriers[n%len(carriers)],
		Service:            "next-day",
		PricePence:         1000 + uint32((n%5000)*37)%5000,
		Currency:           "GBP",
		CollectionPostcode: "LS1 4AP",
		DeliveryPostcode:   "M1 1AE",
	}
}

// registerQuote registers QuoteReceived under its schema type.
func registerQuote(registry gotoes.TypeRegistry) error {
	return registry.Register(schemaType, QuoteReceived{})
}

// quoteParams are the parameters of the nth measured quote, for delivery
// delivery-n, with the typed payload an embedded store encodes.
func quoteParams(n int) gotoes.EventParams {
	return gotoes.EventParams{
		Namespace:     namespace,
		AggregateType: aggregateType,
		AggregateID:   fmt.Sprintf("delivery-%d", n),
		Payload:       numbered(n),
	}
}

// primerParams are the parameters of the nth quote appended to open the
// live streams, for delivery primer-n, which no measurement counts.
func primerParams(n int) gotoes.EventParams {
	params := quoteParams(n)
	params.AggregateID = fmt.Sprintf("primer-%d", n)
	return params
}

// rawParams are params with the payload encoded, as the HTTP client takes
// it: the client sends the encoded JSON as it is.
func rawParams(params gotoes.EventParams) (gotoes.EventParams, error) {
	data, err := json.Marshal(params.Payload)
	if err != nil {
		return gotoes.EventParams{}, err
	}
	params.Payload = &eventserver.RawEventPayload{SchemaType: schemaType, Data: data}
	return params, nil
}

// batchParams is the batch of the size quotes numbered from first.
func batchParams(first, size int) gotoes.WorkflowEventBatch {
	events := make([]gotoes.EventParams, 0, size)
	for n := first; n < first+size; n++ {
		events = append(events, quoteParams(n))
	}
	return gotoes.WorkflowEventBatch{Events: events}
}
