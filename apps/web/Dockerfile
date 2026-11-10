FROM rust:1-bookworm AS engine
RUN rustup target add wasm32-unknown-unknown \
    && cargo install wasm-bindgen-cli --version 0.2.127 --locked

WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY engine ./engine
RUN cargo build -p govsim-wasm --target wasm32-unknown-unknown --release \
    && wasm-bindgen --target web \
        --out-dir /out \
        target/wasm32-unknown-unknown/release/govsim_wasm.wasm

FROM node:20-bookworm-slim AS build
WORKDIR /app

COPY package.json ./
COPY packages/contracts/package.json packages/contracts/
COPY apps/web/package.json apps/web/
RUN npm install --no-audit --no-fund

COPY tsconfig.base.json ./
COPY packages ./packages
COPY apps/web ./apps/web
COPY db ./db
COPY --from=engine /out apps/web/public/engine/pkg

RUN npm run build --workspace @govsim/web

FROM nginx:1.27-alpine AS runtime
COPY infra/nginx.conf /etc/nginx/conf.d/default.conf
COPY --from=build /app/apps/web/dist /usr/share/nginx/html
EXPOSE 80
