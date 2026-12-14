#!/usr/bin/env bash
set -Eeuo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PROJECT_ROOT="$(cd "$SCRIPT_DIR/.." && pwd)"

cd "$PROJECT_ROOT"
cargo build --release
cd wand && umk build && cd ..
cp -r wand/build/. target/release/
if command -v cc >/dev/null 2>&1; then
    cc -shared -fPIC -O2 -o target/release/libstdbuf.so wand/libstdbuf.c || echo "warning: failed to build libstdbuf.so" >&2
fi
cd target/release
ln -sf ls dir
ln -sf ls vdir
ln -sf touch mk
