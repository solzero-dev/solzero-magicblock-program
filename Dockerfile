# Solana SBF build container for solz-server-solana
FROM ubuntu:22.04

ENV DEBIAN_FRONTEND=noninteractive

# Base dependencies
RUN apt-get update && apt-get install -y \
    curl \
    build-essential \
    pkg-config \
    libssl-dev \
    ca-certificates \
 && rm -rf /var/lib/apt/lists/*

# Install Rust (toolchain inside the container)
RUN curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y
ENV PATH="/root/.cargo/bin:${PATH}"

# Install Solana CLI + cargo-build-sbf inside the container
# NOTE: you can adjust the Solana version tag if needed
RUN sh -c "$(curl -sSfL https://release.solana.com/v3.0.10/install)" || \
    sh -c "$(curl -sSfL https://release.solana.com/stable/install)"
ENV PATH="/root/.local/share/solana/install/active_release/bin:${PATH}"

# Make sure cargo-build-sbf subcommand is present (from crates.io)
RUN cargo install cargo-build-sbf --force

WORKDIR /app

# Copy workspace sources
COPY . .

# Show tool versions for debugging
RUN rustc --version && cargo --version && cargo-build-sbf --version

# Build the SOL ZERO game server program for SBF
RUN cargo build-sbf --manifest-path=programs/game_server/Cargo.toml --sbf-out-dir=target/deploy || \
    (echo "SBF build failed inside Docker; see logs above" && exit 1)

# Default command: just drop into a shell for inspection
CMD ["bash"]
