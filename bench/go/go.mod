// The Go harness: the same cases as gotoes-bench, on the Go store.
//
// The module path is under github.com/gotoesdev/gotoes so that it may import
// the Go repository's internal HTTP server and client (internal/eventserver,
// internal/eventclient): Go allows an internal package to be imported by any
// package whose path is under the internal directory's parent. The replace
// points at a checkout of gotoesdev/gotoes beside this repository, at the
// commit docs/measurements names.
module github.com/gotoesdev/gotoes/benchlatency

go 1.23.0

require (
	github.com/gotoesdev/gotoes v0.0.0
	github.com/lib/pq v1.10.9
)

require (
	github.com/oklog/ulid/v2 v2.1.0 // indirect
	golang.org/x/sys v0.32.0 // indirect
)

replace github.com/gotoesdev/gotoes => ../../../gotoes
