# PixelRonin 0.1.0 validation report

The English kit was tested on November 29, 2026 on an Apple M4 Pro running macOS 26.6.2. The native compiler target is Apple M1. A separate physical M1 Mac is **NOT TESTED**. The reference cartridge is `demo`, titled **Ronin Dodge**, produced by `pixelronin new demo --template ronin-dodge`.

## Results

| Target or check | Result | Observation |
|---|---|---|
| 68000/Z80 build | PASS | GCC 15.3.0, GNU binutils 2.44 and SDAS/SDLD 4.4.0 produced the six chips. Two WDoc checkouts with different paths produced eight identical artifacts, including ELF, map and relink objects. |
| Standalone test ROM in MAME AES | PASS | The counter reached 119 VBlanks after 120 frames. Holding Right for 15 frames moved the sprite from x = 120 to x = 135. Both emulators found the same 192 occupied pixels in the rectangle (135, 90)–(150, 105). |
| Ronin Dodge in MAME 0.289, AES and MVS | PASS | Six RAM variables matched at seven checkpoints, including the score of 50 at collision and the restart at frame 401. MAME's independent WAV capture contained nonzero samples. |
| 68000 bus and palette banks | PASS | All 15 probe values matched, covering byte order, mirrors, the P1 header and palette bank switching. Writing byte 0xAB produced 0xABAB. Writing 0xCD produced 0xCDCD. |
| NeoSD export | PASS | All 2,887,680 bytes matched output from the pinned ngdevkit `romtool.py`. |
| WASM kernel and native host | PASS | Zero host imports. Six reference RGBA frames matched, with stereo PCM output and watchdog monitoring. |
| Native window and sound | PASS | The Mac's SDL window ran 150 frames with native audio active. It produced 140,800 stereo pairs, peaking at 10,921 on the i16 scale. |
| Controller | PASS with virtual SDL controller | The SDL controller API exercised digital buttons, diagonal input, analog axes and the dead zone. A plugged-in physical controller is **NOT TESTED**. |
| Chrome 158.0.8127.38 and Playwright WebKit 26.4 | PASS | With a French browser locale, the local HTML opened from disk, declared English, displayed the English controls, matched six Mac frames, rejected an invalid cartridge and a mismatched replay, exported the exact ZIP and supported play, pause and reset. Both engines recorded zero HTTP(S) requests. |
| Installed Safari 26.6.2 | PASS | A loopback harness served the shipped HTML bytes. Safari checked the English ready state, its first Canvas frame, six framebuffer hashes, PCM and play/pause. Safari WebDriver was disabled. Physical speaker output in Safari is **NOT TESTED**. |
| WDoc | PASS | The official validator at `ece3013` accepted a new English project, a revision, a restored revision and a migration from an archive without a manifest. Rust tests cover corruption, write conflicts, custom covers and binary assets. |
| C SDK and PNG import | PASS | Host tests exercised overlap, score, scenes, animation, input, RNG, allocation and counter wraparound. Regenerated atlases matched the original PNG bytes. Packing tests decoded C and FIX pixels and exercised transparency, flips and quantization. |
| Budget reporting | PASS | A 99-column fixture exceeded the 96-column limit on line 80 at frame 2. A second fixture triggered six watchdog resets in 50 frames, starting at frame 8. An out-of-profile P-bank selection reported frame 1, address 0x2FFFF0 and PC 0x1810. Both error cases returned exit code 3. |
| English CLI replay | PASS | The hardware diagnostic ran 12,000 frames with 300 input changes and zero watchdog resets or out-of-profile bank selections. The native evidence records the exact CLI, kernel, replay and cartridge hashes. |
| Offline kit and standalone manual | PASS | On extraction outside the repository with networking denied by macOS and `PATH=/usr/bin:/bin`, all 16 Mach-O binaries were single-slice arm64 with valid signatures. The kit rebuilt the bundled WDoc, the starter and the C example copied from the manual. The relink objects reproduced P1. The isolated CLI exported all 13 English pages byte for byte, found the graphics guide and reproduced the reference frame. |
| SDK source rebuild | PASS | Rebuilding from a different path containing spaces and Unicode, with Cargo offline, produced the same CLI and WASM bytes. The complete release archive has a separate clean-clone verification record alongside the download. |
| Cross-toolchain source | PASS | Inside a network-denied macOS process, Apple Command Line Tools rebuilt the nine host-side 68000 and Z80 executables from the source companion. They reproduced the reference cartridge using the kit's target libraries. The binutils-only build independently reproduced it. |
| Hosted GitHub CI | NOT TESTED | The arm64 macOS workflow is included. Its commands were exercised locally. |
| Physical AES/MVS, NeoSD flashcart, Linux and Windows | NOT TESTED | A console and flashcart were unavailable. The physical procedure is in the [MAME guide](guide/mame.md). |

