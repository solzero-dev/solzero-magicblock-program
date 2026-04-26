FROM rust:1.75 as builder

WORKDIR /app

# Install Solana CLI
RUN curl -sSf https://release.solana.com/v1.18.18/install | sh
ENV PATH="/root/.local/share/solana/install/active_release/bin:$PATH"

# Copy source code
COPY . .

# Build the program
RUN cargo build-sbf --manifest-path Cargo.toml --sbf-out-dir artifacts

# Runtime image
FROM scratch
WORKDIR /app
COPY --from=builder /app/artifacts ./artifacts
CMD ["ls", "-la", "./artifacts"]
