FROM rust:1-alpine AS compilacion
RUN apk add --no-cache build-base
WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY src ./src
RUN cargo build --release --locked

FROM alpine:3.25
RUN apk upgrade --no-cache && \
    apk add --no-cache \
        apprise \
        ca-certificates \
        nmap \
        nmap-nselibs \
        iproute2 \
        tzdata

WORKDIR /app
COPY --from=compilacion /src/target/release/lince /usr/local/bin/lince
COPY templates ./templates
COPY static ./static
RUN mkdir -p /app/data
EXPOSE 5555
CMD ["lince"]
