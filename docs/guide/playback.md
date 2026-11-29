# Play, capture frames and record input

`pixelronin play` opens the last successful build in a macOS window at 3× scale. The player uses integer scaling when the window is large enough. Losing focus pauses emulation. P pauses and R resets the cartridge.

```sh
pixelronin play --cart /path/to/game.zip
pixelronin render --frame 120 --out frame.png
pixelronin web --out player.html
```

The HTML contains the WASM module, open-source BIOS and cartridge. Open it directly from disk. **Play** also enables Web Audio. Use the arrows, Space/Z and Enter, touch controls or a browser-compatible controller. **Import ROM** validates and loads a different cartridge. **Export ROM** saves the exact bytes of the active ZIP. Use the Mac CLI to recompile C code.

## Deterministic replay

A version 1 replay is a JSON sequence of input changes applied before their frame. The first frame is 1. Each state holds until the next event. The `buttons` mask combines Up 1, Down 2, Left 4, Right 8, A 16, B 32, C 64, D 128 and Start 256. An optional cartridge SHA-256 binds a recording to one build.

```json
{"schema":1,"events":[{"frame":20,"buttons":16},{"frame":21,"buttons":0},{"frame":40,"buttons":8},{"frame":65,"buttons":0}]}
```

```sh
pixelronin render --frame 120 --replay inputs.json --out gameplay.png
pixelronin check --hardware --frames 600 --replay inputs.json --json
```

The CLI reports the raw RGBA framebuffer hash alongside the PNG path. Compare this hash across players. During the replay, `check` measures 68000 cycles, sprite columns per scanline and watchdog resets.

## Record on the Mac

```sh
pixelronin play --record session.json
pixelronin play --replay session.json
pixelronin render --frame 180 --replay session.json --out frame-180.png
```

Press Escape to finish and save the recording. Resetting during recording starts a new timeline. `--frames N` stops the session after N emulated frames. In the browser, open **Input replay** and load the same JSON. Standard controllers use the D-pad or left stick and face buttons. Automated tests exercise recorded inputs and the keyboard. See the release validation report for physical controller coverage.
