#!/bin/bash
# Build the shipping ROM: dist/leftist-infighting-simulator.gba
set -e
cd "$(dirname "$0")/.."
tools/build.sh
mkdir -p dist
harness/target/release/agb-gbafix game/target/thumbv4t-none-eabi/release/nova_stitch \
  -o dist/leftist-infighting-simulator.gba -t "LEFTIST SIM" -c "LISJ" -m "CL" -r 2 -p
ls -la dist/leftist-infighting-simulator.gba
# keep the GitHub Pages copy in sync
cp dist/leftist-infighting-simulator.gba docs/
