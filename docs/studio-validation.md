# PixelRonin Studio 0.2.0 validation

Studio was tested locally on an Apple M4 Pro running macOS 26.6.2 (25G83). The kit targets Apple Silicon starting with M1 and requires macOS 26. The editor, compiler, emulator and manual are bundled in **PixelRonin Studio.app**. [Launch and editing guide](guide/studio.md)

## Unit test coverage

On November 29, 2026 the unit tests covered **9,343 of 10,808 executable product lines (86.45%)**. Replaying the earlier suite on revision `8bd8f5b` measured 2,429 of 10,751 lines (22.59%). Every measured component cleared 80%. The source checkout includes an 80% overall gate and reports uncovered lines for each file. [Coverage by component](validation/unit-coverage.json) · [Run the gate](guide/development.md#measure-unit-test-coverage)

The packaged Chromium and WebKit workflows also passed. They edited code, animation frames, music and sound effects, reopened the saved WDoc, played its cartridge and searched the embedded manual. Native launch and SDK recovery passed. The Mac display was locked during the separate onscreen playback check, and WebKit suspended its animation frames. These runs are independent of the unit-coverage measurement.

## Visual audio workspace

The packaged editor created and duplicated songs, renamed one, changed its tempo, placed a piano-roll note in the second half of a reused eight-measure block and preserved the edit through save and reopen. A two-note MIDI chord was assigned to separate FM voices with a selected preset. The effect editor imported a WAV, changed layer timing, trim, fade and normalization, edited a synth envelope and played the result over the selected song in the running game. Chromium and WebKit ran this workflow offline. The native AppKit window also reopened a migrated song and produced PCM from its cartridge.

A separate cartridge exercised FM1–FM4, SSG1–SSG3, A1–A6 and B1 one by one. PCM recordings from the SDK board and MAME’s AES and MVS machines verified the pitch and stereo placement of each voice. A second cartridge tested effect priorities, simultaneous instances, reserved music channels, group stops, and adjacent song/effect commands from C in the same video frame. Run `python3 scripts/check-composer.py --output .work/audio-check` from the SDK source tree to repeat the recordings. [PCM measurements](validation/ym2610.json)

## Opening the signed app

An earlier build aborted before the first window with the dyld message `missing LC_UUID load command`. Its linker invocation had disabled the executable UUID. The Mac build now retains `LC_UUID`, verifies the arm64 architecture and checks the bundle signature. The launch regression starts the packaged executable in a fresh process through Launch Services. It waits for the process to finish launching and for the selected WDoc to reach the Rust project reader. [Studio measurements](validation/studio.json)

The native window was also exercised through the public CLI, the Mac New and Open file panels, the source editor, the Run menu and Help’s manual search. Searching for `music_enabled` opened the matching line of the score example. Searching for `pr_background_scroll_x` in the released window highlighted the parallax example in the graphics guide. The CLI returned the same passage at line 63.

The CLI launch was repeated after copying the app by itself into a temporary Applications folder and renaming it. The bundled CLI opened that copy, and the selected WDoc appeared in its recent projects.

## Edit, save, reopen and play

| User action | Verification |
| --- | --- |
| Edit code | Changed the hero’s starting position in `src/main.c`, compiled it and read the new position from the running 68000 program. A deliberately invalid line produced a clickable compiler diagnostic. Correcting it recovered the previously successful cartridge from the build cache. |
| Edit sprites | Created a 96 × 48 sprite and a 320 × 224 background. Painted the third animation frame, checked undo and redo, saved the WDoc and compared the reopened pixels. The secondary atlas editor also passed its sprite, FIX and PNG recovery checks. |
| Edit music | Changed notes on both voices, tempo and an effect duration. The music and effect auditions each produced audio. After reopening, the saved pattern produced a different Z80 M1 chip while the program and graphics chip hashes matched the preceding build. |
| Protect work | Typed while a completed save was awaiting its reply, then saved the newer text. A competing on-disk edit triggered a conflict. Save a Copy preserved both writers’ sources. Separate tests interrupted the SDK process twice and verified reconnection, saving and conflict recovery. |
| Play in Studio | Built the reopened WDoc, moved the character with keyboard input, tested a virtual standard controller, paused and reset. The on-screen game advanced real emulator frames and submitted nonzero audio samples. An independent CLI checkout produced the same cartridge bytes. |
| Search documentation | Searched titles, prose and code in the 15-page Markdown manual. A search result opened its passage. The extracted CLI exported the same guide files byte for byte. |

The native workflow uses the production AppKit window, WKWebView and Rust SDK. The Chromium and WebKit automation substitutes the file chooser and message transport with test selections and a pipe to that same SDK. The full editing workflow passed in a 1,250 × 800 Chromium viewport and a 780 × 532 WebKit viewport representing a compact Mac window. The compiler, PNGs, score, cartridge, game input, framebuffer and audio are exercised in each workflow. [Native Studio workspace](validation/studio-workspace.png)

In a separate Mac walkthrough, the hero’s starting X changed from 144 to 156, the lead began on F4 at 141 BPM and the Start effect used a 235 ms decay. Canceling Close preserved the edits. Choosing Save in the Quit dialog wrote them to the WDoc. Studio then reopened it from Recent Projects and played it.

That walkthrough had also flipped tile 280 in one of the hero’s two poses. The flip caused the alternating split hat in the reported screenshots. We restored the 116 changed pixels in each of the two affected test WDocs and retained their code and audio edits. The current editing test draws on the gold seal, an independent sprite. A regression compares 16 consecutive title frames and 16 gameplay frames with the original gold-pixel mask. Both sequences have one hat and two scarf poses. Running the comparison against the broken cartridge detects two hats and 62 differing gold pixels. [Animation captured from the repaired cartridge](validation/ronin-hat.gif)

The native window test also minimized and restored Studio during playback. It checked that both the emulated frame counter and the submitted audio buffers advanced after restoration.

Keyboard tests saved tempo and effect values while the cursor was still in the number field. The Mac window showed its unsaved indicator as soon as a value changed and cleared it when the original value was typed back. Clicking a tracker step after changing volume selected the intended step on the first click. Typing a new pattern length preserved the existing notes until the edit was committed.

## Named sprites and backgrounds

In Chromium and WebKit, New created the three-frame **Warm up** clip and Add Animation created a four-frame **Tread roll** clip at 12 FPS. We painted frame 3 near the lower-right corner of the full 96 × 48 canvas. Scrubbing to frame 1 showed its original blank pixels. One-shot playback reached frame 4 and stopped. Reopening the WDoc restored both clips, the painting, the rate and the loop setting. Build & Play from a focused drawing canvas preserved the frame contents. Both engines rejected the reserved sprite name `BG`. [Sprite workspace](validation/sprite-workspace.png)

The CLI read the Studio project, exported the edited frame and wrote its animated preview. It then wrote RGBA (211, 124, 72, 255) to pixel (95, 47) of frame 3. After reloading the WDoc, both engines read that exact value from Studio’s drawing canvas. The same position in frame 2 remained transparent.

On the Mac, File → New Project offered both starters. We selected **Caravan Pass** and created a separate WDoc. Its resource list showed two 320 × 224 backgrounds and the 128 × 64 lantern crawler. During playback, the native window’s frame slider moved through 1, 2, 3, 4 and back to 1. Build & Play ran the cartridge in the same window. The example uses eight sprite columns for the vehicle and up to 21 for each scrolling background. The hardware check measured a maximum of 50 active columns on one line over 430 frames. [Caravan Pass cartridge recording](validation/caravan-pass.gif)

The CLI regression writes directly to a WDoc, imports two whole-frame PNGs, samples a painted pixel, plays the frame list in JSON and checks the exported animated PNG frame by frame. It reopens the document and builds a separate test cartridge through the C API. The framebuffer shows the vehicle at 128 × 64 and 64 × 32. An asymmetric background pattern lets the test compare all 320 pixels of one scanline at scroll offsets 0, −7, 16 and 331. This covers the wrap seam and movement in both directions. [Graphics, CLI and C guide](guide/graphics.md)

The terminal player rendered two cycles of Caravan Pass’s four frames at 10 FPS using true-color foreground and background cells. A separate project compiled an eight-frame 512 × 512 sprite and a 128-frame 16 × 16 sprite. The last pixel of the last frame survived editing in both. Out-of-range sizes, frame counts and rates left the WDoc revision intact.

```sh
.tools/art-venv/bin/python scripts/check-sprites.py --output .work/graphics
.tools/art-venv/bin/python scripts/check-ronin-animation.py --project .work/demo --output .work/hat.json
```

## Sustained editor playback

The following sessions overlapped on the same Mac. Each opened a fresh WDoc, saved and reopened code, graphics and music, searched the manual, and ran the cartridge in Studio. The test sampled emulated frames, submitted audio buffers and WASM memory every 30 seconds. At 15-minute intervals it rechecked and saved editor content. Every second check also reopened and rebuilt the project when at least 15 seconds remained.

| Studio build and engine | Playback minutes | Emulated frames | Saved editor checks | Player sessions |
| --- | ---: | ---: | ---: | ---: |
| Loader repair · Chromium | 90 | 319,603 | 5 | 3 |
| Loader repair · WebKit | 105 | 372,809 | 6 | 4 |
| Revised playback observer · WebKit | 87 | 308,909 | 5 | 3 |
| Character regression · WebKit | 65 | 230,795 | 4 | 3 |
| Character regression · Chromium | 60 | 213,184 | 3 | 2 |
| Whole-frame sprite editor · WebKit | 47 | 166,932 | 3 | 2 |
| Caravan Pass starter · WebKit | 32 | 113,762 | 2 | 2 |
| Final sprite editor · Chromium | 30 | 106,688 | 1 | 1 |

Each run recorded nonzero PCM output and a constant emulator memory size. The native Mac check separately minimized, hid and restored its own window, requiring playback and audio to resume. An earlier native test was stopped after its 150-second observation to repair the altered character pose. The measurements also retain two earlier playback-observer failures and the hidden-window pause that prompted the revised checks. [Endurance measurements](validation/studio-endurance.json)

To repeat a 30-minute run from the SDK source tree, give it a fresh output directory.

```sh
node tests/browser/studio-endurance.mjs "target/studio/PixelRonin Studio.app" .work/graphics-endurance 30 chromium
```

## Independent checks

MAME 0.289 loaded the Studio-edited Ronin cartridge in both AES and MVS modes. Six game variables matched at seven replay frames. After aligning each emulator’s video callback and mapping its palette, all 320 × 224 pixels matched at those samples. The ngdevkit writer produced the same NeoSD export.

The large-sprite test starts its animation clock on the replay’s first button press. An earlier version started at boot, exposing a one-tick difference between the systems’ first game loops. The explicit start gives the independent emulators the same input and animation phase. Both MAME modes then matched all seven framebuffer captures and six game variables, including during hardware shrinking and wrapped background scrolling.

A second cartridge played a programmed 120 BPM pattern with A4, A5, rests and A3. The portable kernel measured 120.001 BPM. MAME measured 120.000 BPM on both machines. Pitch, silence, note lengths, explicit music start and stop, and the three sound-effect decays were measured from the audio output. [Measurements and cartridge fingerprints](validation/studio.json)

The upstream WDoc validator at revision `ece3013` accepted the bundled starter, files saved through Studio and a conflict-recovery copy. A clean offline source rebuild reproduced the WASM kernel, CLI and signed app. The nine cross-tools were also rebuilt from the supplied source companion and produced the same starter and score-enabled cartridges.

The extracted-kit test denied network connections and restricted `PATH` to `/usr/bin:/bin`. It verified 17 arm64 Mach-O signatures and relocated the app away from the surrounding kit. The compiler inside that copy built the expected cartridge and its private SDK served the manual. A separate archive receipt and `SHA256SUMS` accompany the local kit in `dist/`.

Physical M1 hardware, physical AES/MVS consoles, flashcarts and hosted CI are **NOT TESTED** in this validation. Browser controller input used a virtual standard gamepad. [Development and test commands](guide/development.md)
