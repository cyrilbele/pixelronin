#include "pixelronin.h"
#include "pr_assets.h"

#ifndef PR_WAIT_INTERRUPT
#define PR_WAIT_INTERRUPT() __asm__ volatile ("stop #0x2000" ::: "memory")
#endif
#define VRAM_ADDR PR_MMIO16(0x3c0000)
#define VRAM_DATA PR_MMIO16(0x3c0002)
#define VRAM_MOD PR_MMIO16(0x3c0004)

static volatile uint16_t vblank_count;
static uint16_t previous_input;

/* Called on IRQ1 by the ngdevkit cartridge startup. */
void rom_callback_VBlank(void) { ++vblank_count; }

static void vram(uint16_t address, uint16_t value) {
    VRAM_ADDR = address;
    VRAM_DATA = value;
}

uint16_t pr_vblank(void) {
    uint16_t previous = vblank_count;
    while (previous == vblank_count) PR_WAIT_INTERRUPT();
    return vblank_count;
}

PrInput pr_input(void) {
    uint16_t held = (uint8_t)~PR_MMIO8(0x300000);
    if (!(PR_MMIO8(0x380000) & 1)) held |= PR_START;
    PrInput result = pr_input_edges(previous_input, held);
    previous_input = held;
    return result;
}

void pr_sound(uint8_t command) { PR_MMIO8(0x320000) = command; }
void pr_background(uint16_t color) { PR_MMIO16(0x401ffe) = color; }
void pr_palette(uint16_t bank, const uint16_t colors[16]) {
    if (bank >= 256) return;
    volatile uint16_t *dest = &PR_MMIO16(0x400000) + bank * 16;
    for (uint16_t i = 0; i < 16; ++i) dest[i] = colors[i];
}
void pr_fix_clear(void) {
    VRAM_MOD = 1; VRAM_ADDR = 0x7000;
    for (uint16_t i = 0; i < 40*32; ++i) VRAM_DATA = 0;
}
void pr_init(void) {
    PR_MMIO8(0x3a001b) = 0;
    PR_MMIO8(0x3a001f) = 0;
    PR_MMIO8(0x3a0001) = 0;
    VRAM_MOD = 1; VRAM_ADDR = 0x8200;
    for (uint16_t i = 0; i < 382; ++i) VRAM_DATA = 0;
    pr_fix_clear();
    pr_palette(1, pr_asset_sprite_palette);
    pr_palette(2, pr_asset_fix_palette);
    pr_background(0);
    pr_sound(3);
}
void pr_fix(uint16_t x, uint16_t y, uint16_t tile, uint16_t palette) {
    if (x >= 40 || y >= 28 || tile >= PR_FIX_COUNT || palette >= 16) return;
    vram(0x7000 + x*32 + y+2, pr_asset_fix_tile[tile] | (palette << 12));
}
void pr_text(uint16_t x, uint16_t y, const char *text, uint16_t palette) {
    while (*text && x < 40) pr_fix(x++, y, (uint8_t)*text++, palette);
}
void pr_number(uint16_t x, uint16_t y, uint16_t value, uint16_t digits, uint16_t palette) {
    if (digits > 5) digits = 5;
    while (digits) { --digits; pr_fix(x + digits, y, '0' + value % 10, palette); value /= 10; }
}
void pr_hide(uint16_t column) {
    if (column && column <= 381) vram(0x8200 + column, 0);
}
void pr_move(uint16_t column, int16_t x, int16_t y, uint16_t rows) {
    if (!column || column > 381 || rows > 32) return;
    vram(0x8200 + column, (((496u - (uint16_t)y) & 511u) << 7) | rows);
    vram(0x8400 + column, ((uint16_t)x & 511u) << 7);
}
void pr_strip(uint16_t column, int16_t x, int16_t y, uint16_t first, uint16_t rows,
              uint16_t stride, uint16_t palette, uint16_t flip) {
    if (!column || column > 381 || !rows || rows > 32 || palette > 255 ||
        (uint32_t)first + (uint32_t)(rows-1)*stride >= PR_SPRITE_COUNT) return;
    VRAM_MOD = 1; VRAM_ADDR = column * 64;
    for (uint16_t row = 0; row < rows; ++row) {
        uint16_t logical = first + row * stride;
        VRAM_DATA = pr_asset_sprite_tile[logical];
        VRAM_DATA = (palette << 8) | (pr_asset_sprite_flip[logical] ^ (flip & 3));
    }
    vram(0x8000 + column, 0x0fff);
    pr_move(column, x, y, rows);
}
void pr_sprite(uint16_t col, int16_t x, int16_t y, uint16_t tile, uint16_t palette, uint16_t flip) {
    pr_strip(col, x, y, tile, 1, 0, palette, flip);
}
