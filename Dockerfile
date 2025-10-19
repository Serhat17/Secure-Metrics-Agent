# Multi-stage Dockerfile for Secure Metrics Agent
# Optimized for small image size and security

# Build stage
FROM rust:1.90-slim as builder

WORKDIR /app

# Copy manifests
COPY Cargo.toml ./

# Create dummy source to cache dependencies
RUN mkdir src && \
    echo "fn main() {}" > src/main.rs && \
    cargo build --release && \
    rm -rf src

# Copy actual source code
COPY src ./src
COPY templates ./templates
COPY static ./static

# Build the application
RUN cargo build --release

# Runtime stage
FROM debian:bookworm-slim

# Install minimal dependencies
RUN apt-get update && \
    apt-get install -y --no-install-recommends ca-certificates && \
    rm -rf /var/lib/apt/lists/*

# Create non-root user
RUN useradd -m -u 1001 metrics && \
    mkdir -p /app && \
    chown -R metrics:metrics /app

WORKDIR /app

# Copy binary from builder
COPY --from=builder --chown=metrics:metrics /app/target/release/secure-metrics-agent .

# Switch to non-root user
USER metrics

# Expose port
EXPOSE 8080

# Health check
HEALTHCHECK --interval=30s --timeout=3s --start-period=5s --retries=3 \
    CMD ["/app/secure-metrics-agent", "health"] || exit 1

# Run the application
CMD ["./secure-metrics-agent"]
