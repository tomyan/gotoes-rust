# syntax=docker/dockerfile:1
#
# The GoToES development server, for development only. The image checks no
# caller: it sets GOTOES_DEV_SERVER_TRUST=every-caller so that the binary
# listens on 0.0.0.0:8080 inside the container. Publish its port on the
# host's loopback only (127.0.0.1:8080:8080, as compose.yaml does). See
# deploy/README.md. Nothing is pushed to a registry.
#
# Build from the repository root:
#   docker build -f deploy/Dockerfile -t gotoes-dev-server .
#
# Base images are pinned by the digest of their multi-platform index, read
# with `docker buildx imagetools inspect` on 2026-12-18.

# The toolchain of rust-toolchain.toml (1.97.0) on Debian 12, the release
# the runtime image is built on, so that the binary links against the same
# C library.
FROM rust:1.97.0-slim-bookworm@sha256:6d220bf85c74e842a79da63997af8d2e74455c0b8847d8bb3a5888572334991d AS build
WORKDIR /src
COPY . .
# The image's installed toolchain, named here so that rustup does not read
# rust-toolchain.toml and download the gate's components (rustfmt, clippy,
# llvm-tools), which a build does not use.
ENV RUSTUP_TOOLCHAIN=1.97.0
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/src/target \
    cargo build --release --locked -p gotoes-dev-server \
 && cp target/release/gotoes-dev-server /gotoes-dev-server

# Debian 12 with the C library and libgcc, and nothing else: no shell and no
# HTTP client, so the image has no HEALTHCHECK (a check would need a tool
# that requests GET /v1/health). The :nonroot tag runs as the user nonroot
# (uid 65532).
FROM gcr.io/distroless/cc-debian12:nonroot@sha256:9dac0a79194e45a7da0158a9c6da57b217585af0786db3845d1f0ec1a0dd182f
COPY --from=build /gotoes-dev-server /usr/local/bin/gotoes-dev-server
USER nonroot:nonroot
# No caller is checked: the binary refuses 0.0.0.0 without this, and writes
# a warning to standard error with it.
ENV GOTOES_DEV_SERVER_TRUST=every-caller
EXPOSE 8080
ENTRYPOINT ["/usr/local/bin/gotoes-dev-server"]
CMD ["0.0.0.0:8080"]
