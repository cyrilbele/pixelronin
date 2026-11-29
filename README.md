# PixelRonin SDK

**New games. Legendary hardware.** Write a Neo Geo game in C, compile its six ROM chips and play the same cartridge on your Mac, in a browser or in MAME. The macOS arm64 kit includes the 68000 compiler, Z80 tools, offline player and searchable English manual. A single WDoc file carries the game's sources, assets and revision history.

## Launch PixelRonin Studio

Double-click **PixelRonin Studio.app** in the extracted kit. Choose **New Project…** for a playable starter or **Open Project…** for an existing WDoc or project folder. Edit **Code**, **Sprites** and **Audio**, then press **⌘Return** to save, build and play in the same window. Press **⌘K** to search the embedded manual. [Studio guide](docs/guide/studio.md)

From the kit directory, these commands open Studio or a specific project.

```sh
open "PixelRonin Studio.app"
./bin/pixelronin studio "examples/Ronin-Dodge.wdoc"
```

## Draw animated sprites

Choose **Sprites** to edit a whole character or a 320 × 224 background. Name a sprite and choose its dimensions in multiples of 16. Add named animations, paint each frame, and press **Play** to watch the scrubber. The CLI can list, paint, sample, import, export and play the same frames. [Full-frame graphics and C API](docs/guide/graphics.md)

Open **Caravan Pass** from the New Project dialog to try an original 128 × 64 tracked lantern house, two scrolling backgrounds and hardware shrinking. [Caravan Pass project](examples/Caravan-Pass.wdoc)

## Compose music and sound effects

Open **Audio** for the song library, arrangement, piano roll and drum grid. **Sound effects** opens a layer timeline and a waveform or synth envelope for the selected layer. Import MIDI with explicit chip assignments, trim a WAV, or choose **Test in game** to hear an effect over your song. The CLI edits the same WDoc library and can render the emulated YM2610 to stereo WAV. [Composer guide](docs/guide/music.md)

## Play Ronin Dodge

Open **`examples/Ronin-Dodge.html`** in the extracted kit. Click **Play**, then press **Space** or **Enter** to start a round. Use the arrows to dodge shurikens and collect gold seals. After a collision, press A (Space) to try again. The player works offline. **Export ROM** downloads the exact cartridge ZIP you played.

## Build your first cartridge

Extract `PixelRonin-macOS-arm64.tar.gz` and open a terminal in the extracted directory. The native kit runs on Apple Silicon Macs starting with M1 and requires macOS 26 or later. If you built the SDK from source, look in `dist/` for the archive and the unpacked kit.

```sh
export PATH="$PWD/bin:$PATH"
pixelronin doctor
pixelronin new demo --template ronin-dodge
cd demo
pixelronin build
pixelronin play
```

Edit `src/main.c` or a PNG in `assets/`, then run `pixelronin build` again. The build saves your sources in `game.wdoc`. A compiler error leaves the last successful cartridge available to play.

```sh
pixelronin render --frame 120 --out title.png
pixelronin check --hardware
pixelronin web --out play.html
pixelronin export --target neosd --out demo.neo
pixelronin export --target mame --out verification.zip
```

`check --hardware` measures the emulated machine. Physical AES, MVS and flashcart compatibility is **NOT TESTED**. The release records include Mac, browser and MAME measurements. [Studio validation](docs/studio-validation.md) and [first SDK validation](docs/validation-report.md).

## Read the manual

The CLI embeds the complete Markdown manual. Run these commands offline from any directory.

```sh
pixelronin docs
pixelronin docs search palette transparency
pixelronin docs show graphics
pixelronin docs export my-manual
pixelronin --json docs search replay
```

Browse the same pages through the [manual index](docs/README.md). For saving, restoring revisions and resolving conflicts, see [WDoc projects](docs/guide/wdoc-projects.md). The [cartridge guide](docs/guide/cartridge.md) covers P/C/S/M/V chip layout, padding and NeoSD export.

## Develop the SDK

The native and browser players run the same WASM module. The [development guide](docs/guide/development.md) explains how to rebuild it and assemble the macOS kit. The [machine contract](docs/guide/machine.md) describes the ABI, inputs, audio and clock.

The sources include the [architecture decision](docs/adr/0001-sdk-design.md), [milestones](TASKS.md), [original brief](PROMPT.md) and [third-party notices](THIRD_PARTY_NOTICES.md). The companion archive `PixelRonin-toolchain-sources.tar` contains the compiler and library sources.
