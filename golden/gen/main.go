// Command goldengen writes the reference files under golden/ from the Go
// code. scripts/gen-golden copies it into a checkout of gotoesdev/gotoes,
// under internal/, so that it can import the module's internal packages.
package main

import (
	"encoding/json"
	"fmt"
	"os"
	"path/filepath"
	"time"

	"github.com/gotoesdev/gotoes"
	"github.com/gotoesdev/gotoes/internal/event"
	"github.com/gotoesdev/gotoes/internal/filtercontract"
)

// eventCase is one event and the exact JSON Go encodes it to.
type eventCase struct {
	Name string `json:"name"`
	JSON string `json:"json"`
}

func main() {
	if len(os.Args) != 2 {
		fmt.Fprintln(os.Stderr, "usage: goldengen OUTPUT_DIRECTORY")
		os.Exit(64)
	}
	write(os.Args[1], "events.json", eventCases())
	write(os.Args[1], "filter_contract.json", filterContract())
	write(os.Args[1], "times.json", timeCases())
}

func write(directory, name string, value any) {
	data, err := json.MarshalIndent(value, "", "  ")
	if err != nil {
		panic(err)
	}
	if err := os.WriteFile(filepath.Join(directory, name), append(data, '\n'), 0o644); err != nil {
		panic(err)
	}
}

func eventCases() []eventCase {
	expires := time.Date(2027, 2, 27, 0, 0, 0, 0, time.UTC)
	base := event.EventMetadata{
		Seq: 12346, ID: "01JDX3ZK5T9Q8R7S6V5W4X3Y2Z", Owner: "team:demo",
		Created:    time.Date(2026, 11, 29, 10, 15, 30, 0, time.UTC),
		SchemaType: "quote_received_v1", AggregateType: "quote", AggregateID: "quote-1", Namespace: "delivery",
	}
	with := func(change func(*event.EventMetadata)) event.EventMetadata {
		metadata := base
		change(&metadata)
		return metadata
	}
	object := json.RawMessage(`{"carrier":"north","price":12.5}`)
	cases := []struct {
		name     string
		metadata event.EventMetadata
		data     json.RawMessage
	}{
		{"minimal", base, object},
		{"origin with actor and agent", with(func(m *event.EventMetadata) { m.Origin = event.Origin{Actor: "user:42", Agent: "cli/1.2"} }), object},
		{"origin with actor only", with(func(m *event.EventMetadata) { m.Origin = event.Origin{Actor: "user:42"} }), object},
		{"erasure with expiry", with(func(m *event.EventMetadata) { m.Erasure = &event.ErasureConfig{ExpiresAt: &expires} }), object},
		{"erasure without expiry", with(func(m *event.EventMetadata) { m.Erasure = &event.ErasureConfig{} }), object},
		{"created with nanoseconds", with(func(m *event.EventMetadata) { m.Created = time.Date(2026, 11, 29, 10, 15, 30, 123456789, time.UTC) }), object},
		{"created with tenths", with(func(m *event.EventMetadata) { m.Created = time.Date(2026, 11, 29, 10, 15, 30, 100000000, time.UTC) }), object},
		{"created with an offset", with(func(m *event.EventMetadata) {
			m.Created = time.Date(2026, 11, 29, 11, 15, 30, 0, time.FixedZone("", 3600))
		}), object},
		{"zero metadata", event.EventMetadata{}, json.RawMessage(`null`)},
		{"text with quotes and unicode", with(func(m *event.EventMetadata) { m.AggregateID = "quote \"é\" ☃ \\ end" }), json.RawMessage(`"text"`)},
		{"erasure expiry with an offset and nanoseconds", with(func(m *event.EventMetadata) {
			offsetExpiry := time.Date(2027, 2, 27, 9, 30, 0, 123456789, time.FixedZone("", 3600))
			m.Erasure = &event.ErasureConfig{ExpiresAt: &offsetExpiry}
		}), object},
		{"largest sequence", with(func(m *event.EventMetadata) { m.Seq = 9223372036854775807 }), object},
		{"negative sequence", with(func(m *event.EventMetadata) { m.Seq = -1 }), object},
		{"agent of one space", with(func(m *event.EventMetadata) { m.Origin = event.Origin{Actor: "user:42", Agent: " "} }), object},
		{"data is an array", base, json.RawMessage(`[1,2.50,"three",null,true]`)},
		{"data is a number", base, json.RawMessage(`12345678901234567890`)},
	}
	out := make([]eventCase, 0, len(cases))
	for _, c := range cases {
		encoded, err := json.Marshal(event.Event[json.RawMessage]{Metadata: c.metadata, Data: c.data})
		if err != nil {
			panic(err)
		}
		out = append(out, eventCase{Name: c.name, JSON: string(encoded)})
	}
	return out
}