## Cartridge measurements

The 430-frame replay starts a round, moves the character, ends the round at a score of 50 and restarts with the best score retained. At frame 90 the position is (42, 170) and the score is 5. At frame 430 the new round is on tick 29 with a score of 2 and a best of 50.

| Resource | Measurement |
|---|---:|
| Program before P1 padding | 7,860 bytes |
| Statically linked program RAM | 120 bytes |
| Z80 driver before padding | 401 bytes |
| Sprite atlas | 320 logical tiles, 250 physical tiles, 15 visible colors |
| FIX atlas | 1,280 logical tiles, 183 physical tiles, 6 visible colors |
| Peak enabled columns | 27 at frame 138 |
| Peak columns on one scanline | 23 on line 170 at frame 107 |
| Palettes with a nonzero word | 2 in the selected bank |
| Peak 68000 cycles outside STOP | 202,756 at startup frame 3 |
| PixelRonin PCM peak | 10,921 on the i16 scale |
| MAME MVS WAV peak | 9,676 on the i16 scale at 48 kHz |

A frame nominally contains 202,752 68000 cycles. The core finishes an instruction already in progress at the slice boundary. During startup that produced a measured four-cycle overrun. Peak stack usage has not been instrumented. [CLI measurements](validation/cli.json)

## Images and independent comparison

Each reference hash covers 320 × 224 × 4 RGBA bytes in row order. [Golden hashes](../tests/golden/frames.json)

| Title at frame 120 | Gameplay at frame 90 | Game over at frame 400 |
|---|---|---|
| ![Ronin Dodge title screen](../tests/golden/title-120.png) | ![Ronin dodging a shuriken](../tests/golden/gameplay-90.png) | ![Game over at 50 points](../tests/golden/game-over-400.png) |

MAME and Geolith convert palette entries to RGB differently. Across seven captures, the 15 visible colors mapped one to one with a maximum difference of 9 on any RGB channel. The oracle records pixel differences at the same frame and one frame later. The title geometry matched at frame 16. During gameplay MAME's capture callback sees the raster PixelRonin publishes on its next frame. At frame 90, 315 pixels differed before alignment. After frame alignment and palette conversion, all pixels matched. RAM comparisons use the same frame number in each emulator. [MAME results](validation/mame.json), [bus probe](validation/bus.json) and [VBlank test ROM](validation/spike.json)

The browser records include all six hashes for each engine and the SHA-256 of the HTML under test. The screenshots show the shipped English player at desktop width and in a 375-pixel viewport. [Browser measurements](validation/browsers.json), [desktop screenshot](validation/player-desktop.png) and [mobile screenshot](validation/player-mobile.png)

The extracted-kit record lists each executable's architecture and minimum OS, plus hashes for the cartridge, standalone player, NeoSD file and relinked P1. Alongside the SDK archive, `distribution-verification.json` records the archive checksum and verified documentation links. `rebuild-verification.json` compares the whole archive from a fresh Git clone using the same WDoc and validation inputs. [Offline kit](validation/offline-kit.json), [host tests](validation/host.json), [WDoc validator](validation/wdoc.json), [relocated source rebuild](validation/source-rebuild.json), [cross-tools](validation/cross-tools.json) and [binutils](validation/binutils.json)

