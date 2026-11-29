# Open, edit and play a project in Studio

Double-click **PixelRonin Studio.app** in the extracted Apple Silicon kit. You can also drag the app to Applications. The app includes its compiler, emulator, source editor, sprite and audio editors, and Markdown manual. It runs offline on Apple Silicon Macs with macOS 26 or later.

## Open or create a game

1. Choose **Open Project…** (⌘O) and select a `.wdoc` file or a PixelRonin project folder. The kit includes `examples/Ronin-Dodge.wdoc`. Use **New Project…** (⌘N), choose **Ronin Dodge** or **Caravan Pass** under **Starter project**, and save a new editable WDoc. Caravan Pass features a 128 × 64 tracked lantern house, four animation frames and two scrolling backgrounds.
2. Studio opens `src/main.c`. Pick another source, header, project settings file or README from **File** in the Code view. **New file…** adds a C file under `src/` or a header under `include/` or `src/`.
3. Use **Save** (⌘S) to write all pending changes to the project. A dot next to Save indicates unsaved edits. The project menu offers **Save a Copy…** (⇧⌘S) and **Reload Project**. Recent projects appear in the opening window.

The Mac **View** menu switches between **Code** (⌘1), **Sprites** (⌘2), **Audio** (⌘3) and **Game** (⌘4). The selected editor receives keyboard focus. **File → New Source File…** (⌥⌘N) opens the project’s source-file dialog.

From a terminal with the kit on your PATH, launch Studio with a project path. Enclose paths containing spaces in quotes.

```sh
pixelronin studio "examples/Ronin-Dodge.wdoc"
pixelronin studio "/path/to/my project"
```

## Edit the code

In the starter, find `game_x = 227;` in `main` using ⌘F. Change `227` to `175`. Building moves the hero on the title screen. The editor highlights C, tracks undo and redo, and remembers the cursor when switching files. C sources added under `src/` compile with the rest of the project. Headers in `include/` can be included by name.

## Draw a sprite or background

Choose **Sprites**. The library lists backgrounds and sprites by name. Select **Ronin** to see the complete 32 × 32 character. Use the frame slider or thumbnails to compare both poses. Choose **Play** to watch the animation and the slider together. **Loop** and **FPS** control the preview and are saved with the animation.

Choose **+ New**, enter a name and select **Sprite** or **Background**. Set a sprite’s width and height in multiples of 16 pixels, then name its first animation and choose its frame count. A background receives the target’s full 320 × 224 canvas automatically. The name `bg` is reserved. Choose **+ Animation** on a sprite, enter an animation name and frame count, and select a frame to draw. New frames start transparent.

**Pencil**, **Eraser**, **Fill** and **Eyedropper** work anywhere on the full frame. Pick an existing swatch or use **Ink** for a custom color. **Import frame** accepts a PNG matching the resource dimensions. Use **Undo**, **Redo** and the zoom selector while drawing. For keyboard editing, focus the canvas, use the arrows to move the pixel cursor and press Space to draw or Delete to erase.

An edit changes the selected frame. To change the hat throughout Ronin’s idle animation, edit both poses. To try a single-frame edit first, select **Gold seal**. Choose **Save** (⌘S) to keep all resource edits in the WDoc. **Build & Play** (⌘Return) recompiles them into the cartridge.

**Tile atlases & FIX** opens the low-level PNG editor for existing numeric tile code and the 8 × 8 FIX foreground. Choose **Back to resources** to return to whole frames. The CLI exposes the same named resources to scripts and AI tools. [Graphics and CLI guide](graphics.md)

## Edit music and effects

Choose **Audio**. Select a numbered step on **Voice B** or **Voice C**, then choose its pitch, click a piano key, or choose **Rest**. Arrow keys move between steps. Delete enters a rest. Set the tempo and track volumes. **Audition** plays the pattern in Studio. **Play music on boot** and **Loop** control cartridge playback.

Choose **Sound effects** to edit the pitch, volume and decay of Start, Point or Hit. Use **Audition** to hear an effect. Save, then build to hear the edited sound on the emulated YM2610. [Music and sound effects](music.md)

## Build and play inside the editor

Choose **Build & Play** (⌘Return). Studio saves the project, compiles it and starts the cartridge in the Game preview. Click the game screen for keyboard input. Press **Enter** or **Space** to start Ronin Dodge, and use the arrow keys to move. The player has pause, reset and sound controls. Choose **Game** to expand the preview.

A successful build shows the WDoc revision and ROM fingerprint in **Build output**. A compiler failure leaves the saved source and previous playable cartridge available. Click a source diagnostic to jump to the reported line, correct it, then build again.

## Search the manual

Choose **Manual** or press ⌘K. Browse by title or enter words such as `palette transparency`. Select a result to jump to the matching passage. Enter opens the first match. Clearing the field restores the page list. The same Markdown and search index are embedded in the CLI.

```sh
pixelronin docs search "palette transparency"
pixelronin docs show studio
pixelronin docs export ./pixelronin-manual
```

## Work with another editor

Opening a standalone WDoc edits that file directly. Opening a CLI checkout reads its working sources, including saved changes from another editor. Studio verifies the project before saving or building. If it changed on disk, choose **Save a Copy…** to keep your window's version under a new filename, or **Reload Project** to read the disk version. [WDoc projects and revisions](wdoc-projects.md)

If a checkout contains unfinished project settings, Studio opens `pixelronin.json` for correction. While you repair it, the asset editors use the last settings recorded in the WDoc. If a score contains unfinished JSON, **Audio → Edit assets/audio.json** takes you to its source.
