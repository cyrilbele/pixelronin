#include "pixelronin.h"
#include "pr_assets.h"
#include <assert.h>
#include <stddef.h>

const uint16_t pr_asset_sprite_palette[16] = {0, 0x1234},
               pr_asset_fix_palette[16] = {0, 0x5678};
const uint16_t pr_asset_sprite_tile[64] = {[1] = 17, [3] = 19},
               pr_asset_fix_tile[128] = {['A'] = 7, ['2'] = 9};
const uint8_t pr_asset_sprite_flip[64] = {[3] = 2};
static uint16_t address, increment, vram[65536], palettes[4096], zoom_data;
static uint8_t regs[0x100000];
static unsigned direct_zoom;

volatile uint8_t *unit_reg8(unsigned a) {
  assert(a >= 0x300000 && a < 0x400000);
  return &regs[a - 0x300000];
}
volatile uint16_t *unit_reg16(unsigned a) {
  if (a >= 0x400000 && a <= 0x401ffe)
    return &palettes[(a - 0x400000) / 2];
  switch (a) {
  case 0x3c0000:
    return &address;
  case 0x3c0004:
    return &increment;
  case 0x3c0002: {
    if (direct_zoom)
      return &zoom_data;
    uint16_t index = address;
    address += increment;
    return &vram[index];
  }
  default:
    assert(0);
    return NULL;
  }
}
void *unit_memcpy(void *, const void *, size_t);
void *unit_memset(void *, int, size_t);
int main(void) {
  pr_init();
  assert(regs[0x20000] == 3 && palettes[17] == 0x1234 &&
         palettes[33] == 0x5678);
  pr_background(0x4512);
  assert(palettes[4095] == 0x4512);
  assert(pr_vblank() == 1 && pr_vblank() == 2);
  regs[0] = 0xef;
  regs[0x80000] = 0xfe;
  PrInput pad = pr_input();
  assert(pad.pressed == (PR_A | PR_START));
  regs[0] = 255;
  assert(pr_input().released == PR_A);
  pr_text(0, 0, "A", 2);
  assert(vram[0x7002] == 0x2007);
  pr_number(0, 1, 12, 2, 3);
  assert(vram[0x7023] == 0x3009);
  pr_sprite(2, 3, 4, 1, 3, 0);
  assert(vram[128] == 17 && vram[129] == 0x300);
  uint16_t starts[] = {1, 3};
  PrGraphic g = {2, 2, 2, 2, 12, 1, 5, pr_asset_sprite_palette, starts};
  pr_graphic_palette(&g);
  assert(palettes[81] == 0x1234);
  assert(pr_graphic_frame(&g, 5) == 1);
  assert(pr_graphic_frame(&g, 10) == 0);
  g.loop = 0;
  assert(pr_graphic_frame(&g, 600) == 1);
  pr_graphic_draw(&g, 0, 10, 12, 20);
  assert(vram[640] == 17 && vram[642] == 19 && vram[643] == 0x502);
  pr_graphic_move(&g, 10, 22, 45);
  assert(vram[0x840b] == 38u << 7);
  pr_graphic_hide(&g, 10);
  assert(vram[0x820a] == 0 && vram[0x820b] == 0);
  g.columns = 20;
  pr_background_scroll_x(&g, 10, -1, 0);
  assert(vram[0x840a] == 1u << 7 && vram[0x821e] != 0);
  pr_background_scroll_x(&g, 10, 16, 0);
  assert(vram[0x821e] == 0);
  direct_zoom = 1;
  pr_graphic_zoom(&g, 4, 15, 255);
  assert(address == 0x8217 && zoom_data == 0x40);
  pr_song_play(64);
  assert(regs[0x20000] == 64);
  pr_effect_play(34);
  assert(regs[0x20000] == 34);
  pr_song_stop();
  assert(regs[0x20000] == 49);
  pr_effects_stop();
  assert(regs[0x20000] == 50);
  unsigned char buf[] = {1, 2, 3, 4}, src[] = {8, 9};
  assert(unit_memcpy(buf + 1, src, 2) == buf + 1 && buf[2] == 9);
  assert(unit_memset(buf + 1, 0x123, 2) == buf + 1 && buf[1] == 0x23 &&
         buf[2] == 0x23 && buf[3] == 4);
  return 0;
}
