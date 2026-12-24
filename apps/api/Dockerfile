# syntax=docker/dockerfile:1
# API image (research R10). Build context: apps/api. No database needed: SQLX_OFFLINE.
FROM rust:1.100.1-slim-bookworm@sha256:2894403668800b13e1f4fb1bc7ef3e24698c7521f25881f689eca511ee1a961e AS build
WORKDIR /src
ENV SQLX_OFFLINE=true CARGO_TERM_COLOR=never
ARG GIT_SHA=dev
COPY . .
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/src/target \
    GIT_SHA="$GIT_SHA" cargo build --release --locked \
    && cp target/release/api /api
# The distroless final stage has no shell: stage the media mount point here (005: a new named
# volume copies this directory's owner, so the nonroot API can create tmp/ and objects/).
RUN mkdir -p /out/platform/media

FROM gcr.io/distroless/cc-debian12:nonroot@sha256:9dac0a79194e45a7da0158a9c6da57b217585af0786db3845d1f0ec1a0dd182f
COPY --from=build /api /usr/local/bin/api
COPY --from=build --chown=nonroot:nonroot /out/platform /var/lib/platform
USER nonroot:nonroot
EXPOSE 8080
ENTRYPOINT ["/usr/local/bin/api"]
CMD ["serve"]
