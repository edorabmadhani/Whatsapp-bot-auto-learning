#!/bin/sh
# Build binary WaBotLearning statis x86_64-unknown-linux-musl + tarball dist/.
# Dua jalur:
#  - Bila Docker tersedia: build di container rust:alpine (jalur utama VPS/Mac).
#  - Bila tidak (VM MUSE tanpa Docker): build lokal dengan rustup + zig cc
#    sebagai compiler C/linker musl (variabel ZIG_DIR bisa diarahkan).
set -eu
cd "$(dirname "$0")/.."
ROOT=$(pwd)
TARGET=x86_64-unknown-linux-musl

if command -v docker >/dev/null 2>&1 && [ "${WABOT_BUILD_LOCAL:-}" != "1" ]; then
  docker run --rm -v "$ROOT":/src -w /src/app rust:alpine sh -c '
    apk add --no-cache musl-dev perl make zig 2>/dev/null || apk add --no-cache musl-dev perl make
    cargo build --release --target x86_64-unknown-linux-musl'
else
  export PATH="$HOME/.cargo/bin:$PATH"
  rustup target add "$TARGET" >/dev/null 2>&1 || true
  if [ -x "$HOME/workspace/tools/bin/zigcc-musl" ]; then
    CC_BIN="$HOME/workspace/tools/bin/zigcc-musl"; CXX_BIN="$HOME/workspace/tools/bin/zigcpp-musl"; AR_BIN="$HOME/workspace/tools/bin/zigar"; LINK_BIN="$(rustc --print sysroot)/lib/rustlib/x86_64-unknown-linux-gnu/bin/rust-lld"
  elif command -v x86_64-linux-musl-gcc >/dev/null 2>&1; then
    CC_BIN=x86_64-linux-musl-gcc; CXX_BIN=x86_64-linux-musl-g++; AR_BIN=x86_64-linux-musl-ar; LINK_BIN=x86_64-linux-musl-gcc
  else
    ZIG_DIR="${ZIG_DIR:-$HOME/workspace/tools/zig-x86_64-linux-0.14.1}"
    BIN_DIR="$(mktemp -d)"
    printf '#!/bin/sh\nexec "%s/zig" cc -target x86_64-linux-musl "$@"\n' "$ZIG_DIR" > "$BIN_DIR/cc-musl"
    printf '#!/bin/sh\nexec "%s/zig" c++ -target x86_64-linux-musl "$@"\n' "$ZIG_DIR" > "$BIN_DIR/cxx-musl"
    printf '#!/bin/sh\nexec "%s/zig" ar "$@"\n' "$ZIG_DIR" > "$BIN_DIR/ar-musl"
    chmod +x "$BIN_DIR"/*
    CC_BIN="$BIN_DIR/cc-musl"; CXX_BIN="$BIN_DIR/cxx-musl"; AR_BIN="$BIN_DIR/ar-musl"; LINK_BIN="$(rustc --print sysroot)/lib/rustlib/x86_64-unknown-linux-gnu/bin/rust-lld"
  fi
  export CC_x86_64_unknown_linux_musl="$CC_BIN"
  export CXX_x86_64_unknown_linux_musl="$CXX_BIN"
  export AR_x86_64_unknown_linux_musl="$AR_BIN"
  export CARGO_TARGET_X86_64_UNKNOWN_LINUX_MUSL_LINKER="$LINK_BIN"
  (cd app && cargo build --release --target "$TARGET")
fi

BIN=$(find "$HOME/.cargo/build/laravel-rust" app/target -path "*$TARGET/release/wabotlearning" -type f 2>/dev/null | head -1)
if [ -z "$BIN" ]; then echo "binary tidak ditemukan" >&2; exit 1; fi
file "$BIN" | grep -Eq "statically linked|static-pie linked" || { echo "binary TIDAK statis" >&2; file "$BIN"; exit 1; }

rm -rf dist/stage && mkdir -p dist/stage
cp "$BIN" dist/stage/wabotlearning
cp -r app/public dist/stage/public
cp -r app/resources dist/stage/resources 2>/dev/null || mkdir -p dist/stage/resources
mkdir -p dist/stage/storage/app dist/stage/storage/logs
# Gateway Baileys (source saja, tanpa node_modules — dipasang di target).
mkdir -p dist/stage/gateway
cp gateway/package.json gateway/package-lock.json gateway/server.js dist/stage/gateway/
cp -r gateway/lib dist/stage/gateway/lib
# Skrip pasang: VM MUSE (deploy/muse) + VPS compose (deploy/vps) + Dockerfile.
mkdir -p dist/stage/deploy
cp -r deploy/muse dist/stage/deploy/muse
cp -r deploy/vps dist/stage/deploy/vps
cp deploy/Dockerfile dist/stage/deploy/Dockerfile
tar -czf dist/wabotlearning-linux-x86_64.tar.gz -C dist/stage .
echo "OK: dist/wabotlearning-linux-x86_64.tar.gz"
