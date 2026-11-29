// Command goldengen writes the reference files under golden/ from the Go
// code. scripts/gen-golden copies it into a checkout of gotoesdev/gotoes,
// under internal/, so that it can import the module's internal packages.
package main

import (
	"encoding/json"
	"fmt"
	"go/ast"
	"go/parser"
	"go/token"
	"os"
	"path/filepath"
	"strconv"
	"time"

	"github.com/gotoesdev/gotoes"
	"github.com/gotoesdev/gotoes/internal/event"
	"github.com/gotoesdev/gotoes/internal/filtercontract"
	"github.com/gotoesdev/gotoes/internal/store"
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
	write(os.Args[1], "health.json", healthNames())
	write(os.Args[1], "reserved_keys.json", reservedKeyCases())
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
