# syntax=docker/dockerfile:1
# WaBotLearning: one image with the Rust backend, the built panel and the
# Baileys gateway. Build from the repository root:
#   docker build -f deploy/Dockerfile -t wabotlearning:lokal .

FROM node:22-bookworm-slim AS panel
WORKDIR /src
RUN corepack enable
COPY panel/package.json panel/pnpm-lock.yaml panel/
RUN cd panel && pnpm install --frozen-lockfile
COPY panel panel
COPY app/public app/public
RUN cd panel && pnpm build

FROM rust:1-bookworm AS backend
WORKDIR /src/app
COPY app/ .
RUN cargo build --release --target-dir /target \
    && cp /target/release/wabotlearning /wabotlearning

FROM node:22-bookworm-slim AS gateway
WORKDIR /gateway
COPY gateway/package.json gateway/package-lock.json ./
RUN npm ci --omit=dev --no-audit --no-fund
COPY gateway/server.js ./
COPY gateway/lib lib

FROM node:22-bookworm-slim
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates \
    && rm -rf /var/lib/apt/lists/*
WORKDIR /srv/wabotlearning
COPY --from=backend /wabotlearning ./wabotlearning
COPY --from=panel /src/app/public ./public
COPY app/resources ./resources
COPY --from=gateway /gateway ./gateway
RUN mkdir -p storage/app storage/logs gateway/data/wa-credentials gateway/data/wa-status \
    && chown -R node:node storage gateway/data
USER node
ENV SERVER_HOST=0.0.0.0 \
    SERVER_PORT=8000
EXPOSE 8000
CMD ["./wabotlearning"]
