#!/bin/bash
# Build the release ROM. Usage: tools/build.sh [--features music]
set -e
cd "$(dirname "$0")/../game"
export PATH=$HOME/.cargo/bin:$PATH
export CARGO_TARGET_DIR="$PWD/target"
cargo build --release "$@" 2>&1 | grep -E "^(error|warning: unused)" -A8 || true
test -f target/thumbv4t-none-eabi/release/nova_stitch
