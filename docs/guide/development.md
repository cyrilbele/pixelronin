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

The release recipe builds the CLI and SDL for `apple-m1` and maps local source and dependency paths to stable paths.

## Build the Mac editor

After building the CLI and setting up the local toolchain, run the following commands with Xcode's macOS 26 SDK available.

```sh
python3 scripts/build-studio.py
open "target/studio/PixelRonin Studio.app"
```

The AppKit window loads the bundled editor and starts a private SDK process for the open project. The compiler, local WebKit player and Markdown manual travel inside the app. The checked-in JavaScript library is ready to use offline. To reproduce it after changing editor dependencies, install the pinned npm packages with `npm ci --prefix studio/editor --ignore-scripts` and run `python3 scripts/studio-vendor.py` using Bun 1.3.8.

## Verify Studio

From a Mac desktop session, the following check launches the signed application through Launch Services with a fresh WDoc. It also exercises code, sprite and score edits, reopening, manual search and cartridge playback in the production WebKit window. It writes the edited WDoc, screenshots and measurements into the output directory.

```sh
python3 scripts/check-studio-macos.py --app "target/studio/PixelRonin Studio.app" --output .work/native
```

For keyboard, controller and conflict tests, install the pinned development browsers and run the editor suite. The tests start the real SDK executable shipped in the bundle. They supply the project paths normally chosen in a Mac file dialog.

```sh
npm ci --prefix tests/browser --ignore-scripts
tests/browser/node_modules/.bin/playwright-core install chromium webkit
node tests/browser/studio.mjs "target/studio/PixelRonin Studio.app" .work/studio chromium webkit
```

With a populated Cargo cache, rebuild from a fresh temporary directory and compare the kernel, CLI and every file in the signed app. To check the sound ROM independently, install MAME on the development machine and run the audio measurements.

```sh
python3 scripts/check-source-build.py --output .work/source-rebuild.json
python3 scripts/check-score.py --output .work/score
```

## Relink a C game

Extract the build's `relink.zip`, change into that directory and pass the supplied toolchain's absolute path to the script. To link with an altered runtime, replace the CRT objects and library in the toolchain copy's `lib` directory.

```sh
sh relink-game.sh /path/to/PixelRonin-macOS-arm64/toolchain game.elf
```

`game.elf.bin` contains the 68000 bytes in CPU order. The P1 format pads the program to 1 MiB with 0xFF, then swaps every byte pair. Distribution verification compares this result with the demo P1.
