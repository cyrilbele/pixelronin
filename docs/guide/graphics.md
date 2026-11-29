# Sprite graphics, palettes and the FIX layer

Place PNGs in `assets/`. In `pixelronin.json`, `sprites` selects the sprite atlas and `fix` selects the foreground atlas. The compiler reads tiles left to right, then top to bottom. Sprite atlas dimensions must be multiples of 16 pixels. FIX dimensions must be multiples of 8. Use successive tiles in one atlas for animation.

## Palette and transparency

Each atlas shares one palette of 15 visible colors. Alpha 0 reveals the layer below. Alpha 255 draws the chosen color, including black. Intermediate alpha values produce an error with the pixel coordinates. Visible colors use 5 bits per component.

With `strict_palette: true`, the sixteenth visible color produces an error with the filename and position. With `false`, weighted median cut generates a deterministic 15-color palette. In `report.json` you can compare the number of source RGB555 colors with the number used. At startup, `pr_init` loads sprite colors into palette 1 and FIX colors into palette 2 of the active hardware bank. Each bank holds 256 palettes of 16 entries. Use `pr_palette` to draw several instances of one pattern in different colors.

## Tile layout and flips

Sprites use bitplanes in the C1 and C2 ROMs. The packer reuses identical patterns and their horizontal or vertical flips. The S1 ROM stores FIX tiles and only deduplicates identical patterns. Pass the tile's original logical atlas index to the API. Physical tile zero stays transparent.

A Neo Geo sprite is a 16-pixel-wide column. `pr_strip` stacks tiles vertically and `pr_move` moves the entire column. Higher-numbered columns draw over lower-numbered ones. FIX draws over all sprites. The visible area is 320 × 224 pixels. Leave a margin for text intended for a CRT.
