# Ronin Dodge

Cross the mountain pass at dusk. Use the arrow keys to move. A shuriken ends the round and each gold seal earns 25 points. Press A or Start to begin or play again. On a keyboard, Z and Space map to A, and Enter maps to Start.

Edit `src/main.c`, then run `pixelronin build` and `pixelronin play`. For a visible first change, replace `25` with `50` in the seal bonus calculation. The game reserves sprite columns 1–20 for the landscape, 24–25 for the player and 32–41 for objects.

Both PNG atlases are original. The first 14 rows of `assets/sprites.png` draw the scenery. The player and objects occupy the next two rows. In `assets/fix.png`, the first 160 tiles include the ASCII font and the remaining tiles form the title screen. The `pixelronin.json` manifest selects both atlases and enables strict palette conversion.

Use `pixelronin docs search palette` for the conversion rules and `pixelronin docs show c-sdk` for the drawing, input and collision functions.
