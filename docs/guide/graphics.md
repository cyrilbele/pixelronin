# Sprite resources, animated frames and Neo Geo graphics

A resource is a complete image. In Studio’s **Sprites** view, select a background or sprite from the list. Each background uses the target’s 320 × 224 pixels. For a sprite, choose its width and height in 16-pixel steps from 16 to 512. Give its first animation a name and frame count in the New resource drawer or with `sprites new --animation Idle --frames 4`. Ronin Dodge includes the full two-pose ronin, spinning shuriken, gold seal and mountain pass.

## WDoc storage

`sprites/index.json` contains names, resource types, sizes, animations, frame counts, frame rates and loop choices. Each frame is an ordinary, full-resolution PNG. For example, `sprites/ronin/idle/001.png` is the first hero pose. The mountain pass is `sprites/bg/mountain_pass/still/001.png`. Sprites cannot be named `bg`, in any letter case, since that directory holds backgrounds. Names such as **Clockwork Tank** become stable identifiers such as `clockwork_tank`. The CLI lists both spellings.

Old Ronin Dodge WDocs open with named resources sliced from their own atlas, including changes you previously made. Saving a resource edit or running `sprites migrate` writes the frame files. The original atlas continues to serve numeric tile code. Other valid legacy sheets appear as editable imported resources. Use the original sheet with numeric C code, or create named sprites and backgrounds alongside it.

## Work from the CLI

Use `--project` with a WDoc filename or a checkout directory. Each successful change commits a WDoc revision when the contents change. Add `--json` for machine-readable results, including identifiers, dimensions, frame counts and the revision. Frame numbers begin at **1** in Studio and the CLI.

```sh
pixelronin --project demo sprites list
pixelronin --project demo sprites new "Clockwork Tank" --width 128 --height 64
pixelronin --project demo sprites new "Night sky" --kind background
pixelronin --project demo sprites add-animation clockwork_tank Drive --frames 4 --fps 12
pixelronin --project demo sprites paint clockwork_tank drive 3 96 24 '#d37c48'
pixelronin --project demo sprites fill clockwork_tank drive 3 0 0 '#243445'
pixelronin --project demo sprites paint clockwork_tank drive 3 0 0 transparent
pixelronin --project demo sprites import clockwork_tank drive 2 tread-position.png
pixelronin --project demo sprites timing clockwork_tank drive --fps 10 --once
pixelronin --project demo sprites export clockwork_tank drive 2 --out frame-2.png
pixelronin --project demo sprites sample clockwork_tank drive 3 96 24
pixelronin --project demo sprites play clockwork_tank drive --cycles 2
pixelronin --project demo sprites preview clockwork_tank drive --out drive.png
```

`sample` reports an exact RGBA value. `play` displays each frame in a true-color terminal. With `--json`, it returns the ordered frame paths and timing for tooling. `preview` writes an animated PNG with the clip’s timing. Open it in a browser to watch motion. Omit `--once` when setting timing to enable looping. Imported PNGs must match the declared canvas exactly. Each named animation can hold up to 128 frames and 2,097,152 source pixels in total.

## Draw a named animation from C

The build generates `pr_sprites.h` from your resource and animation identifiers. For example, a **Clockwork Tank** with a **Drive** clip produces `pr_clockwork_tank_drive`. Call `pr_graphic_palette` after `pr_init` to load the clip’s palette. C frame indices begin at **0**.

```c
#include "pixelronin.h"
#include "pr_sprites.h"

int main(void) {
    pr_init();
    pr_graphic_palette(&pr_night_sky_still);
    pr_graphic_palette(&pr_clockwork_tank_drive);
    pr_graphic_draw(&pr_night_sky_still, 0, 1, 0, 0);
    uint16_t elapsed = 0;
    for (;;) {
        pr_vblank();
        uint16_t frame = pr_graphic_frame(&pr_clockwork_tank_drive, elapsed++);
        pr_graphic_draw(&pr_clockwork_tank_drive, frame, 24, 72, 76);
    }
}
```

