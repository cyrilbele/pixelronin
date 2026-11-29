#include <assert.h>
#include <setjmp.h>
#define main unit_game_main
#include "caravan.c.inc"
#undef main

static jmp_buf stop_game;
static unsigned frames, points, sky_moves, road_moves, palettes;
static uint16_t bus[3];
volatile uint16_t *unit_reg16(unsigned addr) {
  return &bus[(addr - 0x3c0000) / 2];
}
void pr_init(void) {}
void pr_text(uint16_t x, uint16_t y, const char *text, uint16_t p) {
  (void)x;
  (void)y;
  assert(text && p == 2);
}
void pr_sound(uint8_t cmd) {
  if (cmd == PR_SFX_POINT)
    points++;
  else
    assert(cmd == PR_SFX_START);
}
void pr_palette(uint16_t n, const uint16_t col[16]) {
  assert(col && n > 0 && n < 4);
  palettes++;
}
void pr_move(uint16_t c, int16_t x, int16_t y, uint16_t r) {
  assert(r == 14 && y == 0 && x >= 0 && x < 320);
  if (c < 22)
    sky_moves++;
  else
    road_moves++;
}
void pr_hide(uint16_t c) { assert(c == 21 || c == 42); }
void pr_strip(uint16_t c, int16_t x, int16_t y, uint16_t t, uint16_t r,
              uint16_t s, uint16_t p, uint16_t f) {
  (void)x;
  (void)y;
  (void)t;
  assert(c > 0 && (r == 14 || r == 4) && (s == 20 || s == 8) && p && !f);
}
uint16_t pr_vblank(void) {
  if (frames == 105)
    longjmp(stop_game, 1);
  return ++frames;
}
PrInput pr_input(void) {
  return (PrInput){frames == 1 ? PR_LEFT : PR_RIGHT,
                   (frames == 2 || frames == 105) ? PR_A : 0, 0};
}
int main(void) {
  if (setjmp(stop_game) == 0)
    unit_game_main();
  assert(palettes == 3 && points == 2 && sky_moves == 20 * frames &&
         road_moves == 20 * frames);
  assert(game_scene == 0 && game_x == 192 && game_y == 127 &&
         game_tick == 105 && game_best == 105);
  return 0;
}
