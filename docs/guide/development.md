# Build the SDK and toolchain

The macOS distribution contains the runnable kit. The source tree includes the Rust workspace, verified WASM kernel, original C game, cartridge adaptation of Geolith and source for the ngdevkit development BIOS.

To build the CLI from a clone, use Rust 1.90, CMake and the Xcode Command Line Tools. The binary embeds the supplied WASM module. Rebuilding that module also requires WASI SDK 25.

```sh
cargo build --locked --release -p pixelronin
cargo test --locked --workspace
cargo fmt --all --check
cargo clippy --locked --workspace --all-targets -- -D warnings
```

Point `WASI_SDK_PATH` to the directory containing `bin/clang`, `bin/llvm-ar` and `share/wasi-sysroot`. The `scripts/build-kernel.sh` script builds the Rust `wasm32-unknown-unknown` target and checks that the module imports no host functions. Both players execute the same WASM bytes. On Mac, Wasmtime compiles them into native code. In the browser, the WebAssembly engine runs the module.

For m68k compiler changes, use the distribution recipes under `scripts`. Look next to `game.zip` in the directory reported by `build` for `game.elf`, `game.map`, `game.sym`, `symbols.json`, `relink.zip` and `report.json`. The objects in `relink.zip` let you relink against a modified ngdevkit runtime.

## Rebuild the development tools on macOS arm64

The binary kit can compile and play offline. Rebuilding the SDK itself uses Rust 1.90.0 via rustup, Xcode Command Line Tools, CMake, Node and Python 3.11 or later. Bootstrap checks the SHA-256 of the six compiler libraries supplied in the repository.

```sh
python3 scripts/bootstrap-macos.py
export WASI_SDK_PATH="$PWD/.tools/wasi-sdk-25.0-arm64-macos"
export PIXELRONIN_TOOLCHAIN="$PWD/.tools/embedded"
sh scripts/build-kernel.sh
python3 scripts/cargo-build.py cli
```

The release recipe builds the CLI and SDL for `apple-m1` and maps local source and dependency paths to stable paths. With a populated Cargo cache, the following command rebuilds in a different directory offline and compares the CLI and WASM kernel byte for byte.

```sh
python3 scripts/check-source-build.py --output .work/source-rebuild.json
```

## Relink a C game

Extract the build's `relink.zip`, change into that directory and pass the supplied toolchain's absolute path to the script. To link with an altered runtime, replace the CRT objects and library in the toolchain copy's `lib` directory.

```sh
sh relink-game.sh /path/to/PixelRonin-macOS-arm64/toolchain game.elf
```

`game.elf.bin` contains the 68000 bytes in CPU order. The P1 format pads the program to 1 MiB with 0xFF, then swaps every byte pair. Distribution verification compares this result with the demo P1.
