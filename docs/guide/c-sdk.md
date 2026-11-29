# Write a game with the C SDK

Include `pixelronin.h` and define `int main(void)`. The ngdevkit startup code initializes the data sections and stack. PixelRonin loads the atlas colors into palettes 1 and 2 of the active hardware bank. This example draws the first sprite tile at the center and moves it right while you hold the right arrow.

```c
#include "pixelronin.h"
int main(void) {
    int16_t x = 152;
    pr_init();
    pr_sprite(1, x, 104, 0, 1, 0);
    for (;;) {
        pr_vblank();
        PrInput pad = pr_input();
        if ((pad.held & PR_RIGHT) && x < 304) ++x;
        pr_move(1, x, 104, 1);
    }
}
```

| Function or type | Use |
|---|---|
| `pr_vblank()` | Wait for the next vertical interrupt and return a counter modulo 65,536. |
| `pr_input()` | Read P1 and Start. The `held`, `pressed` and `released` fields distinguish a button's state from a transition. Read once per frame. |
| `pr_sprite`, `pr_strip`, `pr_move`, `pr_hide` | Draw or move sprite columns numbered 1 through 381. A column holds up to 32 tiles. Coordinates are relative to the visible window. |
| `pr_fix`, `pr_text`, `pr_number` | Draw on the 40 × 28 foreground grid. Text uses logical ASCII indices in the FIX atlas. |
| `pr_background`, `pr_palette` | Write the background color or the 16 words in a palette numbered 0 through 255 in the active bank. |
| `PrSpritePool`, `pr_alloc` | Allocate a column from a predefined range. Zero indicates exhaustion. |
| `PrAnimation`, `pr_animate` | Select a tile from the tick count, pose count and duration per pose. |
| `PrBox`, `pr_overlap` | Test two rectangles for overlap. Touching edges alone do not count as a collision. |
| `pr_random`, `pr_score_add` | Generate a repeatable sequence from a 16-bit seed and add to a score with saturation at 65,535. |
| `pr_song_play`, `pr_song_stop`, `pr_effect_play`, `pr_effects_stop` | Start named songs and effects or stop the corresponding group. Include generated `pr_audio.h` for the library’s command constants. |
| `pr_sound` | Send a command to the Z80. The supplied driver uses the YM2610 SSG for the start, bonus and collision sounds. |

See `src/main.c` in Ronin Dodge for the title, gameplay and game-over scenes. The compiler also picks up other `.c` files under `src` and headers under `include`. This freestanding environment provides fixed-width integers, `memcpy` and `memset`. The linker reserves at least 4 KiB for the 68000 stack below the addresses used by the BIOS.

Use `pr_sound(PR_MUSIC_START)` and `pr_sound(PR_MUSIC_STOP)` with a project score to restart or stop its music. [Music and sound effects](music.md)

## Time a scene

`PrScene` stores the scene ID and entry tick in four bytes of game state. Call `pr_scene_enter(&scene, id, tick)` when the scene changes and `pr_scene_age(&scene, tick)` to get its age in VBlanks modulo 65,536.

```c
PrScene intro;
pr_scene_enter(&intro, 0, 65534);
uint16_t age = pr_scene_age(&intro, 3); /* Five VBlanks have elapsed. */
```
