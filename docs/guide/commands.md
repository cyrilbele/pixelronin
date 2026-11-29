# CLI command reference

Run `pixelronin --help` to list commands or `pixelronin <command> --help` for command options. Export and screenshot paths are relative to your current directory. Use `--project DIRECTORY` to select a WDoc working directory. Playback and inspection commands can also open a standalone build with `--cart game.zip`.

| Command | Result |
|---|---|
| `audio list/get/set/new-song/new-effect/rename/duplicate/import-wav/midi-info/import-midi/audition` | Manage the whole YM2610 library in a WDoc, map MIDI and render stereo cartridge audio. [Composer guide](music.md) |
| `sprites list/new/add-animation/timing/paint/fill/sample/import/export/play/preview/migrate` | Manage named full-frame graphics in a WDoc or checkout. Use `sprites --help` to list the commands. |
| `studio [FILE.wdoc or DIRECTORY]` | Open the native editor. Without an argument, use the current project or show the project chooser. |
| `new DIRECTORY --template ronin-dodge` | Create a new directory with the C game, PNG assets and WDoc archive. |
| `open FILE.wdoc DIRECTORY` | Extract the sources and attachments into a new directory. |
| `save`, `history`, `restore REVISION DIRECTORY` | Save files, list revisions or restore a revision into a new copy. |
| `build` | Save the project, compile C and Z80, and publish the last successful build. |
| `inspect` | Show the manifest, sizes and hashes. Inside a project, include compiler measurements. |
| `play` | Open the Mac player. Options include `--mute`, `--frames N`, `--replay INPUT.json` and `--record OUTPUT.json`. |
| `render --frame N --out capture.png` | Run the first N frames and capture the last one. Use `--replay` to supply recorded inputs. |
| `web --out game.html` | Write a self-contained player with the cartridge and WASM module. |
| `check --hardware --frames N` | Validate the chips and measure N emulated frames. Accepts `--replay`. |
| `export --target PROFILE --out FILE` | Write a `mvs-linear-v1` ZIP, a `neosd` file or a `mame` package. |
| `docs list`, `docs show PAGE`, `docs search WORDS` | List pages, print Markdown or search the manual. |
| `docs export DIRECTORY` | Copy all embedded Markdown pages to a new directory. Open its `README.md` to browse the index. |
| `doctor` | Locate the bundled compiler. JSON output includes the SDK version and kernel hash. |

## Use the CLI from another tool

Pass the global `--json` flag to receive a single UTF-8 JSON object on standard output, including for invalid arguments. Successful replies have `schema: 1`, `ok: true`, `command` and `data`. Command errors include `ok: false`, `error` and `code`. A failed emulated hardware check keeps its measurements in `data`.

| Exit code | Meaning |
|---:|---|
| 0 | Command completed. A resource overrun can return a warning. A search with no matches returns an empty list. |
| 1 | Invalid files, data, build environment or project conflict. |
| 2 | Invalid command-line arguments. |
| 3 | The emulated hardware check detected an error, such as a watchdog reset. |

```sh
pixelronin --json docs search "sprites palette"
pixelronin --project demo --json inspect
pixelronin --project demo --json check --hardware --frames 430
```

Search ignores case and accents. Every search word must occur on the page or in its keywords or identifier. Each result includes the page ID, title, excerpt and Markdown line number. To keep a single page, run `pixelronin docs show c-sdk > my-c-guide.md`.
