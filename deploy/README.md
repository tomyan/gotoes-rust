# The development server's container image

**For development only.** The image runs `gotoes-dev-server`: the routes of `gotoes-server` over a memory store, which loses every event when the container stops.

**One process per store file.** The binary can also serve a SQLite store on a file (its documentation, `crates/gotoes-dev-server/src/main.rs`, says how); the image does not. A SQLite file is served by one process: several processes, or several containers, sharing one file are not supported, and nothing detects a second.

**The image checks no caller.** The development server has no authorisation. The image sets `GOTOES_DEV_SERVER_TRUST=every-caller`, which lets the binary listen on `0.0.0.0:8080` inside the container; without it the binary refuses any address that is not loopback. At start the binary writes to standard error:

```text
gotoes-dev-server: warning: no caller is checked: 0.0.0.0:8080 is not a loopback address, and GOTOES_DEV_SERVER_TRUST=every-caller is set
gotoes-dev-server: listening on http://0.0.0.0:8080
```

**Publish the port on `127.0.0.1` only**, so that only programs on your own machine can reach it. Anyone who can reach the port can append, read and stream every event. Publishing it on another address (`-p 8080:8080`, which publishes on every address of the host) is a choice the binary does not stop.

**Nothing is pushed to a registry.** Build the image yourself from this repository.

## Run it

From the repository root, with Docker's BuildKit (the default builder since Docker 23):

```sh
docker build -f deploy/Dockerfile -t gotoes-dev-server .
docker run --rm -p 127.0.0.1:8080:8080 gotoes-dev-server
```

or with the example compose file, which publishes `127.0.0.1:8080:8080`:

```sh
docker compose -f deploy/compose.yaml up --build
```

Then, from the host:

```sh
curl http://127.0.0.1:8080/v1/health
curl -X POST http://127.0.0.1:8080/v1/events \
  -H 'Content-Type: application/json' \
  -d '{"aggregate_type": "delivery", "aggregate_id": "delivery-1", "schema_type": "quote_received_v1", "data": {"carrier": "acme", "price_pence": 1250}}'
```

A different address goes after the image name, as the binary's one argument: `docker run --rm -p 127.0.0.1:9000:9000 gotoes-dev-server 0.0.0.0:9000`. The variable stays set, because the image sets it with `ENV`.

## The image

- `deploy/Dockerfile`: a two-stage build. `rust:1.97.0-slim-bookworm` builds the binary (the toolchain of `rust-toolchain.toml`); `gcr.io/distroless/cc-debian12:nonroot` runs it as the user `nonroot` (uid 65532). Both are pinned by digest.
- No `HEALTHCHECK`: the runtime image has no shell and no HTTP client to request `GET /v1/health` with. Check the route from the host, as above.
- On SIGTERM (`docker stop`) the binary shuts down in order: it waits up to 15 s for the requests in progress and up to 5 s for its runtime (`MAPPING.md`, "Shutdown (slice H4)"). `docker stop` kills a container 10 s after SIGTERM by default, so use `docker stop -t 30` to let every step run; the compose file sets `stop_grace_period: 30s`.
- `deploy/Dockerfile.dockerignore` leaves out of the build context everything but `Cargo.toml`, `Cargo.lock`, `rust-toolchain.toml` and `crates/`, so that no other file in your checkout, tracked or not, is copied into the build stage.
