#!/bin/sh
set -e
root=$(cd "$(dirname "$0")/../../.." && pwd)
cargo build -q --release -p functor-core-edit-wasm --target wasm32-unknown-unknown --manifest-path "$root/Cargo.toml"
out=${1:-"$root/target/core-edit-page"}
mkdir -p "$out"
python3 - "$root/core/edit/page/index.html" "$out/index.html" "$root/target/wasm32-unknown-unknown/release/functor_core_edit_wasm.wasm" "$root/core/std/math.fn" <<'PY'
import sys, base64, html
t = open(sys.argv[1]).read()
w = base64.b64encode(open(sys.argv[3], 'rb').read()).decode()
std = html.escape(open(sys.argv[4]).read())
open(sys.argv[2], 'w').write(t.replace('__WASM__', w).replace('__STD__', std))
PY
echo "$out/index.html"
