# The control panel: the dashboard's static files and the server. Built from the repository's root:
# docker build -f server/Dockerfile --build-arg BASE_PATH=/panel .
FROM oven/bun:1.5.0-alpine AS bun

FROM node:26-alpine AS dashboard
COPY --from=bun /usr/local/bin/bun /usr/local/bin/bun
RUN apk add --no-cache libstdc++
ARG BASE_PATH=
ENV BASE_PATH=$BASE_PATH NEXT_TELEMETRY_DISABLED=1
WORKDIR /src
COPY dashboard/package.json dashboard/bun.lock ./
RUN bun install --frozen-lockfile
COPY dashboard .
RUN bun run build

FROM rust:1-alpine AS server
RUN apk add --no-cache musl-dev
# .cargo/config.toml links with rust-lld for cross builds; here the image's own cc does it.
ENV CARGO_TARGET_X86_64_UNKNOWN_LINUX_MUSL_LINKER=cc CARGO_TARGET_AARCH64_UNKNOWN_LINUX_MUSL_LINKER=cc
WORKDIR /src
COPY . .
RUN cargo build --release --locked -p server && mkdir /data

FROM scratch
ARG BASE_PATH=
ENV BASE_PATH=$BASE_PATH DATA=/data/panel.db STATIC=/dashboard
COPY --from=server /src/target/release/server /server
COPY --from=dashboard /src/out /dashboard
COPY --from=server --chown=65534:65534 /data /data
USER 65534:65534
VOLUME /data
EXPOSE 8080
ENTRYPOINT ["/server"]
