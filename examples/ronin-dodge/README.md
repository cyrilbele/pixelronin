# Ronin Dodge

Cross the mountain pass at dusk. Use the arrow keys to move. A shuriken ends the round and each gold seal earns 25 points. Press A or Start to begin or play again. On a keyboard, Z and Space map to A, and Enter maps to Start.

Edit `src/main.c`, then run `pixelronin build` and `pixelronin play`. For a visible first change, replace `25` with `50` in the seal bonus calculation. The game reserves sprite columns 1–20 for the landscape, 24–25 for the player and 32–41 for objects.

In Studio, open **Sprites → Ronin → Idle**. Move the slider to either pose, paint anywhere on the 32 × 32 frame, and press Play to watch the scarf move. Choose **Mountain pass** to edit the full 320 × 224 background. Save with ⌘S and play the cartridge with ⌘Return. To inspect the same frames from a terminal, run `pixelronin sprites list` or `pixelronin sprites play ronin idle` in the project.

The named artwork also feeds the original game's numeric tile references. The first 14 rows of `assets/sprites.png` draw the scenery. The player and objects occupy the next two rows. In `assets/fix.png`, the first 160 tiles include the ASCII font and the remaining tiles form the title screen. The project manifest enables strict palette conversion.

Use `pixelronin docs search palette` for the conversion rules and `pixelronin docs show c-sdk` for the drawing, input and collision functions.
