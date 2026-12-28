#!/usr/bin/env bash
# Builds the browser version into _site, as GitHub Pages serves it. It needs the
# wasm-bindgen CLI in the version Cargo.lock pins.
set -euo pipefail
cd "$(dirname "$0")/../.."

# What a browser fetches, in bytes. It is squeezed on the way.
limit=5000000

cargo build --locked --profile wasm-release --bin sapien --target wasm32-unknown-unknown
wasm-bindgen --target web --no-typescript --remove-name-section --remove-producers-section \
  --out-dir _site/pkg target/wasm32-unknown-unknown/wasm-release/sapien.wasm
cp -r web/. _site/

game=_site/pkg/sapien_bg.wasm
squeezed=$(gzip -c "$game" | wc -c)
line="The game is $(wc -c <"$game") bytes, and $squeezed squeezed."
echo "$line" | tee -a "${GITHUB_STEP_SUMMARY:-/dev/null}"
if ((squeezed > limit)); then
  echo "::error::$line It may take $limit."
  exit 1
fi
