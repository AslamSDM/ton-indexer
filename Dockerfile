FROM rust:1.80.1 as builder

# Install dependencies
RUN apt-get update && \
    apt-get install -y --no-install-recommends \
    build-essential \
    cmake \
    libsodium-dev \
    libsecp256k1-dev \
    lz4 \
    liblz4-dev \
    libssl-dev \
    openssl \ 
    clang && \
    rm -rf /var/lib/apt/lists/*

WORKDIR /usr/src/myapp
COPY . .

RUN cargo build --release

FROM ubuntu:22.04
RUN apt-get update && \
    apt-get install -y --no-install-recommends \
    build-essential \
    cmake \
    libsodium-dev \
    libsecp256k1-dev \
    lz4 \
    liblz4-dev \
    libssl-dev \
    openssl \
    libssl3 \
    ca-certificates \
    clang && \
    rm -rf /var/lib/apt/lists/*
    
# Copy the built binaries
COPY --from=builder /usr/src/myapp/target/release/indexer /usr/local/bin/indexer
COPY --from=builder /usr/src/myapp/target/release/tonville-rpc /usr/local/bin/tonville-rpc
COPY --from=builder /usr/src/myapp/target/release/tonville-sync /usr/local/bin/tonville-sync

EXPOSE 80

CMD ["/usr/local/bin/tonville-rpc"]
