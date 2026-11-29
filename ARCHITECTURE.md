# PixelRonin architecture

## Repository layout

```text
crates/core             bounded archive reader, ROM format and machine constants
crates/kit              WDoc storage, compiler, PNG conversion, exports and manual
crates/wasm             portable cartridge core and memory interface
crates/cli              command line, native player and standalone HTML generator
sdk/{include,src,audio} C game API, runtime and Z80 audio driver
studio/                 offline cartridge player HTML, CSS and JavaScript
studio/editor/          embedded code, sprite, score and Markdown interfaces
studio/macos/           native Mac app, file panels and private SDK bridge
examples/ronin-dodge/   original cartridge sources and graphics
examples/Caravan-Pass.wdoc  editable parallax and large-sprite example
tests/                  host, ROM, browser and golden-frame fixtures
docs/                   user manual, architecture decisions and measured results
branding/               project artwork and brand brief
```

The core exposes deterministic operations with explicit inputs and outputs. Players handle wall time, input devices, display and audio. The kit handles building and persistence. WDoc is the authoritative project archive. The local directory exposes its editable files to external tools. An external archive change and divergent working edits produce an explicit conflict.

## Neo Geo constraints

The 68000 runs at 12 MHz with 64 KiB of main RAM. The machine has 68 KiB of VRAM, a typical visible area of 320 × 224 and a refresh rate near 59.2 Hz. It supports up to 381 sprite columns globally and 96 per scanline. Sprite tiles measure 16 × 16 pixels and share 15 visible colors per palette. FIX is a separate foreground layer. Hardware supports shrinking sprites. Arbitrary enlargement, rotation and Mode 7 are outside its feature set. The Z80 and YM2610 handle audio.

Verify counting rules, timing and ROM profiles against documentation and an independent oracle. Palette storage capacity and simultaneously visible colors are separate quantities. References include the [Neo Geo Development Wiki](https://wiki.neogeodev.org/), [ngdevkit](https://github.com/dciabrin/ngdevkit) and [MAME](https://github.com/mamedev/mame). [ppu.toys](https://github.com/LioraLabs/ppu.toys) informed the CLI and offline manual.

## Portability and trust boundaries

Ship the open-source replacement BIOS. Bound ZIP imports and reject path traversal. Isolate any future remote build service with CPU, memory and time limits and keep credentials outside user builds. Keep native dependencies outside the portable core. Test WASM in a browser and verify macOS packaging. Linux and Windows remain future targets.

## Studio project sessions

Each AppKit window owns one local SDK process. The trusted editor communicates with it through a private pipe. Compilation and document I/O run off the UI thread. The window opens a WDoc directly or edits a CLI working directory, verifies the revision before saving, and stages file updates under the CLI project lock. CodeMirror edits C and headers. The sprite editor and CLI share a Rust graphics model. Each named animation frame is a complete PNG in WDoc. The compiler packs the pixels into Neo Geo tiles, assigns palettes and generates the C descriptors in `pr_sprites.h`. The legacy atlas and its mapped named frames synchronize in either direction, with conflicts reported before saving. The audio workspace and CLI share a WDoc library of songs, reusable patterns, instruments, original WAVs and layered effects. The compiler emits sequencer data and a fourteen-voice Z80 driver into M1, encodes both Yamaha ADPCM formats into V1 and generates stable command constants in `pr_audio.h`. The editor transport runs a separate audition cartridge on the same WASM board. In-game audition reaches the playing game through the 68000 sound latch. A sandboxed WebKit frame runs the resulting cartridge with the same WASM kernel used by the standalone player. The editor and CLI share the Markdown pages and search implementation.

## Shipped implementation

The native player uses Wasmtime and SDL. The browser player uses plain JavaScript and runs the same WASM. The HTML generator embeds the module, cartridge ZIP, styles, script and notices. The C SDK, development BIOS and cross-toolchain run locally. See the [architecture decision](docs/adr/0001-sdk-design.md) and the [machine contract](docs/guide/machine.md).
