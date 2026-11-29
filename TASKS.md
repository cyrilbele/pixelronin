# SDK backlog

The integrated editor is the P0 milestone. Its tasks take precedence over P1 and P2. [Studio acceptance results](docs/studio-validation.md) and [first SDK validation](docs/validation-report.md) record the tested workflows.

## P0 — PixelRonin Studio

- [x] S01. Launch a self-contained Apple Silicon Mac editor from Finder or the CLI. Create and reopen WDoc projects, save edits and detect conflicting changes.
- [x] S02. Edit the project's C sources and headers with syntax highlighting, file navigation, undo, search and compiler feedback.
- [x] S03. Edit the actual sprite and FIX atlases. Select a tile, draw or erase pixels, use the project palette, undo edits and save valid PNGs into WDoc.
- [x] S04. Compose, audition and edit music and sound effects. Store the score in the project and compile the audible result into the native Neo Geo cartridge.
- [x] S05. Build and play the edited cartridge inside Studio with input, sound, pause and restart. Preserve edits and the last playable build after a compiler error.
- [x] S06. Browse and search the full embedded Markdown manual inside Studio, with results leading to the matching passage.
- [x] S07. Package the offline app, document the launch and editing workflow, and verify code, pixel and music edits through save, reopen, build and in-editor play.
- [x] S08. Edit entire named sprites and target-sized backgrounds, with named animations, a scrubber and playback in Studio.
- [x] S09. Store whole frames in WDoc, give the CLI the same graphics operations, and open existing atlas projects.
- [x] S10. Compile named resources for the Neo Geo C SDK, document large sprites and background effects, and verify the edited frames in the ROM.
- [x] S11. Arrange multiple songs with reusable blocks, a piano roll, a drum grid and explicit MIDI voice mapping.
- [x] S12. Edit WAVs and layered effects, reserve YM2610 voices, and audition music and effects inside the game.
- [x] S13. Compile FM, SSG, ADPCM-A and ADPCM-B for cartridges, verify WDoc and CLI round trips, and ship the native Mac editor.

## P0 — foundations and native cartridge

- [x] 01. Inventory WDoc, licenses, m68k/Z80 toolchains and candidate emulators. Record choices and compatibility.
- [x] 02. Set up the Cargo workspace, rustfmt, Clippy, macOS arm64 CI, WASM builds, native tests and headless browser tests. Pin versions and dependencies. Workflow checks passed locally. Hosted CI is **NOT TESTED**.
- [x] 03. Create an original bootable ROM exercising VBlank, input, sprites and a native loop. Check it in an independent emulator and define cartridge mapping, sizes, banks, interleaving, padding and headers.
- [x] 04. Define the portable machine and player contract, deterministic clock, framebuffer, input, sound and diagnostics. Isolate OS access.
- [x] 05. Integrate a licensed emulator core and validate the CPU, interrupts, memory, video, controllers, BIOS and audio required by the demo.
- [x] 06. Provide a C SDK for initialization, VBlank, input, sprites, palettes, FIX, animation, AABB collisions, RNG, score and scenes. Bound allocations and document the API.
- [x] 07. Convert PNGs into 16 × 16 sprite tiles and FIX tiles. Handle transparency, 15-color quantization, palettes, compatible flips and deduplication, C/S packing and manifests. Locate source errors.
- [x] 08. Build reproducible C and audio ROMs. Include linking, symbols, maps, P/C/S/M/V packaging, hashes and size reports. Cache by content and report failures.
- [x] 09. Implement WDoc creation, opening, saving, revisions and binary assets. Verify round trips, migration and conflicts against the actual format.
- [x] 10. Supply CLI commands for new, build, play, render, inspect, check, export and docs, with versioned JSON, exit codes, safe paths and noninteractive operation.
- [x] 11. Ship the macOS windowed player with crisp pixels, keyboard/controller support, pause, reset, audio and cartridge loading.
- [x] 12. Ship the WASM player with Canvas, input, gesture-activated Web Audio, pause, reset, cartridge import and ZIP export. Exercise Safari and Chromium and their audio and storage restrictions.
- [x] 13. Deliver Ronin Dodge with a title screen, movement, hazards, collisions, scoring, game over, restart, original sprites and sound. Both players use the same sources and ROM.
- [x] 14. Report RAM, ROM size, palettes, global and per-scanline sprite columns, and measurable CPU/VBlank timing. Identify warnings, errors, frame numbers and coordinates.
- [x] 15. Validate replays, golden frames, endurance and NeoSD export. Compare independently in MAME AES and MVS. Physical AES/MVS consoles and flashcarts are **NOT TESTED**.
- [x] 16. Deliver the Apple Silicon kit, WASM player, editable starters, 15 embedded Markdown guides, notices and toolchain sources. Document offline extraction, source rebuilding, limits and the physical test procedure.

## P1 — development workflow

- [ ] Local Rust Connect with watch mode, WDoc sync, authentication, conflict handling and offline operation. Control access to the local server.
- [ ] Reload assets in the emulator. Rebuild code and restore a logical checkpoint when compatible.
- [ ] Version save states by ROM hash. Add scene launch and extend replay support.
- [ ] Support Tiled JSON/TMX layers, objects, collisions and streaming through sprite columns within scanline limits.
- [ ] Evaluate importing Furnace songs and instruments into the visual audio library.
- [ ] Add platform, run-and-gun, shooter, top-down, fighting and super-scaler templates within Neo Geo graphics limits.
- [ ] Extend Studio’s recent projects with a revision browser and cartridge previews.

## P2 — expansion

- [ ] Add Linux and Windows CI, packaging, path handling, controllers and audio.
- [ ] Support publication and forks with explicit visibility, licensing, moderation and isolated builds for untrusted code.
- [ ] Automate deployment to supported flashcarts. Investigate a Wi-Fi cartridge separately.
- [ ] Add advanced profiling, hitbox and animation editors, palette optimization and an experimental native Rust SDK.

## Minimum test matrix

| Area | Required coverage |
|---|---|
| Assets | Transparency, palette limits, packing, round trip, invalid input, deduplication |
| C SDK | Collision, input, animation, allocation, score and scene transitions on the host and in ROM |
| Emulation | Reset, endianness, interrupts, memory, rendering, timing, input and audio with original fixtures |
| ROM | Sizes, mapping, headers, hashes, interleaving, reproducible export and rejection of unknown profiles |
| WDoc | Round trip, binary assets, revisions, conflicts, corruption and migration |
| CLI | Errors, JSON, paths, end-to-end build and export |
| WASM | Loading, rendering, input, pause/reset, export, replay and parity with macOS |
| Regression | Golden frames, replay score, independent oracle and endurance |

The release criterion requires passing automated tests on supported targets. Console validation requires a documented test on physical hardware.
