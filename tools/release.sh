#!/bin/bash
# Build the shipping ROM: dist/nova-stitch.gba
set -e
cd "$(dirname "$0")/.."
tools/build.sh
mkdir -p dist
harness/target/release/agb-gbafix game/target/thumbv4t-none-eabi/release/nova_stitch \
  -o dist/nova-stitch.gba -t "NOVA STITCH" -c "NSTJ" -m "CL" -r 1 -p
ls -la dist/nova-stitch.gba
