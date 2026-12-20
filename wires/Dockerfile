# ---- frontend ----
FROM node:22-alpine AS frontend
WORKDIR /src
COPY frontend/package.json frontend/package-lock.json* ./
RUN npm install
COPY frontend/ ./
RUN npm run build

# ---- backend ----
FROM rust:1-bookworm AS backend
WORKDIR /src
COPY backend/Cargo.toml ./
# cache dependencies
RUN mkdir src && echo 'fn main() {}' > src/main.rs && cargo build --release && rm -rf src
COPY backend/ ./
RUN touch src/main.rs && cargo build --release

# ---- runtime ----
FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates && rm -rf /var/lib/apt/lists/*
WORKDIR /app
COPY --from=backend /src/target/release/wires /app/wires
COPY --from=frontend /src/dist /app/static
ENV BIND=0.0.0.0:8080 STATIC_DIR=/app/static RUST_LOG=info
EXPOSE 8080
CMD ["/app/wires"]
