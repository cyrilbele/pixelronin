# Create and play your first game

The Apple Silicon kit includes a Motorola 68000 C compiler, Z80 assembler, player, open-source BIOS, Ronin Dodge template and this manual. Extract the kit and add its `bin` directory to your `PATH`, or invoke the binary by its full path.

```sh
pixelronin new demo --template ronin-dodge
cd demo
pixelronin build
pixelronin play
```

Use the arrow keys to move. Press Space, Z or Enter to start a round. Dodge the shurikens and collect the gold seals. P pauses, R resets the cartridge and Escape closes the window. On an SDL-compatible controller, use the D-pad or left stick, A and Start.

## Open the integrated editor

Run `pixelronin studio` inside the demo project or double-click **PixelRonin Studio.app** and choose **Open Project…**. **Code**, **Sprites** and **Audio** edit the same WDoc. **Build & Play** runs the saved game in the preview. **Manual** searches these guides offline. [Studio guide](studio.md)

## Edit the game in C

Open `src/main.c`. In `update`, change the bonus for collecting a seal from `25` to `50`. Run `pixelronin build`. The CLI saves the edit in `game.wdoc`, compiles the C source into 68000 instructions and prints the path to the cartridge ZIP. `pixelronin play` opens the last successful build. Use `pixelronin save` to save edits before compiling.

```sh
pixelronin render --frame 120 --out title.png
pixelronin check --hardware
pixelronin web --out demo.html
pixelronin export --target neosd --out demo.neo
```

Double-click `demo.html`. The offline player contains the same ZIP. Choose **Export ROM** to save it. To verify your cartridge in an independent emulator, read `pixelronin docs show mame`.