These calls use the resource’s full width, height and logical tile stride. The example reserves columns 1–20 for the background and 24–31 for the 128-pixel tank. Give simultaneously visible objects disjoint column ranges. Call `pr_graphic_hide` to release their visible strips when switching scenes. Select legacy assets and FIX artwork through `pixelronin.json` and **Tile atlases & FIX**.

## Large characters and background effects

Open `examples/Caravan-Pass.wdoc` in Studio or run `pixelronin new caravan --template caravan-pass`. Choose **Lantern crawler → Drive** to edit its four 128 × 64 poses. Build and play, use Left and Right to move, and press Space or Z to switch size. Both backgrounds and the complete C program are included.

A Neo Geo line sprite holds up to 32 vertically stacked 16 × 16 tiles. Eight adjacent columns make a 128 × 64 tank using four tiles per column. A full 320 × 224 backdrop uses 20 columns. Budget for 96 intersecting columns on any scanline. Two full-width layers and the tank consume 48 where they overlap. FIX is the separate 8 × 8 foreground used for text and the HUD. [SNK development manual, display method](https://www.neogeodev.org/NG.pdf)

For wrapping parallax, draw each background once, reserve **21** columns per layer and leave upper pixels transparent in the foreground. Call `pr_background_scroll_x(&pr_night_sky_still, 1, camera_x / 2, 0)` for the distant layer and use the full camera offset for a nearer layer starting at column 22. The helper fills the screen edge using the extra column in either scroll direction. To move a large drawing without rewriting its tiles, use `pr_graphic_move` on unscaled columns. A palette change can animate water or a sunset without changing the frames.

To shrink a tank, draw the whole frame, then call `pr_graphic_zoom(&pr_clockwork_tank_drive, 24, 7, 127)`. The horizontal setting runs from 0–15 and the vertical setting from 0–255. Full size uses 15 and 255. The helper chains adjacent columns so they stay together. For a moving, scaled group, update the first column with `pr_move(24, x, y, pr_clockwork_tank_drive.rows)`. Redraw and reapply zoom when changing frames. Draw oversize source art when an object should grow toward the screen. [SNK development manual, 3D line sprite and chain bit](https://db.hfsplay.fr/files/2019/07/05/Neo-Geo_Development_Manual_uuts5xr.pdf)

The video hardware also supports automatic four- or eight-tile cycles for patterns such as water and crowds. Those cycles require specially aligned physical tiles and a shared hardware clock. Studio’s named clips use software-selected frames so each animation can have its own length and rate. [SNK development manual, Auto-Action](https://www.neogeodev.org/NG.pdf)

## Palette and transparency

Each new clip uses its own hardware palette of up to 15 visible colors. The linked starter regions share the original atlas palette. Alpha 0 reveals the layer below. Alpha 255 draws the chosen color, including black. Intermediate alpha values produce an error with the pixel coordinates. Visible colors use 5 bits per component.

With `strict_palette: true`, the sixteenth visible color produces an error with the filename and position. With `false`, weighted median cut generates a deterministic 15-color palette. In `report.json` you can compare the number of source RGB555 colors with the number used. At startup, `pr_init` loads sprite colors into palette 1 and FIX colors into palette 2 of the active hardware bank. Each bank holds 256 palettes of 16 entries. Use `pr_palette` to draw several instances of one pattern in different colors.

## Tile layout and flips

Sprites use bitplanes in the C1 and C2 ROMs. The packer reuses identical patterns and their horizontal or vertical flips. The S1 ROM stores FIX tiles and only deduplicates identical patterns. Pass the tile's original logical atlas index to the API. Physical tile zero stays transparent.

A Neo Geo sprite is a 16-pixel-wide column. `pr_strip` stacks tiles vertically and `pr_move` moves the entire column. Higher-numbered columns draw over lower-numbered ones. FIX draws over all sprites. The visible area is 320 × 224 pixels. Leave a margin for text intended for a CRT.