## Endurance history

The original development runs below predate the English interface. The measurements identify their historical CLI or HTML by hash. The English build uses the same reference ROM and WASM kernel as the preceding release. Its 12,000-frame diagnostic is recorded separately in `english_cli_diagnostic`. On the English HTML, Chrome ran 3,601 frames and WebKit ran 3,606. Both matched native framebuffer hashes and program counters, with zero remote requests and zero watchdog resets.

| Earlier run | Observed result |
|---|---|
| Arm64 CLI diagnostic, 552,000 frames | 29 min 44 s with 13,800 input changes, zero watchdog resets and zero unsupported bank writes. Final RGBA SHA-256 was `4689a20c73e9125f188f8fac2844f7af9d58f687b7c57d5f6300bcb5746f7bdd`. |
| Chrome, real time | 180,004 frames in 50 min 41 s. Canvas pixels and 68000 PC matched native output. Zero remote requests and resets. WASM memory stayed at 8,126,464 bytes. Web Audio started 180,010 buffers with at most eight pending. [Chrome record](validation/endurance-chrome.json) |
| WebKit 26.4, real time | 120,000 frames in 33 min 48 s. Canvas pixels and PC matched native output, with zero remote requests and stable 8,126,464-byte WASM memory. Web Audio started 120,001 buffers with at most seven pending. [WebKit record](validation/endurance-webkit.json) |
| Apple M1-targeted native release with virtual SDL devices | 216,000 frames in 1 h 00 min 50 s, 202,752,000 stereo pairs, a peak of 10,921 and zero resets. All 13 final-frame diagnostics matched `render` on the same inputs. |
| Earlier arm64 development build with virtual SDL devices | 552,000 frames in 2 h 35 min 29 s, 518,144,000 stereo pairs and zero resets. Its eight final-frame counters, including PC and cycles outside STOP, matched the release diagnostic on the same 13,800 input changes. [Native endurance records](validation/endurance.json) |

An earlier clean clone of `01a3879` reproduced its CLI, kernel and cartridge. The release-specific clean-clone record is distributed beside the English SDK archive. [Earlier clone record](validation/clone.json)

## Release hashes

| File | SHA-256 |
|---|---|
| Cartridge ZIP | `f334a97e53c8aa72ca66733d1aa2985bde06046469e5eb29bfcf729d6e246df3` |
| NeoSD export | `de083991dbb10764568e722ac8739c0bd62fd44c7915bc7758bdc4b44e4f3c59` |
| Title pixels at frame 120 | `0fbc12eea9ab6320a78f86058dbbb33d57febb23b984922e015c5e96c5ba6fbe` |
| WASM kernel | `768f878ab60e68dbe5fa26294941e7026d6a64cbf62cc18565edc3bd6726da98` |
| English macOS arm64 CLI | `0c3b11c05285eb7492547c416ddaa63b1c81cdb742b0b250a66dba6e7635757e` |
| English standalone player with Ronin Dodge | `b279756fa4ffb8c792ccf8f1848ffcc5b3d91fd81c902f8faf38fd8c34844ea3` |
| Toolchain source companion | `2fbb0b96c59ec3c1af336f786b2567d112fb6e166bffe2ced3e3becb7d2c658d` |

## Reproduce the checks

