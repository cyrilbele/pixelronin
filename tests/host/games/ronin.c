#include <assert.h>
#include <setjmp.h>
#define main unit_game_main
#include "../../../examples/ronin-dodge/src/main.c"
#undef main

static unsigned frames, background, fixed, last_sound;
static uint16_t pose[2];
static jmp_buf stop_game;
void pr_init(void) {}
void pr_sound(uint8_t command) { last_sound = command; }
void pr_fix_clear(void) {}
void pr_fix(uint16_t x, uint16_t y, uint16_t tile, uint16_t bank) {
  (void)x;
  (void)y;
  (void)tile;
  assert(bank == 2);
  fixed++;
}
void pr_text(uint16_t x, uint16_t y, const char *text, uint16_t bank) {
  (void)x;
  (void)y;
  assert(text && bank == 2);
}
void pr_number(uint16_t x, uint16_t y, uint16_t v, uint16_t n, uint16_t p) {
  (void)x;
  (void)y;
  (void)v;
  assert(n == 5 && p == 2);
}
void pr_hide(uint16_t col) { assert(col >= 32 && col < 32 + ITEMS); }
void pr_strip(uint16_t col, int16_t x, int16_t y, uint16_t tile, uint16_t rows,
              uint16_t stride, uint16_t p, uint16_t flip) {
  (void)x;
  (void)y;
  assert(stride == 20 && p == 1 && flip == 0);
  if (col <= 20) {
    assert(rows == 14);
    background++;
  } else {
    assert(rows == 2 && (col == 24 || col == 25));
    pose[col - 24] = tile;
  }
}
void pr_sprite(uint16_t col, int16_t x, int16_t y, uint16_t tile, uint16_t pal,
               uint16_t flip) {
  (void)x;
  (void)y;
  assert(col >= 32 && tile >= STAR && pal == 1 && flip == 0);
}
uint16_t pr_vblank(void) {
  if (frames == 3)
    longjmp(stop_game, 1);
  return ++frames;
}
PrInput pr_input(void) { return (PrInput){0, frames == 2 ? PR_START : 0, 0}; }

int main(void) {
  if (setjmp(stop_game) == 0)
    unit_game_main();
  assert(background == 20 && fixed == 40 * 28 && game_scene == PLAYING &&
         game_tick == 1);
  assert(pose[0] == HERO && pose[1] == HERO + 1 && last_sound == PR_SFX_START);
  hero(8);
  assert(pose[0] == HERO + 2 && pose[1] == HERO + 3);
  update((PrInput){PR_RIGHT | PR_UP, 0, 0});
  assert(game_x == 147 && game_y == 168);
  update((PrInput){PR_LEFT | PR_DOWN, 0, 0});
  assert(game_x == 144 && game_y == 170);
  items[0] = (Item){game_x + 8, game_y + 6, 0, SEAL, 1};
  update((PrInput){0});
  assert(game_score == 25 && !items[0].active && last_sound == PR_SFX_POINT);
  items[0] = (Item){0, 220, 8, STAR, 1};
  update((PrInput){0});
  assert(game_score == 30 && !items[0].active);
  items[0] = (Item){game_x + 8, game_y + 6, 0, STAR, 1};
  update((PrInput){0});
  assert(game_scene == FALLEN && game_best == 30 && last_sound == PR_SFX_HIT);
  start_game();
  assert(game_score == 0 && game_best == 30);
  return 0;
}
