# syntax=docker/dockerfile:1
# API image (research R10). Build context: apps/api. No database needed: SQLX_OFFLINE.
FROM rust:1.100.1-slim-bookworm AS build
WORKDIR /src
ENV SQLX_OFFLINE=true CARGO_TERM_COLOR=never
ARG GIT_SHA=dev
COPY . .
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/src/target \
    GIT_SHA="$GIT_SHA" cargo build --release --locked \
    && cp target/release/api /api

FROM gcr.io/distroless/cc-debian12:nonroot
COPY --from=build /api /usr/local/bin/api
USER nonroot:nonroot
EXPOSE 8080
ENTRYPOINT ["/usr/local/bin/api"]
CMD ["serve"]