Set up the pinned toolchain using the [development guide](guide/development.md). The image tests require Pillow 11.3.0 and browser tests use Playwright Core 1.59.1 with locally installed browser engines. Run the project creation and export commands in fresh directories.

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
mkdir -p .work
cc -std=c11 -Wall -Wextra -Werror -pedantic -Isdk/include tests/host/sdk.c sdk/src/logic.c -o .work/sdk-test
.work/sdk-test
python3 scripts/draw-demo.py --out .work/art
cmp examples/ronin-dodge/assets/sprites.png .work/art/sprites.png
cmp examples/ronin-dodge/assets/fix.png .work/art/fix.png
target/release/pixelronin new .work/demo
target/release/pixelronin --project .work/demo build
target/release/pixelronin --project .work/demo web --out .work/player.html
python3 scripts/check-cli.py --output .work/cli
python3 scripts/spike.py --output .work/spike
python3 scripts/bus-oracle.py --output .work/bus
mkdir -p .work/ngdevkit
tar xzf third_party/ngdevkit/ngdevkit-source.tar.gz -C .work/ngdevkit
python3 scripts/oracle.py --project .work/demo --output .work/oracle --romtool .work/ngdevkit/tools/romtool.py
npm ci --prefix tests/browser
tests/browser/node_modules/.bin/playwright-core install chromium webkit
node tests/browser/runner.mjs .work/player.html .work/browser chromium webkit
python3 scripts/safari-selftest.py .work/player.html --output .work/browser/safari.json
bun scripts/check-wdoc.mjs /path/to/wdoc/monorepo .work/demo/game.wdoc .work/cli/*.wdoc
python3 scripts/check-source-build.py --output .work/source-rebuild.json
python3 scripts/package.py --project .work/demo
/usr/bin/sandbox-exec -p '(version 1) (allow default) (deny network*)' "$(command -v python3)" scripts/check-distribution.py dist/PixelRonin-macOS-arm64.tar.gz --check-network-denied --output .work/distribution.json
python3 scripts/toolchain-sources.py --out dist/PixelRonin-toolchain-sources.tar
python3 scripts/check-toolchain-sources.py --kit dist/PixelRonin-macOS-arm64 --sources dist/PixelRonin-toolchain-sources.tar --output .work/binutils.json
```

Dependency installation is for rebuilding and validating the SDK. The extracted kit builds games, plays cartridges and searches the manual offline. The macOS binaries carry ad hoc signatures and are unnotarized.

To rebuild all nine cross-tools, add `--full` to the last command. It uses GMP, MPFR, MPC and isl development libraries plus Boost headers to configure SDCC. The local run used Boost 1.87.0. For path options, see `source/third_party/toolchain/README.md` in the kit. [Boost archive checksum](https://archives.boost.io/release/1.87.0/source/boost_1_87_0.tar.bz2.json)

## Reproduce the endurance runs

The long replay applies 13,800 input changes over 552,000 frames. `play` runs at console wall-clock speed using SDL's virtual video and audio drivers. `check` runs the same timeline at host processing speed. Both write timing, hashes and results to their output directory.

```sh
cart="$(target/release/pixelronin --json --project .work/demo build | python3 -c 'import json,sys; print(json.load(sys.stdin)["data"]["package"])')"
python3 scripts/endurance.py --cli target/release/pixelronin --cart "$cart" --mode play --output .work/endurance
python3 scripts/endurance.py --cli target/release/pixelronin --cart "$cart" --mode play --frames 216000 --output .work/endurance-kit
python3 scripts/endurance.py --cli target/release/pixelronin --cart "$cart" --project .work/demo --mode check --output .work/endurance-diagnostic
node tests/browser/endurance.mjs .work/player.html .work/endurance/inputs.json target/release/pixelronin "$cart" 180000 .work/endurance-chrome
node tests/browser/endurance.mjs .work/player.html .work/endurance/inputs.json target/release/pixelronin "$cart" 120000 .work/endurance-webkit webkit
```

For the English release's shorter diagnostic use `--mode check --frames 12000`. For its real-time browser comparisons use a frame target of `3600`. The browser harness loads the replay, lets Canvas and Web Audio run at real-time speed and asks the native CLI to render the frame actually observed. It compares both the framebuffer hash and 68000 program counter. WebKit loads local files with HTTP(S) requests blocked and then enters offline mode. Set `PIXELRONIN_CHROME` to use an existing Chrome executable.
