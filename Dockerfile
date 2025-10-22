# Build
FROM rust:1-alpine3.22 AS builder
RUN apk --no-cache add musl-dev perl make libconfig-dev openssl-dev
WORKDIR /contribcard-sticker
COPY src src
COPY static static
COPY templates templates
COPY Cargo.lock Cargo.lock
COPY Cargo.toml Cargo.toml
WORKDIR /contribcard-sticker/src
RUN cargo build --release

# Final stage
FROM alpine:3.22.2
RUN apk --no-cache add ca-certificates font-meslo-nerd && addgroup -S contribcard-sticker && adduser -S contribcard-sticker -G contribcard-sticker
USER contribcard-sticker
WORKDIR /home/contribcard-sticker
COPY --from=builder /contribcard-sticker/target/release/contribcard-sticker /usr/local/bin