type filterJSON struct {
	Owners        []string `json:"owners"`
	Namespace     string   `json:"namespace"`
	SchemaTypes   []string `json:"schema_types"`
	AggregateType *string  `json:"aggregate_type"`
	AggregateIDs  []string `json:"aggregate_ids"`
}

type filterCase struct {
	Name    string       `json:"name"`
	Filters []filterJSON `json:"filters"`
	WantIDs []string     `json:"want_ids"`
}

type filterContractJSON struct {
	Fixtures []event.EventMetadata `json:"fixtures"`
	Cases    []filterCase          `json:"cases"`
}

// filterContract is internal/filtercontract's table: the fixture events
// and, for each filter list, the IDs every read path must deliver.
func filterContract() filterContractJSON {
	var out filterContractJSON
	for index, fixture := range filtercontract.Fixtures() {
		out.Fixtures = append(out.Fixtures, fixture.Event(int64(index+1)).Metadata)
	}
	for _, c := range filtercontract.Cases() {
		converted := filterCase{Name: c.Name, Filters: []filterJSON{}, WantIDs: c.WantIDs}
		if converted.WantIDs == nil {
			converted.WantIDs = []string{}
		}
		for _, filter := range c.Filters {
			converted.Filters = append(converted.Filters, toFilterJSON(filter))
		}
		out.Cases = append(out.Cases, converted)
	}
	return out
}

func toFilterJSON(filter gotoes.Filter) filterJSON {
	return filterJSON{
		Owners: filter.Owners, Namespace: filter.Namespace, SchemaTypes: filter.SchemaTypes,
		AggregateType: filter.AggregateType, AggregateIDs: filter.AggregateIDs,
	}
}

// timeCase is one JSON string decoded as a time.Time: whether Go's decoder
// accepts it, and what Go encodes the decoded time to. Encoded is empty
// when Go decodes the string and then fails to encode the time.
type timeCase struct {
	Input    string `json:"input"`
	Accepted bool   `json:"accepted"`
	Encoded  string `json:"encoded,omitempty"`
}

// timeCases records which time strings Go's decoder accepts, so that the
// Rust decoder can be held to the same answer.
func timeCases() []timeCase {
	inputs := []string{
		"2026-11-29T10:15:30Z",
		"2026-11-29T10:15:30+01:00",
		"2026-11-29T10:15:30-07:30",
		"2026-11-29T10:15:30.5Z",
		"2026-11-29T10:15:30.123456789Z",
		"2026-11-29T10:15:30.1234567891Z",
		"2026-11-29T10:15:30,5Z",
		"2026-11-29T10:15:30.Z",
		"2026-11-29t10:15:30Z",
		"2026-11-29T10:15:30z",
		"2026-11-29 10:15:30Z",
		"2026-11-29T10:15:60Z",
		"2060-01-01T00:00:00Z",
		"2026-12-31T23:59:60Z",
		"2026-06-30T23:59:60Z",
		"2026-11-29T10:15:30.12345678912Z",
		"2026-11-29T10:15:30+23:59",
		"2026-11-29T10:15:30-23:59",
		"2026-11-29T10:15:30+14:00",
		"2026-11-29T24:00:00Z",
		"2026-11-29T10:60:00Z",
		"2026-11-29T10:15Z",
		"2026-11-29T10:15:30",
		"2026-11-29T10:15:30+0100",
		"2026-11-29T10:15:30+01",
		"2026-11-29T10:15:30+24:00",
		"2026-11-29T10:15:30-24:00",
		"2026-11-29T10:15:30+01:60",
		"2026-11-29T10:15:30-00:00",
		"2026-11-29T10:15:30+00:00",
		"2026-02-30T10:15:30Z",
		"2024-02-29T10:15:30Z",
		"2026-02-29T10:15:30Z",
		"2026-13-01T10:15:30Z",
		"0001-01-01T00:00:00Z",
		"0000-01-01T00:00:00Z",
		"9999-12-31T23:59:59Z",
		"10000-01-01T00:00:00Z",
		"-0001-01-01T00:00:00Z",
		"2026-1-29T10:15:30Z",
		"2026-11-29T1:15:30Z",
		" 2026-11-29T10:15:30Z",
		"2026-11-29T10:15:30Z ",
		"2026-11-29",
		"29/11/2026 10:15",
		"",
	}
	out := make([]timeCase, 0, len(inputs))
	for _, input := range inputs {
		quoted, err := json.Marshal(input)
		if err != nil {
			panic(err)
		}
		var decoded time.Time
		c := timeCase{Input: input}
		if err := json.Unmarshal(quoted, &decoded); err == nil {
			c.Accepted = true
			if encoded, err := json.Marshal(decoded); err == nil {
				if err := json.Unmarshal(encoded, &c.Encoded); err != nil {
					panic(err)
				}
			}
		}
		out = append(out, c)
	}
	return out
}
