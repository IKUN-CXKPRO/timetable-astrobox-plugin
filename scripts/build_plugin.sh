#!/bin/sh
set -eu
ROOT=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
mkdir -p "$ROOT/dist"
cd "$ROOT/plugin"
cargo build --target wasm32-wasip2 --release
cp target/wasm32-wasip2/release/timetable_astrobox_plugin.wasm "$ROOT/dist/"
cp "$ROOT/manifest.json" "$ROOT/dist/manifest.json"
cp "$ROOT/icon.png" "$ROOT/dist/icon.png"
(cd "$ROOT/dist" && rm -f timetable-sync.abp && zip -q -9 timetable-sync.abp manifest.json icon.png timetable_astrobox_plugin.wasm)
echo "wrote $ROOT/dist/timetable-sync.abp"
