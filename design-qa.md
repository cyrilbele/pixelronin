# Studio sprite workspace

final result: passed

The reference is the supplied `codex-clipboard-c81dda7b-5b02-412f-b4f6-588afaa00a99.png` (1,601 × 983 pixels). The Chromium capture uses a 1,600 × 982 CSS viewport at device scale 1. The comparison fits both full views to 800 × 491 and inspects the resource drawer and timeline at their original scale. [Rendered workspace](docs/validation/sprite-workspace.png)

## What changed after the first comparison

The first implementation left less room for the resource library and creation form than the reference. The revised layout widens both columns, brings the animation tabs and drawing tools closer to the selected resource title, and enlarges the preview, palette swatches and text. The open drawer now begins at x = 1,202 of 1,600. The library separates backgrounds and sprites, the canvas shows the whole pose, and the timeline stays directly under it. The drawer keeps the name, type, target size and creation controls visible together.

The side-by-side comparison used the same **Temple gate** name and **Background** selection. The reference shows an eight-frame running character. The live project supplies its original two-frame, 32 × 32 straw-hat character. The tabs, thumbnails, palette and frame counter report the contents of the open WDoc. The preview and the timeline use those same PNGs.

Switching from a focused drawing canvas to the game exposed a resize-observer warning in compact WebKit. Canvas fitting now waits for the next animation frame and writes a size only when it changes. The repeated compact-window workflow completed with zero JavaScript errors. The build shortcut also preserved the focused drawing.

## Interaction checks

Chromium at 1,250 × 800 and WebKit at 780 × 532 exercised the resource list, both resource types, named clips, a full-frame brush stroke, undo and redo, the slider and playback. Both saved and reopened the edited frame and read it back through the CLI. The test also checks for JavaScript errors and external requests. The native Mac New Project sheet was exercised separately with Caravan Pass. Its four-frame timeline advanced through every frame while playing. [Studio validation](docs/studio-validation.md)

## Music and sound effects

The two audio views use the existing Studio window, navigation and project controls. A side-by-side comparison at 1555 × 1011 used both supplied references and screenshots of the running app. The song library, arrangement, lower editor and inspector share the reference’s column boundaries. Colored clips show the actual notes, effect gates and sample data in the open WDoc. The original starter contains two songs and three effects. Its frame-drum waveform is visible wherever that instrument is used.

The comparison led to larger track labels, taller layer lanes, a bar ruler, a full-height piano keyboard and more spacing around the transport. Long blocks can be edited four measures at a time. At 780 × 532 the inspector opens beside the editor and scrolls independently. Chromium and WebKit exercised the compact inspector, pitch and volume controls, MIDI mapping, WAV edits, save and reopen, and playback in the game. [Music and sound effects](docs/guide/music.md)
