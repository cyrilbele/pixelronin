#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
: "${WASI_SDK_PATH:?Set WASI_SDK_PATH to the directory containing WASI SDK 25}"
python3 scripts/cargo-build.py kernel
kernel="${CARGO_TARGET_DIR:-target}/wasm32-unknown-unknown/wasm/pixelronin_wasm.wasm"
node --input-type=module - "$kernel" <<'JS'
import fs from 'node:fs';
const module = await WebAssembly.compile(fs.readFileSync(process.argv[2]));
const imports = WebAssembly.Module.imports(module);
if (imports.length) throw Error(`Unexpected host imports: ${JSON.stringify(imports)}`);
const instance = await WebAssembly.instantiate(module, {});
if (instance.exports.pr_abi() !== 1) throw Error('Incompatible PixelRonin kernel ABI');
JS
cp "$kernel" runtime/pixelronin.wasm
