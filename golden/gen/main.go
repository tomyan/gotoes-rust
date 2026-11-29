// Command goldengen writes the reference files under golden/ from the Go
// code. scripts/gen-golden copies it into a checkout of gotoesdev/gotoes,
// under internal/, so that it can import the module's internal packages.
package main

import (
	"context"
	"encoding/hex"
	"encoding/json"
	"fmt"
	"go/ast"
	"go/parser"
	"go/token"
	"net/http"
	"os"
	"path/filepath"
	"strconv"
	"strings"
	"time"
	"unicode/utf8"

	"github.com/gotoesdev/gotoes"
	"github.com/gotoesdev/gotoes/authorise"
	"github.com/gotoesdev/gotoes/internal/event"
	"github.com/gotoesdev/gotoes/internal/filtercontract"
	"github.com/gotoesdev/gotoes/internal/store"
	"github.com/gotoesdev/gotoes/memorystore"
	"github.com/gotoesdev/gotoes/sse"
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
	writeCompact(os.Args[1], "query_options.json", queryOptionCases())
	writeLines(os.Args[1], "seq_ref.json", seqRefCases())
	write(os.Args[1], "health.json", healthNames())
	write(os.Args[1], "reserved_keys.json", reservedKeyCases())
	write(os.Args[1], "json_equality.json", jsonEqualityCases(jsonEqualityInputs()))
	write(os.Args[1], "json_equality_deep.json", jsonEqualityCases(jsonDeepInputs()))
	write(os.Args[1], "idempotency.json", idempotencyCases())
	writeCompact(os.Args[1], "sse.json", sseCases())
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
		"1795947330",
		"0",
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

func writeCompact(directory, name string, value any) {
	data, err := json.Marshal(value)
	if err != nil {
		panic(err)
	}
	if err := os.WriteFile(filepath.Join(directory, name), append(data, '\n'), 0o644); err != nil {
		panic(err)
	}
}

// queryOptionTable is what store.ValidateQueryOptions and store.AtLeastTarget
// return for every combination of the ten options being set or not, with
// three sets of values: typical ones, zeros, and negative sequences.
//
// Bit i of a case's mask says whether option i of Options is set. Values
// names the three value sets. A case is [value set, mask, index into Errors,
// target]: Errors[0] is "" for options that are accepted, and target is the
// AtLeastTarget result, or null when there is none.
type queryOptionTable struct {
	Options []string `json:"options"`
	Values  []string `json:"values"`
	Errors  []string `json:"errors"`
	Cases   [][4]any `json:"cases"`
}

// queryOptionValues is one set of values for the options that hold one.
type queryOptionValues struct {
	since, to, atLeast int64
	latest             int
	interval           time.Duration
	fromTime           time.Time
	schema             string
}

func queryOptionCases() queryOptionTable {
	table := queryOptionTable{
		Options: []string{
			"since_sequence", "from_interval", "from_time", "from_now", "from_latest_schema_type",
			"stream", "latest_n", "to_sequence", "from_primary", "at_least_sequence",
		},
		Values: []string{"typical", "zero", "negative"},
		Errors: []string{""},
	}
	sets := []queryOptionValues{
		{since: 3, to: 9, atLeast: 7, latest: 2, interval: time.Minute, fromTime: time.Unix(3600, 0).UTC(), schema: "quote_received"},
		{fromTime: time.Unix(0, 0).UTC()},
		{since: -1, to: -2, atLeast: -3, latest: 2, interval: time.Minute, fromTime: time.Unix(3600, 0).UTC(), schema: "quote_received"},
	}
	errorIndex := map[string]int{"": 0}
	for setIndex, values := range sets {
		for mask := 0; mask < 1<<len(table.Options); mask++ {
			options := optionsFor(mask, values)
			text := ""
			if err := store.ValidateQueryOptions(options); err != nil {
				text = err.Error()
			}
			index, known := errorIndex[text]
			if !known {
				index = len(table.Errors)
				errorIndex[text] = index
				table.Errors = append(table.Errors, text)
			}
			var target any
			if value, ok := store.AtLeastTarget(options); ok {
				target = value
			}
			table.Cases = append(table.Cases, [4]any{setIndex, mask, index, target})
		}
	}
	return table
}

func optionsFor(mask int, values queryOptionValues) store.QueryOptions {
	set := func(bit int) bool { return mask&(1<<bit) != 0 }
	var options store.QueryOptions
	if set(0) {
		options.SinceSequence = &values.since
	}
	if set(1) {
		options.FromInterval = &values.interval
	}
	if set(2) {
		options.FromTime = &values.fromTime
	}
	options.FromNow = set(3)
	if set(4) {
		options.FromLatestSchemaType = &values.schema
	}
	options.Stream = set(5)
	if set(6) {
		options.LatestN = &values.latest
	}
	if set(7) {
		options.ToSequence = &values.to
	}
	options.FromPrimary = set(8)
	if set(9) {
		options.AtLeastSequence = &values.atLeast
	}
	return options
}

// seqRefTable is what store.FindSeqRefMarkers and store.PatchSeqRefMarkers
// return for each input.
//
// Data, Before, After, Patched and Edge.Bytes are bytes written as text: one
// character per byte, the character whose code point is the byte's value, so
// that bytes that are not UTF-8 are carried exactly. A marker is [marker,
// batch position] before it is located and [marker, batch position, start,
// end] after. Error is "" when Go returns no error; Located and Patched are
// then what Go returned, and otherwise null.
//
// Edges holds, for every byte value, what FindSeqRefMarkers returns when
// that byte stands directly before the marker and when it stands directly
// after it: "" when the marker is located, or the error text. NegEdges is
// the same for a negative marker, whose text begins with a minus sign.
//
// Held holds, for every byte value, the error PatchSeqRefMarkers returns for
// a marker whose span is that one byte: the text quotes the byte as Go's %q
// writes it.
type seqRefTable struct {
	Constants seqRefConstants `json:"constants"`
	Find      []seqRefFind    `json:"find"`
	Edges     seqRefEdges     `json:"edges"`
	NegEdges  seqRefEdges     `json:"negative_edges"`
	Patch     []seqRefPatch   `json:"patch"`
	Held      seqRefHeld      `json:"held"`
}

type seqRefHeld struct {
	Marker     int64       `json:"marker"`
	BatchIndex int         `json:"batch_index"`
	Bytes      [][2]string `json:"bytes"`
}

type seqRefConstants struct {
	Min int64 `json:"min"`
	Max int64 `json:"max"`
}

type seqRefFind struct {
	Name    string     `json:"name"`
	Data    string     `json:"data"`
	Markers [][2]int64 `json:"markers"`
	Located [][4]int64 `json:"located"`
	Error   string     `json:"error"`
}

type seqRefEdges struct {
	Marker     int64       `json:"marker"`
	BatchIndex int         `json:"batch_index"`
	Prefix     string      `json:"prefix"`
	Suffix     string      `json:"suffix"`
	Bytes      [][3]string `json:"bytes"`
}

type seqRefPatch struct {
	Name    string     `json:"name"`
	Data    string     `json:"data"`
	Markers [][4]int64 `json:"markers"`
	Seqs    []int64    `json:"seqs"`
	Patched *string    `json:"patched"`
	Error   string     `json:"error"`
}

// writeLines writes a table with one case on each line.
func writeLines(directory, name string, table seqRefTable) {
	var out []byte
	line := func(prefix string, value any, suffix string) {
		data, err := json.Marshal(value)
		if err != nil {
			panic(err)
		}
		out = append(append(append(out, prefix...), data...), suffix...)
	}
	list := func(key string, count int, item func(int) any, last bool) {
		out = append(out, "\""+key+"\":[\n"...)
		for i := 0; i < count; i++ {
			suffix := ",\n"
			if i == count-1 {
				suffix = "\n"
			}
			line("", item(i), suffix)
		}
		if last {
			out = append(out, "]\n"...)
		} else {
			out = append(out, "],\n"...)
		}
	}
	out = append(out, "{\n"...)
	line("\"constants\":", table.Constants, ",\n")
	list("find", len(table.Find), func(i int) any { return table.Find[i] }, false)
	line("\"edges\":", table.Edges, ",\n")
	line("\"negative_edges\":", table.NegEdges, ",\n")
	list("patch", len(table.Patch), func(i int) any { return table.Patch[i] }, false)
	out = append(out, "\"held\":{"...)
	line("\"marker\":", table.Held.Marker, ",")
	line("\"batch_index\":", table.Held.BatchIndex, ",\n")
	list("bytes", len(table.Held.Bytes), func(i int) any { return table.Held.Bytes[i] }, true)
	out = append(out, "}\n"...)
	out = append(out, "}\n"...)
	if err := os.WriteFile(filepath.Join(directory, name), out, 0o644); err != nil {
		panic(err)
	}
}

// byteText writes each byte as the character with that code point.
func byteText(data []byte) string {
	runes := make([]rune, len(data))
	for i, b := range data {
		runes[i] = rune(b)
	}
	return string(runes)
}

const (
	seqRefA int64 = 1234567890123456
	seqRefB int64 = 6543210987654321
	seqRefC int64 = 1111111111111111
)

func seqRefCases() seqRefTable {
	return seqRefTable{
		Constants: seqRefConstants{Min: store.MinSeqRefMarker, Max: store.MaxSeqRefMarker},
		Find:      seqRefFindCases(),
		Edges:     seqRefEdgeCases(seqRefA),
		NegEdges:  seqRefEdgeCases(-seqRefA),
		Patch:     seqRefPatchCases(),
		Held:      seqRefHeldCases(),
	}
}

// seqRefHeldCases gives PatchSeqRefMarkers a marker whose span is one byte,
// for each of the 256 byte values. The data is that byte alone and the span
// is 0:1.
func seqRefHeldCases() seqRefHeld {
	held := seqRefHeld{Marker: seqRefA, BatchIndex: 4}
	for value := 0; value < 256; value++ {
		data := []byte{byte(value)}
		markers := []store.SeqRefMarker{{Marker: held.Marker, BatchIndex: held.BatchIndex, Start: 0, End: 1}}
		_, err := store.PatchSeqRefMarkers(data, markers, []int64{1, 2, 3, 4, 5})
		held.Bytes = append(held.Bytes, [2]string{byteText(data), err.Error()})
	}
	return held
}

type seqRefFindInput struct {
	name    string
	data    string
	markers [][2]int64
}

func seqRefFindInputs() []seqRefFindInput {
	a, b, c := [2]int64{seqRefA, 0}, [2]int64{seqRefB, 1}, [2]int64{seqRefC, 2}
	one := [][2]int64{a}
	return []seqRefFindInput{
		{"the marker is the whole data", `1234567890123456`, one},
		{"at the start of the data", `1234567890123456,"rest"`, one},
		{"at the end of the data", `"rest",1234567890123456`, one},
		{"in the middle of the data", `{"batch_index":1234567890123456,"note":"second"}`, one},
		{"in a nested object", `{"inner":{"ref":{"batch_index":1234567890123456}}}`, one},
		{"in an array", `[1,1234567890123456,3]`, one},
		{"in an array in an object in an array", `[{"refs":[1234567890123456]}]`, one},
		{"after white space", "{\"batch_index\": 1234567890123456\n}", one},
		{"inside a string, alone", `{"note":"1234567890123456"}`, one},
		{"inside a string, between spaces", `{"note":"id 1234567890123456 end"}`, one},
		{"inside a string, after a letter", `{"note":"id1234567890123456"}`, one},
		{"inside a string, before the letter e", `{"note":"1234567890123456e"}`, one},
		{"inside a string, after a hyphen", `{"note":"id-1234567890123456"}`, one},
		{"as an object key", `{"1234567890123456":true}`, one},
		{"data that is not JSON", `<<1234567890123456>>`, one},
		{"missing from the data", `{"note":"second"}`, one},
		{"missing from empty data", ``, one},
		{"missing, all but the last digit present", `{"batch_index":123456789012345}`, one},
		{"repeated as another number", `{"ref":{"batch_index":1234567890123456},"amount":1234567890123456}`, one},
		{"repeated inside a string", `{"ref":{"batch_index":1234567890123456},"note":"id 1234567890123456"}`, one},
		{"repeated inside a longer number", `{"ref":{"batch_index":1234567890123456},"amount":91234567890123456}`, one},
		{"repeated, the first inside a longer number", `{"amount":91234567890123456,"ref":{"batch_index":1234567890123456}}`, one},
		{"repeated three times", `[1234567890123456,1234567890123456,1234567890123456]`, one},
		{"repeated end to end", `12345678901234561234567890123456`, one},
		{"overlapping itself once", `{"n":11111111111111111}`, [][2]int64{c}},
		{"overlapping itself twice", `{"n":111111111111111111}`, [][2]int64{c}},
		{"a digit before", `{"batch_index":91234567890123456}`, one},
		{"a digit after", `{"batch_index":12345678901234567}`, one},
		{"a fraction after", `{"batch_index":1234567890123456.5}`, one},
		{"a fraction before", `{"batch_index":0.1234567890123456}`, one},
		{"an exponent after", `{"batch_index":1234567890123456e3}`, one},
		{"an upper-case exponent after", `{"batch_index":1234567890123456E3}`, one},
		{"an exponent before", `{"batch_index":1e1234567890123456}`, one},
		{"an upper-case exponent before", `{"batch_index":1E1234567890123456}`, one},
		{"an exponent plus sign before", `{"batch_index":1e+1234567890123456}`, one},
		{"an exponent minus sign before", `{"batch_index":1e-1234567890123456}`, one},
		{"a sign before", `{"batch_index":-1234567890123456}`, one},
		{"a plus sign after", `1234567890123456+`, one},
		{"a minus sign after", `1234567890123456-`, one},
		{"a digit before at the start of the data", `01234567890123456`, one},
		{"a digit after at the end of the data", `12345678901234560`, one},
		{"no markers", `{"amount":1234567890123456}`, [][2]int64{}},
		{"no markers and empty data", ``, [][2]int64{}},
		{"two markers in nested data", `{"inner":{"ref":{"batch_index":1234567890123456}},"refs":[{"batch_index":6543210987654321}]}`, [][2]int64{{seqRefA, 2}, {seqRefB, 0}}},
		{"two markers given out of data order", `[1234567890123456,6543210987654321]`, [][2]int64{b, a}},
		{"three markers", `[1111111111111111,{"a":6543210987654321},"1234567890123456"]`, [][2]int64{a, b, c}},
		{"two markers side by side", `[1234567890123456 6543210987654321]`, [][2]int64{a, b}},
		{"two markers with nothing between", `[12345678901234566543210987654321]`, [][2]int64{a, b}},
		{"two markers naming one position", `[1234567890123456,6543210987654321]`, [][2]int64{{seqRefA, 3}, {seqRefB, 3}}},
		{"one marker given twice", `[1234567890123456]`, [][2]int64{{seqRefA, 0}, {seqRefA, 1}}},
		{"one reference given twice", `[1234567890123456]`, [][2]int64{{seqRefA, 0}, {seqRefA, 0}}},
		{"one reference given twice, another between", `[1234567890123456,6543210987654321]`, [][2]int64{{seqRefA, 0}, {seqRefB, 1}, {seqRefA, 0}}},
		{"the first of two is missing", `[6543210987654321]`, [][2]int64{a, b}},
		{"the second of two is missing", `[1234567890123456]`, [][2]int64{a, b}},
		{"the second of two is repeated", `[1234567890123456,6543210987654321,6543210987654321]`, [][2]int64{a, b}},
		{"the second of two is inside a longer token", `[1234567890123456,6543210987654321.0]`, [][2]int64{a, b}},
		{"the first is repeated and the second missing", `[1234567890123456,1234567890123456]`, [][2]int64{a, b}},
		{"the first is inside a longer token and the second missing", `[1234567890123456.5]`, [][2]int64{a, b}},
		{"a large batch position", `[1234567890123456]`, [][2]int64{{seqRefA, 4294967295}}},
		{"the lowest marker", `[1000000000000000]`, [][2]int64{{store.MinSeqRefMarker, 0}}},
		{"the highest marker", `[9007199254740991]`, [][2]int64{{store.MaxSeqRefMarker, 0}}},
		{"a marker below the range", `[999999999999999]`, [][2]int64{{store.MinSeqRefMarker - 1, 0}}},
		{"a marker above the range", `[9007199254740992]`, [][2]int64{{store.MaxSeqRefMarker + 1, 0}}},
		{"a marker of one digit", `{"a":7}`, [][2]int64{{7, 0}}},
		{"a marker of one digit, repeated in another number", `{"a":7,"b":17}`, [][2]int64{{7, 0}}},
		{"a marker of one digit, inside a longer number", `{"b":17}`, [][2]int64{{7, 0}}},
		{"a marker of zero", `[0]`, [][2]int64{{0, 0}}},
		{"a marker of zero, missing", `[]`, [][2]int64{{0, 0}}},
		{"a negative marker", `{"a":-5}`, [][2]int64{{-5, 0}}},
		{"a negative marker after a digit", `{"a":1-5}`, [][2]int64{{-5, 0}}},
		{"a negative marker after an exponent", `{"a":1e-5}`, [][2]int64{{-5, 0}}},
		{"a negative marker after an upper-case exponent", `{"a":1E-5}`, [][2]int64{{-5, 0}}},
		{"a negative marker after a minus sign", `{"a":--5}`, [][2]int64{{-5, 0}}},
		{"a negative marker after a plus sign", `{"a":+-5}`, [][2]int64{{-5, 0}}},
		{"a negative marker after a point", `{"a":.-5}`, [][2]int64{{-5, 0}}},
		{"a negative marker whose digits are a positive number in the data", `{"a":5}`, [][2]int64{{-5, 0}}},
		{"the largest 64-bit marker", `[9223372036854775807]`, [][2]int64{{9223372036854775807, 0}}},
		{"the smallest 64-bit marker", `[-9223372036854775808]`, [][2]int64{{-9223372036854775808, 0}}},
		{"one marker's digits inside another's", `[12,123]`, [][2]int64{{12, 0}, {123, 1}}},
		{"one marker's digits inside another's, the longer first", `[123]`, [][2]int64{{123, 0}, {12, 1}}},
		{"after a multi-byte character", "{\"note\":\"é\",\"ref\":1234567890123456}", one},
		{"after bytes that are not UTF-8", "\xff\xfe 1234567890123456 \x80", one},
	}
}

func seqRefFindCases() []seqRefFind {
	inputs := seqRefFindInputs()
	out := make([]seqRefFind, 0, len(inputs))
	for _, input := range inputs {
		markers := make([]store.SeqRefMarker, 0, len(input.markers))
		for _, m := range input.markers {
			markers = append(markers, store.SeqRefMarker{Marker: m[0], BatchIndex: int(m[1])})
		}
		c := seqRefFind{Name: input.name, Data: byteText([]byte(input.data)), Markers: input.markers}
		located, err := store.FindSeqRefMarkers([]byte(input.data), markers)
		if err != nil {
			c.Error = err.Error()
		} else {
			c.Located = locatedJSON(located)
		}
		out = append(out, c)
	}
	return out
}

func locatedJSON(located []store.SeqRefMarker) [][4]int64 {
	out := make([][4]int64, 0, len(located))
	for _, m := range located {
		out = append(out, [4]int64{m.Marker, int64(m.BatchIndex), int64(m.Start), int64(m.End)})
	}
	return out
}

// seqRefEdgeCases puts each of the 256 byte values directly before the
// marker, and directly after it, in data that otherwise holds the marker as
// a whole token.
func seqRefEdgeCases(marker int64) seqRefEdges {
	edges := seqRefEdges{Marker: marker, BatchIndex: 5, Prefix: `{"ref":`, Suffix: `,"n":1}`}
	digits := strconv.FormatInt(marker, 10)
	find := func(data string) string {
		markers := []store.SeqRefMarker{{Marker: marker, BatchIndex: edges.BatchIndex}}
		if _, err := store.FindSeqRefMarkers([]byte(data), markers); err != nil {
			return err.Error()
		}
		return ""
	}
	for value := 0; value < 256; value++ {
		b := string([]byte{byte(value)})
		edges.Bytes = append(edges.Bytes, [3]string{
			byteText([]byte(b)),
			find(edges.Prefix + b + digits + edges.Suffix),
			find(edges.Prefix + digits + b + edges.Suffix),
		})
	}
	return edges
}

type seqRefPatchInput struct {
	name    string
	data    string
	markers [][4]int64
	seqs    []int64
}

func seqRefPatchInputs() []seqRefPatchInput {
	const two = `{"inner":{"ref":{"batch_index":1234567890123456}}, "z":1, "refs":[{"batch_index":6543210987654321}]}`
	const pair = `[1234567890123456,6543210987654321]`
	const single = `{"batch_index":1234567890123456}`
	a := func(position int64) [4]int64 { return [4]int64{seqRefA, position, 15, 31} }
	inData := [][4]int64{{seqRefA, 2, 31, 47}, {seqRefB, 0, 81, 97}}
	outOfData := [][4]int64{inData[1], inData[0]}
	pairAB := func(first, second int64) [][4]int64 {
		return [][4]int64{{seqRefA, first, 1, 17}, {seqRefB, second, 18, 34}}
	}
	held := func(name, span string) seqRefPatchInput {
		return seqRefPatchInput{"a span holding " + name, "[" + span + "]", [][4]int64{{seqRefA, 0, 1, int64(1 + len(span))}}, []int64{10}}
	}
	return []seqRefPatchInput{
		{"two markers in nested data", two, inData, []int64{10, 11, 12}},
		{"two markers given out of data order", two, outOfData, []int64{10, 11, 12}},
		{"no markers", `{"inner":{},  "refs":[]}`, [][4]int64{}, []int64{10}},
		{"no markers and no sequences", `{"amount":1234567890123456}`, [][4]int64{}, []int64{}},
		{"no markers and empty data", ``, [][4]int64{}, []int64{}},
		{"the marker is the whole data", `1234567890123456`, [][4]int64{{seqRefA, 0, 0, 16}}, []int64{7}},
		{"at the start of the data", `1234567890123456,"rest"`, [][4]int64{{seqRefA, 0, 0, 16}}, []int64{7}},
		{"at the end of the data", `"rest",1234567890123456`, [][4]int64{{seqRefA, 0, 7, 23}}, []int64{7}},
		{"inside a string", `{"note":"id 1234567890123456 end"}`, [][4]int64{{seqRefA, 0, 12, 28}}, []int64{7}},
		{"a sequence of one digit", single, [][4]int64{a(0)}, []int64{1}},
		{"a sequence of zero", single, [][4]int64{a(0)}, []int64{0}},
		{"a sequence of fifteen digits", single, [][4]int64{a(0)}, []int64{999999999999999}},
		{"a sequence of sixteen digits", single, [][4]int64{a(0)}, []int64{9007199254740991}},
		{"a sequence equal to the marker", single, [][4]int64{a(0)}, []int64{seqRefA}},
		{"a sequence of nineteen digits", single, [][4]int64{a(0)}, []int64{9223372036854775807}},
		{"a negative sequence", single, [][4]int64{a(0)}, []int64{-12}},
		{"the smallest 64-bit sequence", single, [][4]int64{a(0)}, []int64{-9223372036854775808}},
		{"the last of several sequences", single, [][4]int64{a(3)}, []int64{10, 11, 12, 13}},
		{"a middle one of several sequences", single, [][4]int64{a(1)}, []int64{10, 11, 12, 13}},
		{"two markers naming one position", pair, pairAB(1, 1), []int64{10, 11}},
		{"two markers with sequences of different lengths", pair, pairAB(0, 1), []int64{5, 123456789012345678}},
		{"two markers with nothing between", `[12345678901234566543210987654321]`, [][4]int64{{seqRefA, 0, 1, 17}, {seqRefB, 1, 17, 33}}, []int64{10, 11}},
		{"two markers with nothing between, given out of data order", `[12345678901234566543210987654321]`, [][4]int64{{seqRefB, 1, 17, 33}, {seqRefA, 0, 1, 17}}, []int64{10, 11}},
		{"three markers given in reverse", `[1111111111111111,{"a":6543210987654321},"1234567890123456"]`, [][4]int64{{seqRefA, 0, 42, 58}, {seqRefB, 1, 23, 39}, {seqRefC, 2, 1, 17}}, []int64{100, 200, 300}},
		{"a position one past the sequences", single, [][4]int64{a(1)}, []int64{10}},
		{"a position far past the sequences", single, [][4]int64{a(4294967295)}, []int64{10, 11}},
		{"no sequences at all", single, [][4]int64{a(0)}, []int64{}},
		{"the second marker names a position without a sequence", pair, pairAB(0, 2), []int64{10, 11}},
		{"the first marker names a position without a sequence and the second has a bad span", pair, [][4]int64{{seqRefA, 2, 1, 17}, {seqRefB, 0, 18, 99}}, []int64{10, 11}},
		{"a bad span and a position without a sequence on one marker", single, [][4]int64{{seqRefA, 9, 15, 99}}, []int64{10}},
		{"other digits and a position without a sequence on one marker", `{"batch_index":6543210987654321}`, [][4]int64{a(9)}, []int64{10}},
		{"a span located in other data", `{"batch_index":6543210987654321}`, [][4]int64{a(0)}, []int64{10}},
		{"a span past the data", `{}`, [][4]int64{{seqRefA, 0, 1, 17}}, []int64{10}},
		{"a span ending one past the data", `[1234567890123456`, [][4]int64{{seqRefA, 0, 1, 18}}, []int64{10}},
		{"a span ending at the end of the data", `[1234567890123456`, [][4]int64{{seqRefA, 0, 1, 17}}, []int64{10}},
		{"a span starting past the data", `{}`, [][4]int64{{seqRefA, 0, 5, 9}}, []int64{10}},
		{"a span that ends before it starts", single, [][4]int64{{seqRefA, 0, 31, 15}}, []int64{10}},
		{"a span that ends one before it starts", single, [][4]int64{{seqRefA, 0, 16, 15}}, []int64{10}},
		{"an empty span", single, [][4]int64{{seqRefA, 0, 15, 15}}, []int64{10}},
		{"an empty span at the end of the data", single, [][4]int64{{seqRefA, 0, 32, 32}}, []int64{10}},
		{"a span one digit short", single, [][4]int64{{seqRefA, 0, 15, 30}}, []int64{10}},
		{"a span one byte wider on each side", single, [][4]int64{{seqRefA, 0, 14, 32}}, []int64{10}},
		{"a span shifted by one", single, [][4]int64{{seqRefA, 0, 14, 30}}, []int64{10}},
		{"one marker given twice", `[1234567890123456]`, [][4]int64{{seqRefA, 0, 1, 17}, {seqRefA, 1, 1, 17}}, []int64{10, 11}},
		{"one located marker given twice", `[1234567890123456]`, [][4]int64{{seqRefA, 0, 1, 17}, {seqRefA, 0, 1, 17}}, []int64{10, 11}},
		{"one located marker given twice, another between", `[1234567890123456,6543210987654321]`, [][4]int64{{seqRefA, 0, 1, 17}, {seqRefB, 1, 18, 34}, {seqRefA, 0, 1, 17}}, []int64{10, 11}},
		{"one located marker given twice, the higher position first", `[1234567890123456]`, [][4]int64{{seqRefA, 1, 1, 17}, {seqRefA, 0, 1, 17}}, []int64{10, 11}},
		{"two spans with one start, the longer given first", `[1234567890123456]`, [][4]int64{{seqRefA, 0, 1, 17}, {seqRefA, 1, 1, 5}}, []int64{10, 11}},
		{"two spans with one start, the shorter given first", `[1234567890123456]`, [][4]int64{{seqRefA, 0, 1, 5}, {seqRefA, 1, 1, 17}}, []int64{10, 11}},
		{"two markers with one span, the higher marker given first", `[1234567890123456]`, [][4]int64{{seqRefB, 0, 1, 17}, {seqRefA, 1, 1, 17}}, []int64{10, 11}},
		{"two markers with one span, the lower marker given first", `[1234567890123456]`, [][4]int64{{seqRefA, 0, 1, 17}, {seqRefB, 1, 1, 17}}, []int64{10, 11}},
		{"two spans that overlap by one byte", `[12345678901234566543210987654321]`, [][4]int64{{seqRefA, 0, 1, 17}, {seqRefB, 1, 16, 33}}, []int64{10, 11}},
		{"the second span inside the first", pair, [][4]int64{{seqRefA, 0, 1, 17}, {seqRefB, 1, 5, 9}}, []int64{10, 11}},
		{"the later span is given first and overlaps", pair, [][4]int64{{seqRefB, 1, 5, 9}, {seqRefA, 0, 1, 17}}, []int64{10, 11}},
		{"the second marker's span holds other digits", `[1234567890123456,6543210987654320]`, pairAB(0, 1), []int64{10, 11}},
		held("the marker after a plus sign", `+1234567890123456`),
		held("the marker after a zero", `01234567890123456`),
		held("the marker before a zero", `12345678901234560`),
		held("the marker after a space", ` 1234567890123456`),
		held("the marker with a point and a zero", `1234567890123456.0`),
		held("the marker as an exponent form", `1.234567890123456e15`),
		held("letters", `abc`),
		held("a double quote and a backslash", `"\`),
		held("a single quote", `'`),
		held("a tab, a line feed and a carriage return", "\t\n\r"),
		held("bell, backspace, form feed and vertical tab", "\a\b\f\v"),
		held("other control bytes", "\x00\x01\x1b\x1f\x7f"),
		held("a space and a tilde", " ~"),
		held("angle brackets and an ampersand", `<&>`),
		held("bytes that are not UTF-8", "\xff\x80\xc3"),
		held("a character cut short", "\xe2\x82"),
		held("a character cut short before a letter", "\xe2\x82a"),
		held("an over-long encoding", "\xc0\xaf"),
		held("an encoded surrogate", "\xed\xa0\x80"),
		held("a code point above the last", "\xf4\x90\x80\x80"),
		held("a printable two-byte character", "é"),
		held("a printable three-byte character", "€"),
		held("a printable four-byte character", "\U0001f600"),
		held("the replacement character", "�"),
	}
}

func seqRefPatchCases() []seqRefPatch {
	inputs := seqRefPatchInputs()
	out := make([]seqRefPatch, 0, len(inputs))
	for _, input := range inputs {
		markers := make([]store.SeqRefMarker, 0, len(input.markers))
		for _, m := range input.markers {
			markers = append(markers, store.SeqRefMarker{Marker: m[0], BatchIndex: int(m[1]), Start: int(m[2]), End: int(m[3])})
		}
		c := seqRefPatch{Name: input.name, Data: byteText([]byte(input.data)), Markers: input.markers, Seqs: input.seqs}
		patched, err := store.PatchSeqRefMarkers([]byte(input.data), markers, input.seqs)
		if err != nil {
			c.Error = err.Error()
		} else {
			text := byteText(patched)
			c.Patched = &text
		}
		out = append(out, c)
	}
	return out
}

// healthName is one Go constant of the health package: its name and the
// string it holds.
type healthName struct {
	Name  string `json:"name"`
	Value string `json:"value"`
}

// healthNamesJSON holds the constants of type HealthState and of type
// HealthCondition, each in Go's declaration order.
type healthNamesJSON struct {
	States     []healthName `json:"states"`
	Conditions []healthName `json:"conditions"`
}

// healthNames reads the constants from the source of internal/health, so
// that a constant added in Go is in the file without a change here. The
// generator runs from the root of the checkout. It stops when the root
// package's health.go does not alias exactly the same names.
func healthNames() healthNamesJSON {
	out := healthNamesJSON{
		States:     typedStringConstants("internal/health/health.go", "HealthState"),
		Conditions: typedStringConstants("internal/health/health.go", "HealthCondition"),
	}
	internal := map[string]bool{}
	for _, constant := range append(append([]healthName{}, out.States...), out.Conditions...) {
		internal[constant.Name] = true
	}
	public := constantNames("health.go")
	if len(public) != len(internal) {
		panic(fmt.Sprintf("health.go declares %d constants and internal/health %d", len(public), len(internal)))
	}
	for _, name := range public {
		if !internal[name] {
			panic("health.go declares " + name + ", which internal/health does not")
		}
	}
	return out
}

// constantSpecs returns every constant specification of a Go source file,
// in the order written.
func constantSpecs(path string) []*ast.ValueSpec {
	file, err := parser.ParseFile(token.NewFileSet(), path, nil, 0)
	if err != nil {
		panic(err)
	}
	var specs []*ast.ValueSpec
	for _, declaration := range file.Decls {
		general, ok := declaration.(*ast.GenDecl)
		if !ok || general.Tok != token.CONST {
			continue
		}
		for _, spec := range general.Specs {
			specs = append(specs, spec.(*ast.ValueSpec))
		}
	}
	return specs
}

// constantNames returns the name of every constant a Go source file declares.
func constantNames(path string) []string {
	var names []string
	for _, spec := range constantSpecs(path) {
		for _, name := range spec.Names {
			names = append(names, name.Name)
		}
	}
	return names
}

// typedStringConstants returns the constants a Go source file declares with
// the named type and a string literal as the value.
func typedStringConstants(path, typeName string) []healthName {
	var out []healthName
	for _, spec := range constantSpecs(path) {
		declared, ok := spec.Type.(*ast.Ident)
		if !ok || declared.Name != typeName {
			continue
		}
		if len(spec.Names) != 1 || len(spec.Values) != 1 {
			panic("a " + typeName + " constant is not one name with one value")
		}
		literal, ok := spec.Values[0].(*ast.BasicLit)
		if !ok || literal.Kind != token.STRING {
			panic(spec.Names[0].Name + " is not a string literal")
		}
		value, err := strconv.Unquote(literal.Value)
		if err != nil {
			panic(err)
		}
		out = append(out, healthName{Name: spec.Names[0].Name, Value: value})
	}
	return out
}

// reservedKeyTable is what store.RefuseReservedKey returns for every pair of
// Values as the namespace and the aggregate type. Refused holds the pairs Go
// refuses, each as [index of the namespace, index of the aggregate type,
// index into Errors]; every other pair is accepted.
type reservedKeyTable struct {
	Values  []string `json:"values"`
	Errors  []string `json:"errors"`
	Refused [][3]int `json:"refused"`
}

func reservedKeyCases() reservedKeyTable {
	table := reservedKeyTable{
		Values: []string{
			"system", "watermark", "", "System", "SYSTEM", "sYstem", "Watermark", "WATERMARK",
			"s", "sys", "systems", "system ", " system", "system\x00", "\u017fystem",
			"w", "water", "watermarks", "watermark ", " watermark",
			"system.system", "system/watermark", "systemwatermark", "quote", "delivery", "*",
			"\tsystem", "system\t", "system\r", "\twatermark", "watermark\t", "watermark\r",
		},
		Errors:  []string{},
		Refused: [][3]int{},
	}
	errorIndex := map[string]int{}
	for namespaceIndex, namespace := range table.Values {
		for typeIndex, aggregateType := range table.Values {
			// The owner and every other field are set, to values that are
			// themselves reserved words: the rule reads two fields only.
			err := store.RefuseReservedKey(store.EventParams{
				Owner: "system", Namespace: namespace, AggregateType: aggregateType,
				AggregateID: "system", ID: "watermark",
			})
			if err == nil {
				continue
			}
			index, known := errorIndex[err.Error()]
			if !known {
				index = len(table.Errors)
				errorIndex[err.Error()] = index
				table.Errors = append(table.Errors, err.Error())
			}
			table.Refused = append(table.Refused, [3]int{namespaceIndex, typeIndex, index})
		}
	}
	return table
}

// jsonInput is one text given to store.EqualJSON, in one of three forms:
// Text when it is valid UTF-8; Hex, its bytes in hexadecimal, when it is
// not; and Nested for a deep value, which is too long to write out.
type jsonInput struct {
	Text   *string     `json:"text,omitempty"`
	Hex    *string     `json:"hex,omitempty"`
	Nested *nestedText `json:"nested,omitempty"`
}

// nestedText is Before, then Depth copies of Open, then Leaf, then Depth
// copies of Shut, then After.
type nestedText struct {
	Before string `json:"before,omitempty"`
	Open   string `json:"open"`
	Depth  int    `json:"depth"`
	Leaf   string `json:"leaf"`
	Shut   string `json:"shut"`
	After  string `json:"after,omitempty"`
}

// nestedTexts holds the parts of each text nested has built.
var nestedTexts = map[string]*nestedText{}

// jsonEqualityTable is what store.EqualJSON returns for every ordered pair
// of Inputs: character j of Equal[i] is '1' when EqualJSON(Inputs[i],
// Inputs[j]) is true and '0' when it is false.
type jsonEqualityTable struct {
	Inputs []jsonInput `json:"inputs"`
	Equal  []string    `json:"equal"`
}

func jsonEqualityCases(inputs []string) jsonEqualityTable {
	table := jsonEqualityTable{}
	for _, input := range inputs {
		if parts, deep := nestedTexts[input]; deep {
			table.Inputs = append(table.Inputs, jsonInput{Nested: parts})
		} else if utf8.ValidString(input) {
			table.Inputs = append(table.Inputs, jsonInput{Text: &input})
		} else {
			encoded := hex.EncodeToString([]byte(input))
			table.Inputs = append(table.Inputs, jsonInput{Hex: &encoded})
		}
		var row strings.Builder
		for _, other := range inputs {
			if store.EqualJSON([]byte(input), []byte(other)) {
				row.WriteByte('1')
			} else {
				row.WriteByte('0')
			}
		}
		table.Equal = append(table.Equal, row.String())
	}
	return table
}

// nested is depth copies of open, then leaf, then depth copies of shut.
func nested(open string, depth int, leaf, shut string) string {
	text := strings.Repeat(open, depth) + leaf + strings.Repeat(shut, depth)
	nestedTexts[text] = &nestedText{Open: open, Depth: depth, Leaf: leaf, Shut: shut}
	return text
}

// siblings is an array of count copies of item with last after them: many
// arrays or objects, of which one is open at a time.
func siblings(item string, count int, last string) string {
	text := "[" + strings.Repeat(item+",", count) + last + "]"
	nestedTexts[text] = &nestedText{Before: "[", Open: item + ",", Depth: count, Leaf: last, After: "]"}
	return text
}

// counting is the array [1,2,...,size-1,last].
func counting(size int, last string) string {
	var text strings.Builder
	text.WriteByte('[')
	for item := 1; item < size; item++ {
		fmt.Fprintf(&text, "%d,", item)
	}
	return text.String() + last + "]"
}

func jsonEqualityInputs() []string {
	groups := [][]string{
		jsonLiteralInputs(), jsonStringInputs(), jsonInvalidStringInputs(), jsonNumberInputs(),
		jsonExponentInputs(), jsonInvalidNumberInputs(), jsonArrayInputs(), jsonObjectInputs(),
		jsonInvalidObjectInputs(), jsonReviewInputs(), jsonLongInputs(),
	}
	var inputs []string
	for _, group := range groups {
		inputs = append(inputs, group...)
	}
	return distinct(withNew(inputs, jsonWhiteSpaceInputs()))
}

// withNew is inputs followed by each of more that inputs does not hold.
func withNew(inputs, more []string) []string {
	seen := map[string]bool{}
	for _, input := range inputs {
		seen[input] = true
	}
	for _, input := range more {
		if !seen[input] {
			seen[input] = true
			inputs = append(inputs, input)
		}
	}
	return inputs
}

// Each of JSON's four white-space bytes in each place inside an array and
// an object, and values written over several lines.
func jsonWhiteSpaceInputs() []string {
	var inputs []string
	for _, space := range []string{" ", "\t", "\n", "\r", "\r\n", " \t\n\r"} {
		for _, pattern := range []string{
			`[_]`, `[_1,2]`, `[1_,2]`, `[1,_2]`, `[1,2_]`, `{_}`,
			`{_"a":1,"b":2}`, `{"a"_:1,"b":2}`, `{"a":_1,"b":2}`, `{"a":1_,"b":2}`, `{"a":1,_"b":2}`, `{"a":1,"b"_:2}`, `{"a":1,"b":_2}`, `{"a":1,"b":2_}`,
			`[[_1,2_],_{_"a"_:_1_,_"b"_:_2_}_]`,
		} {
			inputs = append(inputs, strings.ReplaceAll(pattern, "_", space))
		}
	}
	return append(inputs,
		`[[1,2],{"a":1,"b":2}]`, `{"a":1,"b":[1,2]}`,
		"{\r\n  \"a\": 1,\r\n  \"b\": [\r\n    1,\r\n    2\r\n  ]\r\n}\r\n",
		"{\n\t\"a\": 1,\n\t\"b\": [\n\t\t1,\n\t\t2\n\t]\n}\n",
		"{\r\n  \"a\": 1,\r\n  \"b\": [\r\n    1,\r\n    3\r\n  ]\r\n}\r\n",
		"{\r  \"b\": [\r    1,\r    2\r  ],\r  \"a\": 1\r}",
	)
}

// Texts the first adversary review of slice A5 found no test for.
func jsonReviewInputs() []string {
	return []string{
		// Bytes that are not JSON white space, after and inside a value.
		"null\f", "null\v", "null\u00a0", "1\f", "[1\f]", "[\f1]", "[1\v]", "[\v1]", "[1\u00a0]", "[\u00a01]", "[1,\f2]", "{\"a\":\f1}", "{\f\"a\":1}", "{\"a\"\v:1}", "[]\f", "{}\v",
		// Wrong literals of the right length.
		`nule`, `nulL`, `nUll`, `trux`, `tRue`, `truE`, `falsy`, `falsE`, `fAlse`, `nope`, `tree`,
		`[nule]`, `[nulL]`, `[trux]`, `[tRue]`, `[falsy]`, `[falsE]`, `{"a":nule}`, `{"a":trux}`, `{"a":falsy}`,
		// A number big.Rat refuses, with text after it.
		`1e1000001 `, ` 1e1000001`, `[1e1000001 ]`, `[ 1e1000001]`, `[1e1000001,2]`, `[ 1e1000001 , 2 ]`, `[1e1000001,3]`, `[1E1000001,2]`, `[2,1e1000001]`,
		`{"a":1e1000001,"b":1}`, `{"b":1,"a":1e1000001}`, `{"a":1e1000001,"b":2}`, `{"a":1e1000001 ,"b":1}`, `{"a":0e99999999999999999999,"b":1}`, `{"b":1,"a":0e99999999999999999999}`,
		// Surrogate escapes that are not a pair.
		`"\ud83d\ue000"`, `"\ufffd\ue000"`, `"\ud83d\uffff"`, `"\ufffd\uffff"`, `"\udc00\udc00"`, `"\ue000\udc00"`, `"\ue000\ufffd"`, `"\uffff\udc00"`, `"\uffff\ufffd"`,
		`"\ud800\ud7ff"`, `"\ufffd\ud7ff"`, `"\udbff\udc00"`, `"\udbff\ue000"`, `"\udfff\udc00"`, `"\ud800\udbff"`, `"\udfff\udfff"`, `"\uffff"`, `"\ud83d\ud83d\udc00"`,
		// Signs in an exponent.
		`1e+-1`, `1e--1`, `1e++1`, `1e-+1`, `1e+-`, `1E--1`, `1e-1-`,
		// Escapes JSON does not have.
		`"\v"`, `"\e"`, `"\N"`, `"\T"`, `"\B"`,
		// Arrays and objects of four and more members that differ in one.
		`[1,2,3,true]`, `[1,2,3,false]`, `[1,2,3,null]`, `[true,1,2,3]`, `[false,1,2,3]`, `[1,true,2,3]`, `[1,false,2,3]`, `[1,2,3,4,"a"]`, `[1,2,3,4,"b"]`, `[1,2,3,4,5.0]`, `[1,2,3,4,5]`, `[1,2,3,4,6]`,
		`{"a":1,"b":2,"c":3,"d":true}`, `{"a":1,"b":2,"c":3,"d":false}`, `{"d":true,"c":3,"b":2,"a":1}`, `{"d":false,"c":3,"b":2,"a":1}`, `{"a":true,"b":2,"c":3,"d":4}`, `{"a":false,"b":2,"c":3,"d":4}`,
		`[[true,true],[true,true],[true,true]]`, `[[true,true],[true,true],[true,false]]`, `[[false,true],[true,true],[true,true]]`,
	}
}

// keyed is an object with the keys k01 to the count given, each with the
// value 1, in rising or falling order.
func keyed(count int, rising bool) string {
	members := make([]string, count)
	for index := range members {
		number := index + 1
		if !rising {
			number = count - index
		}
		members[index] = fmt.Sprintf(`"k%02d":1`, number)
	}
	return "{" + strings.Join(members, ",") + "}"
}

// Long strings, long keys, many keys and long numbers that differ at
// their ends.
func jsonLongInputs() []string {
	a64, a200 := strings.Repeat("a", 64), strings.Repeat("a", 200)
	digits := strings.Repeat("123456789", 67)
	return []string{
		`"` + a64 + `"`, `"` + a64 + `b"`, `"` + a64 + `c"`, `"` + a64 + `\u0062"`, `"` + a200 + `x"`, `"` + a200 + `y"`, `"` + a200 + `\u0078"`,
		`{"` + a64 + `b":1}`, `{"` + a64 + `c":1}`, `{"aaaaaaaaaaaaaaaab":1}`, `{"aaaaaaaaaaaaaaaac":1}`, `{"aaaaaaaaaaaaaaaa\u0062":1}`,
		keyed(20, true), keyed(20, false), keyed(21, true), keyed(19, true),
		strings.Replace(keyed(20, true), `"k20":1`, `"k21":1`, 1), strings.Replace(keyed(20, false), `"k20":1`, `"k21":1`, 1), strings.Replace(keyed(20, true), `"k20":1`, `"k20":2`, 1),
		strings.Replace(keyed(20, true), `"k17":1`, `"k17x":1`, 1), strings.Replace(keyed(20, false), `"k17":1`, `"k17x":1`, 1),
		digits + `1`, digits + `2`, digits + `1e0`, digits + `.1e1`, digits + `10e-1`, `-` + digits + `1`, `0.` + digits + `1`, `0.` + digits + `2`, digits + `1e-604`,
	}
}

// distinct is inputs, after checking that none is listed twice.
func distinct(inputs []string) []string {
	seen := map[string]bool{}
	for _, input := range inputs {
		if seen[input] {
			panic("json equality input listed twice: " + input)
		}
		seen[input] = true
	}
	return inputs
}

// Literals, white space, empty input and trailing data.
func jsonLiteralInputs() []string {
	return []string{
		`null`, `true`, `false`, ` null `, "\t\r\n null \t\r\n", "null\n", " true", "false ",
		``, ` `, "\n", "\t", "\r",
		`Null`, `NULL`, `nul`, `nulll`, `True`, `tru`, `fals`, `falsey`, `nil`, `undefined`,
		`truefalse`, `true false`, `null null`, `nullnull`, `null x`, `null,`, `,null`,
		"\fnull", "\vnull", "\u00a0null", "\ufeffnull", "null\x00", "\x00", "null\ufeff",
		`//c` + "\nnull", `null//c`, `/* c */null`, `null # c`,
	}
}

// Strings: escapes, unicode, surrogate escapes and bytes that are not UTF-8.
func jsonStringInputs() []string {
	return []string{
		`""`, `"a"`, `"A"`, `"a "`, `" a"`, `"ab"`, `"ba"`, ` "a" `, `"\u0061"`, `"\u0041"`, `"\u0061b"`,
		`"\""`, `"\u0022"`, `"\\"`, `"\u005c"`, `"\u005C"`, `"\/"`, `"/"`, `"\u002f"`,
		`"\b"`, `"\u0008"`, `"\f"`, `"\u000c"`, `"\n"`, `"\u000a"`, `"\u000A"`, `"\r"`, `"\u000d"`, `"\t"`, `"\u0009"`,
		`"\b\f\n\r\t"`, `"\u0008\u000c\u000a\u000d\u0009"`, `"\\n"`, `"n"`, `"\\u0061"`,
		`"\u0000"`, `"\u0001"`, `"\u001f"`, `"\u007f"`, "\"\x7f\"",
		`"é"`, `"\u00e9"`, `"\u00E9"`, `"e\u0301"`, `"É"`, `"☃"`, `"\u2603"`, `"quote \"é\" ☃ \\ end"`, `"quote \u0022\u00e9\u0022 \u2603 \u005c end"`,
		`"😀"`, `"\ud83d\ude00"`, `"\uD83D\uDE00"`, `"\ud83d\ude01"`, `"\ud83c\ude00"`, `"\ud800\udc00"`, `"𐀀"`, `"\udbff\udfff"`, "\"\U0010ffff\"",
		`"\ud83d"`, `"\ude00"`, `"\ufffd"`, `"\uFFFD"`, "\"\ufffd\"", `"\ud800"`, `"\udbff"`, `"\udc00"`, `"\udfff"`, `"\ud7ff"`, `"\ue000"`, "\"\ud7ff\"", "\"\ue000\"",
		`"\ud83dx"`, `"\ufffdx"`, `"\ud83d\u0041"`, `"\ufffdA"`, `"\ude00\ud83d"`, `"\ufffd\ufffd"`, `"\ud83d\ud83d"`,
		`"\ud83d\ud83d\ude00"`, `"\ufffd😀"`, `"\ud83d\ude00\ude00"`, `"😀\ufffd"`, `"\ud83d\\ude00"`, `"\ufffd\\ude00"`, `"\ud83d\n"`, `"\ufffd\n"`,
		"\"\xff\"", "\"\x80\"", "\"\xe2\x82\"", `"€"`, `"\u20ac"`, "\"\xc0\x80\"", "\"\xed\xa0\x80\"", `"\ufffd\ufffd\ufffd"`,
		"\"\xf4\x90\x80\x80\"", `"\ufffd\ufffd\ufffd\ufffd"`, "\"a\xffb\"", `"a\ufffdb"`, "\"\xe2\x82a\"", `"\ufffd\ufffda"`, "\"\xf0\x9f\x98\"",
		`"null"`, `"true"`, `"false"`, `"1"`, `"1.0"`, `"[]"`, `"{}"`,
	}
}

// Texts that look like strings and are not JSON.
func jsonInvalidStringInputs() []string {
	return []string{
		`"`, `"a`, `a"`, `a`, `'a'`, `"a\"`, `"\`, `"\"`, `"a""b"`, `"a" "b"`, `"a"b`, `"a",`,
		`"\a"`, `"\x41"`, `"\U0041"`, `"\u"`, `"\u12"`, `"\u123"`, `"\u12G4"`, `"\u+041"`, `"\u 041"`, `"\'"`, `"\0"`, `"\ "`,
		"\"a\x01\"", "\"\t\"", "\"\n\"", "\"\r\"", "\"\x00\"", "\"\x1f\"", "\xff", "\"a\"\xff",
	}
}

// Numbers Go's math/big parses: the same number in several notations, and
// numbers that differ only beyond what a float64 holds.
func jsonNumberInputs() []string {
	return []string{
		`0`, `-0`, `0.0`, `-0.0`, `0e0`, `0E5`, `0e-5`, `0e+5`, `0.000`, `-0e-0`, `0.0e10`, ` 0 `,
		`1`, `1.0`, `1e0`, `1E0`, `1e+0`, `1e-0`, `10e-1`, `0.1e1`, `100e-2`, `0.01e2`, `1.00`, `1.0E+0`, `1000e-3`, `0.001E3`,
		`-1`, `-1.0`, `-1e0`, `-10e-1`, `-0.1e1`,
		`10`, `1e1`, `1E1`, `1e+1`, `1e01`, `10.0`, `100e-1`, `0.1e2`, `1.0e1`, `100`, `1e2`, `10e1`, `101`, `110`, `1.01e2`, `11`, `1.1e1`,
		`0.1`, `1e-1`, `0.10`, `10e-2`, `0.01`, `1e-2`, `0.010`, `0.001`, `-0.1`, `-1e-1`,
		`0.5`, `5e-1`, `50e-2`, `5`, `2.5`, `2.50`, `25e-1`, `0.25e1`, `-2.5`, `12.5`, `1.25e1`, `125e-1`, `12.50`, `12.6`, `12.05`, `12.005`, `1.2005e1`,
		`2`, `3`, `12`, `21`, `120`, `1.2e2`, `1.20e2`, `102`, `1.02e2`, `1002`, `1.002e3`, `1020`,
		`9007199254740992`, `9007199254740993`, `9007199254740992.0`, `9.007199254740992e15`, `9.007199254740993e15`, `9007199254740994`,
		`0.1000000000000000055511151231257827`, `0.30000000000000004`, `0.3`, `0.30000000000000000`,
		`123456789012345678901234567890123456789012345678901234567890`, `123456789012345678901234567890123456789012345678901234567891`,
		`123456789012345678901234567890123456789012345678901234567890e0`, `1.2345678901234567890123456789012345678901234567890123456789e59`,
		`12345678901234567890123456789012345678901234567890123456789e1`, `-123456789012345678901234567890123456789012345678901234567890`,
		`0.000000000000000000000000000000000000000000000000000000000001`, `1e-60`, `0.000000000000000000000000000000000000000000000000000000000002`,
		`1` + strings.Repeat("0", 400), `1e400`, `10e399`, `1e401`, `1e-400`, `0.1e-399`, `0.` + strings.Repeat("0", 399) + `1`, `1e-401`,
		`1.7976931348623157e308`, `1.7976931348623158e308`, `17976931348623157e292`, `5e-324`, `4.9e-324`, `2e308`, `-2e308`,
	}
}

// Exponents at and past the limits of Go's big.Rat.SetString, which refuses
// an exponent that does not fit an int64 and, for a mantissa that is not
// zero, a power of ten beyond a million either way.
func jsonExponentInputs() []string {
	return []string{
		`1e1000000`, `10e999999`, `1e1000001`, `1E1000001`, `1e+1000001`, `10e1000000`, `1.0e1000001`, `0.1e1000002`,
		`1e-1000000`, `0.1e-999999`, `1e-1000001`, `0.1e-1000000`, `10e-1000001`, `1E-1000001`, `0.10e-1000000`, `0.10e-1000001`,
		`0e1000001`, `0e-1000001`, `0.0e1000001`, `0e9223372036854775807`, `0e-9223372036854775808`,
		`0e9223372036854775808`, `0E9223372036854775808`, `0e-9223372036854775809`, `0e99999999999999999999`, `0.0e99999999999999999999`, `-0e99999999999999999999`,
		`1e99999999999999999999`, `1e9223372036854775807`, `1e9223372036854775808`, `1e-9223372036854775808`, `1.5e-9223372036854775808`, `1.5e9223372036854775807`,
		`0e00000000000000000000001`, `1e00000000000000000000001`, `1e-00000000000000000000001`, `1e+00000000000000000000001`,
		`[1e1000001]`, `[1E1000001]`, `{"a":1e1000001}`, `{"a":10e1000000}`, `{"a":0e99999999999999999999}`,
	}
}

// Texts that look like numbers and are not JSON.
func jsonInvalidNumberInputs() []string {
	return []string{
		`01`, `00`, `-`, `+1`, `+0`, `1.`, `0.`, `.5`, `-.5`, `1e`, `1E`, `1e+`, `1e-`, `-01`, `1.e1`, `1.5.5`, `--1`, `1e1.5`, `1e1e1`,
		`0x10`, `0b1`, `0o7`, `1_000`, `1,000`, `Infinity`, `-Infinity`, `NaN`, `1 2`, `1 1`, `1,`, `1a`, `1-`, `1+1`, `-a`, `- 1`, `1 .0`, `1. 0`, `1e 1`,
		"\u0663", `1f`, `1.0f`, `1d`, `1L`, `0e`, `-0.`, `1.0.`, `1/2`, `1p1`, `0x1p1`,
	}
}

// Arrays: order matters, length matters, nesting is compared.
func jsonArrayInputs() []string {
	return []string{
		`[]`, `[ ]`, "[\n]", ` [] `, `[1]`, `[1.0]`, `[ 1 ]`, `[1e0]`, `[2]`, `[1,2]`, `[2,1]`, `[1, 2]`, `[ 1 , 2 ]`, `[1.0,2.0]`, `[1,2,3]`, `[1,3,2]`,
		counting(300, `300`), counting(300, `3e2`), counting(300, `301`), counting(299, `299`), counting(300, `"300"`), `[1,2,4]`, `[1,1]`, `[2,2]`,
		`[[1,2]]`, `[[1],[2]]`, `[[1],2]`, `[1,[2]]`, `[[]]`, `[[],[]]`, `[[[]]]`, `[[],[[]]]`, `[[[]],[]]`,
		`[null]`, `[true]`, `[false]`, `[0]`, `[""]`, `["1"]`, `[[1]]`, `[{}]`, `[{"a":1}]`, `[{"a":1.0}]`, `[{"a":2}]`,
		`[1,[2,[3,[4]]]]`, `[1,[2,[3,[4.0]]]]`, `[1,[2,[3,[5]]]]`, `[1,[2,[3,[4]],5]]`, `[[[[1],2],3],4]`, `[[[[1.0],2e0],3],4]`, `[[[[1],2],4],3]`,
		`["a","b"]`, `["b","a"]`, `["a", "b"]`, `["a","b","c"]`, `["a"]`, `[true,false,null]`, `[false,true,null]`, `[true,false]`, `[null,null]`, `[null,null,null]`,
		`[1,"a",null,true,{"b":[2]}]`, `[ 1 , "a" , null , true , { "b" : [ 2.0 ] } ]`, `[1,"a",null,true,{"b":[3]}]`, `[1,"a",null,true,{"c":[2]}]`,
		`[1,]`, `[,1]`, `[,]`, `[1,,2]`, `[1 2]`, `[`, `]`, `[1`, `[1,`, `[1,2`, `[1]]`, `[[1]`, `[1][2]`, `[1] [2]`, `[] []`, `[] 1`, `[]]`, `[1}`, `[1;2]`, `[1:2]`, `(1)`, `[a]`, `["a]`, `[1,2}`, `[],`, `[] x`,
	}
}

// Objects: key order and white space do not matter, and of a key written
// more than once Go's decoder keeps the last value.
func jsonObjectInputs() []string {
	return []string{
		`{}`, `{ }`, "{\n}", ` {} `, `{"a":1}`, `{"a":1.0}`, `{ "a" : 1 }`, "{\n\t\"a\": 1\n}", `{"a":2}`, `{"b":1}`, `{"A":1}`, `{"a ":1}`, `{"aa":1}`,
		`{"a":1,"b":2}`, `{"b":2,"a":1}`, `{"a":2,"b":1}`, `{"b":1,"a":2}`, `{"a":1,"b":2,"c":3}`, `{"c":3,"a":1,"b":2}`, `{"a":1,"b":2,"c":4}`, `{"a":1,"b":2,"d":3}`, `{"a":1,"c":2}`,
		`{"a":1,"a":2}`, `{"a":2,"a":1}`, `{"a":1,"a":1}`, `{"a":2,"a":2}`, `{"a":1,"b":2,"a":3}`, `{"a":3,"b":2}`, `{"b":2,"a":3}`, `{"a":1,"a":2,"a":3}`, `{"a":3}`,
		`{"a":{"b":1,"b":2}}`, `{"a":{"b":2}}`, `{"a":{"b":1}}`, `{"a":[1,2,3],"a":1}`, `{"a":1,"a":[1,2,3]}`, `{"a":[1,2,3]}`, `{"a":{"a":1},"a":{"a":2}}`, `{"a":{"a":2}}`,
		`{"\u0061":1}`, `{"a":1,"\u0061":2}`, `{"\u0061":2,"a":1}`, `{"":1}`, `{"":1,"":2}`, `{"":2}`, `{"":{"":{}}}`, `{"": {"": {}}}`,
		`{"\ud800":1,"\udc00":2}`, `{"\ufffd":2}`, `{"\ufffd":1}`, "{\"\xff\":1}", "{\"\xff\":1,\"\\ufffd\":2}", `{"\ud83d\ude00":1}`, `{"😀":1}`, `{"é":1,"e":2}`, `{"e":2,"\u00e9":1}`,
		`{"a":null}`, `{"a":true}`, `{"a":false}`, `{"a":"1"}`, `{"a":"a"}`, `{"a":[]}`, `{"a":{}}`, `{"a":[1]}`, `{"a":0}`, `{"a":""}`, `{"a":[null]}`, `{"a":{"a":null}}`,
		`{"a":[1,2]}`, `{"a":[2,1]}`, `{"a":[1,2],"b":[3,4]}`, `{"b":[3,4],"a":[1,2]}`, `{"b":[1,2],"a":[3,4]}`,
		`{"a":{"b":{"c":[1,{"d":2}]}}}`, `{ "a" : { "b" : { "c" : [ 1.0 , { "d" : 2e0 } ] } } }`, `{"a":{"b":{"c":[1,{"d":3}]}}}`, `{"a":{"b":{"c":[{"d":2},1]}}}`, `{"a":{"b":{"d":[1,{"d":2}]}}}`,
		`[{"a":1,"b":2},{"c":3}]`, `[{"b":2,"a":1},{"c":3}]`, `[{"c":3},{"a":1,"b":2}]`, `[{"a":1,"b":2},{"c":3},{}]`,
		`{"x":{"a":1,"b":2},"y":{"c":3,"d":4}}`, `{"y":{"d":4,"c":3},"x":{"b":2,"a":1}}`, `{"x":{"c":3,"d":4},"y":{"a":1,"b":2}}`, `{"y":{"d":4,"c":3},"x":{"b":2,"a":1.5}}`,
		`{"count":1e0,"message":"same"}`, `{"message": "same", "count": 1.0}`, `{"count":9007199254740992}`, `{"count":9007199254740993}`, `{"message":"same"}`,
		`{"carrier":"north","price":12.5}`, `{"price":1.25e1,"carrier":"north"}`, `{"carrier":"north","price":12.6}`, `{"carrier":"south","price":12.5}`, `{"carrier":"north","price":"12.5"}`,
		`{"carrier":"north","price":12.5,"days":2}`, `{"carrier":"north"}`, `{"Carrier":"north","price":12.5}`,
	}
}

// Texts that look like objects and are not JSON, a repeated key among them
// whose first value is not JSON.
func jsonInvalidObjectInputs() []string {
	return []string{
		`{"a":1,}`, `{,"a":1}`, `{,}`, `{"a"}`, `{"a":}`, `{"a" 1}`, `{"a"::1}`, `{"a":1:2}`, `{a:1}`, `{'a':1}`, `{1:1}`, `{null:1}`, `{"a":1 "b":2}`, `{"a":1,,"b":2}`, `{"a":1;"b":2}`,
		`{"a":1`, `{"a":1,`, `{"a":1,"b"`, `{"a":1,"b":`, `{"a"`, `{"a":`, `{"`, `{`, `}`, `{"a":1}}`, `{{"a":1}`, `{"a":1}{"a":1}`, `{"a":1} {"a":1}`, `{"a":1} x`, `{"a":1},`, `{} {}`, `{}}`, `{"a":1]`, `{[]}`, `{"a":[}`, `{"a":{]}`, `["a":1]`,
		`{"a":x,"a":1}`, `{"a":1,"a":x}`, `{"a":01,"a":1}`, `{"a":[1,],"a":1}`, `{"a\x":1}`, `{"a":1,"b":2,}`, `{"a"=1}`, `{"a":undefined}`, "{\"a\x01\":1}",
	}
}

// Deep and wide values, with a few shallow ones to compare them with. Go's
// decoder refuses more than 10000 arrays and objects open at once; it does
// not limit how many a value holds in all. They have their own table,
// json_equality_deep.json, because each is thousands of bytes long.
func jsonDeepInputs() []string {
	return distinct([]string{
		nested(`[`, 10000, ``, `]`), nested(`[`, 10001, ``, `]`), nested(`[`, 9999, `[ ]`, `]`),
		nested(`[`, 10000, `1`, `]`), nested(`[`, 10000, `1.0`, `]`), nested(`[`, 10000, `2`, `]`), nested(`[`, 10001, `1`, `]`),
		nested(`{"":`, 10000, `1`, `}`), nested(`{"":`, 10000, `1e0`, `}`), nested(`{"":`, 10000, `2`, `}`), nested(`{"":`, 10001, `1`, `}`),
		nested(`{"":`, 9999, `{}`, `}`), nested(`{"":`, 10000, `{}`, `}`), nested(`{"":`, 9999, `[]`, `}`), nested(`[`, 10000, `{}`, `]`),
		nested(`[{"a":`, 5000, `1`, `}]`), nested(`[{"a":`, 5000, `1.0`, `}]`), nested(`[{"a":`, 5000, `[]`, `}]`),
		nested(`[`, 10000, ``, ``), nested(`[`, 10000, `]`, `]`),
		siblings(`[]`, 10000, `[]`), siblings(`[ ]`, 10000, `[]`), siblings(`[]`, 10000, `[0]`), siblings(`[]`, 10001, `[]`),
		siblings(`{}`, 10000, `{}`), siblings(`{ }`, 10000, `{}`), siblings(`{}`, 10000, `{"a":1}`), siblings(`[[]]`, 6000, `{}`), siblings(`[[]]`, 6000, `{ }`),
		counting(1001, `1001`), counting(1001, `1.001e3`), counting(1001, `1002`), counting(1002, `1002`),
		`[]`, `{}`, `1`, `[1]`, `{"":1}`, `[`,
	})
}

// idempotencyCase is one prepared event compared with a stored one, and the
// text store.IdempotencyConflictReason returns: empty for an identical retry.
type idempotencyCase struct {
	Name               string `json:"name"`
	PreparedSchemaType string `json:"prepared_schema_type"`
	PreparedData       string `json:"prepared_data"`
	StoredSchemaType   string `json:"stored_schema_type"`
	StoredData         string `json:"stored_data"`
	Reason             string `json:"reason"`
}

// idempotencyTable holds Go's two reason constants and the cases.
type idempotencyTable struct {
	SchemaTypeReason string            `json:"schema_type_reason"`
	PayloadReason    string            `json:"payload_reason"`
	Cases            []idempotencyCase `json:"cases"`
}

func idempotencyCases() idempotencyTable {
	table := idempotencyTable{SchemaTypeReason: store.IdempotencySchemaTypeReason, PayloadReason: store.IdempotencyPayloadReason}
	cases := []idempotencyCase{
		{Name: "identical JSON with different object order and numeric notation", PreparedSchemaType: "event_v1", PreparedData: `{"count":1e0,"message":"same"}`, StoredSchemaType: "event_v1", StoredData: `{"message": "same", "count": 1.0}`},
		{Name: "different large integer payload", PreparedSchemaType: "event_v1", PreparedData: `{"count":9007199254740992}`, StoredSchemaType: "event_v1", StoredData: `{"count":9007199254740993}`},
		{Name: "different schema type with identical payload", PreparedSchemaType: "event_v2", PreparedData: `{"message":"same"}`, StoredSchemaType: "event_v1", StoredData: `{"message":"same"}`},
		{Name: "different schema type and different payload", PreparedSchemaType: "quote_received_v2", PreparedData: `{"carrier":"north"}`, StoredSchemaType: "quote_received_v1", StoredData: `{"carrier":"south"}`},
		{Name: "different schema type and a prepared payload that is not JSON", PreparedSchemaType: "quote_received_v2", PreparedData: `{`, StoredSchemaType: "quote_received_v1", StoredData: `{"carrier":"north"}`},
		{Name: "same schema type and the same bytes", PreparedSchemaType: "quote_received_v1", PreparedData: `{"carrier":"north","price":12.5}`, StoredSchemaType: "quote_received_v1", StoredData: `{"carrier":"north","price":12.5}`},
		{Name: "same schema type and the same bytes that are not JSON", PreparedSchemaType: "quote_received_v1", PreparedData: `{"carrier":`, StoredSchemaType: "quote_received_v1", StoredData: `{"carrier":`},
		{Name: "same schema type and two empty payloads", PreparedSchemaType: "quote_received_v1", StoredSchemaType: "quote_received_v1"},
		{Name: "same schema type and a stored payload that is not JSON", PreparedSchemaType: "quote_received_v1", PreparedData: `{"carrier":"north"}`, StoredSchemaType: "quote_received_v1", StoredData: `{"carrier":"north"`},
		{Name: "schema types that differ in case", PreparedSchemaType: "Quote_Received_v1", PreparedData: `{}`, StoredSchemaType: "quote_received_v1", StoredData: `{}`},
		{Name: "schema types that differ by a trailing space", PreparedSchemaType: "quote_received_v1 ", PreparedData: `{}`, StoredSchemaType: "quote_received_v1", StoredData: `{}`},
		{Name: "two empty schema types and equal payloads", PreparedData: `[1,2]`, StoredData: `[1.0,2.0]`},
		{Name: "an empty prepared schema type", PreparedData: `{}`, StoredSchemaType: "quote_received_v1", StoredData: `{}`},
		{Name: "an empty stored schema type", PreparedSchemaType: "quote_received_v1", PreparedData: `{}`, StoredSchemaType: "", StoredData: `{}`},
		{Name: "schema types that differ by a leading space", PreparedSchemaType: " quote_received_v1", PreparedData: `{}`, StoredSchemaType: "quote_received_v1", StoredData: `{}`},
		{Name: "a stored schema type with a leading tab", PreparedSchemaType: "quote_received_v1", PreparedData: `{}`, StoredSchemaType: "\tquote_received_v1", StoredData: `{}`},
		{Name: "the payloads exchanged with the schema types the same", PreparedSchemaType: "quote_received_v1", PreparedData: `{"price":12.6}`, StoredSchemaType: "quote_received_v1", StoredData: `{"price":12.5}`},
	}
	for index := range cases {
		c := &cases[index]
		c.Reason = store.IdempotencyConflictReason(
			store.PreparedEvent{SchemaType: c.PreparedSchemaType, Data: []byte(c.PreparedData)},
			store.StoredEventContent{SchemaType: c.StoredSchemaType, Data: []byte(c.StoredData)},
		)
	}
	table.Cases = cases
	return table
}

// namedValue is one exported constant of package sse and its string value.
type namedValue struct {
	Name  string `json:"name"`
	Value string `json:"value"`
}

// sseTable is what package sse exports: the string value of every
// CloseReason and ObservationType, the two default durations in
// nanoseconds, and the error sse.NewHandler returns for a configuration.
//
// A config case is [heartbeat, maximum connection duration, write timeout,
// mask, index into Errors]. The durations are nanoseconds. The mask selects
// the QueryOptions as in query_options.json, with the "typical" values.
// Errors[0] is "" for a configuration NewHandler accepts. The store, the
// resolvers and the marshaller are present in every case.
type sseTable struct {
	CloseReasons          []namedValue `json:"close_reasons"`
	ObservationTypes      []namedValue `json:"observation_types"`
	MaxConnectionDuration int64        `json:"default_max_connection_duration_ns"`
	WriteTimeout          int64        `json:"default_write_timeout_ns"`
	Options               []string     `json:"options"`
	Errors                []string     `json:"errors"`
	Config                [][5]int64   `json:"config"`
}

func sseCases() sseTable {
	table := sseTable{
		CloseReasons: []namedValue{
			{"CloseReasonRequestCancelled", string(sse.CloseReasonRequestCancelled)},
			{"CloseReasonMaxDuration", string(sse.CloseReasonMaxDuration)},
			{"CloseReasonWriteTimeout", string(sse.CloseReasonWriteTimeout)},
			{"CloseReasonWriteError", string(sse.CloseReasonWriteError)},
			{"CloseReasonStreamEnded", string(sse.CloseReasonStreamEnded)},
			{"CloseReasonStreamError", string(sse.CloseReasonStreamError)},
			{"CloseReasonMarshalError", string(sse.CloseReasonMarshalError)},
		},
		ObservationTypes: []namedValue{
			{"ObservationConnectionOpened", string(sse.ObservationConnectionOpened)},
			{"ObservationConnectionClosed", string(sse.ObservationConnectionClosed)},
			{"ObservationEventSent", string(sse.ObservationEventSent)},
			{"ObservationHeartbeatSent", string(sse.ObservationHeartbeatSent)},
		},
		MaxConnectionDuration: int64(sse.DefaultMaxConnectionDuration),
		WriteTimeout:          int64(sse.DefaultWriteTimeout),
		Options:               queryOptionCases().Options,
		Errors:                []string{""},
	}
	errorIndex := map[string]int64{"": 0}
	add := func(heartbeat, maximum, write time.Duration, mask int) {
		text := sseConfigError(heartbeat, maximum, write, mask)
		index, known := errorIndex[text]
		if !known {
			index = int64(len(table.Errors))
			errorIndex[text] = index
			table.Errors = append(table.Errors, text)
		}
		table.Config = append(table.Config, [5]int64{int64(heartbeat), int64(maximum), int64(write), int64(mask), index})
	}
	for _, heartbeat := range []time.Duration{0, 1, time.Second} {
		for mask := 0; mask < 1<<len(table.Options); mask++ {
			add(heartbeat, 0, 0, mask)
		}
	}
	// Mask 9 is SinceSequence with FromNow, which the store refuses.
	for _, limits := range [][2]time.Duration{{1, 0}, {0, 1}, {time.Second, time.Hour}} {
		for _, heartbeat := range []time.Duration{0, time.Second} {
			for _, mask := range []int{0, 9} {
				add(heartbeat, limits[0], limits[1], mask)
			}
		}
	}
	// Heartbeats longer and shorter than each limit: no rule compares them.
	for _, heartbeat := range []time.Duration{1, time.Minute, time.Hour} {
		for _, maximum := range []time.Duration{0, 1, time.Second, 2 * time.Hour} {
			for _, write := range []time.Duration{1, time.Millisecond, 15 * time.Second, 49 * time.Hour} {
				add(heartbeat, maximum, write, 0)
				add(heartbeat, maximum, write, 9)
			}
		}
	}
	return table
}

// sseConfigError is the text of the error sse.NewHandler returns for a
// configuration that is complete apart from the values given, or "".
func sseConfigError(heartbeat, maximum, write time.Duration, mask int) string {
	values := queryOptionValues{since: 3, to: 9, atLeast: 7, latest: 2, interval: time.Minute, fromTime: time.Unix(3600, 0).UTC(), schema: "quote_received"}
	_, err := sse.NewHandler(sse.Config[string]{
		Store:      memorystore.New(gotoes.NewTypeRegistry()),
		Subscriber: func(*http.Request) (string, error) { return "subscriber-a", nil },
		ReadScope: authorise.ReadScopeResolverFunc[string](func(context.Context, string) (authorise.ReadGrant[string], error) {
			return authorise.ReadGrant[string]{}, nil
		}),
		Heartbeat:             heartbeat,
		MarshalData:           func(event gotoes.Event) ([]byte, error) { return json.Marshal(event.Data) },
		MaxConnectionDuration: maximum,
		WriteTimeout:          write,
		QueryOptions:          optionsFor(mask, values),
	})
	if err != nil {
		return err.Error()
	}
	return ""
}
