#include "../../crates/wasm/native/board.c"
#include <assert.h>
static romdata_t cart;
static uint32_t *target;
static uint16_t fake_vram[65536], pal[4096];
static uint8_t ram[65536];
static int16_t audio[4] = {1, -2, 3, -4};
static unsigned (*port[2])(unsigned), (*system_port[5])(void);
static unsigned latch, latched_address;
void geo_init(void) {}
void geo_reset(int hard) { assert(hard == 1); }
void geo_exec(void) {
  pr_geo_cycles(12, 0);
  pr_geo_cycles(7, 1);
  pr_geo_columns(0, 381);
  pr_geo_columns(32, 9);
}
romdata_t *geo_romdata_ptr(void) { return &cart; }
void geo_log_set_callback(void (*cb)(int, const char *, ...)) {
  cb(0, "fixture");
}
void geo_input_set_callback(unsigned i, unsigned (*cb)(unsigned)) {
  port[i] = cb;
}
void geo_input_sys_set_callback(unsigned i, unsigned (*cb)(void)) {
  system_port[i] = cb;
}
void geo_set_region(int region) { assert(region == REGION_EU); }
void geo_set_system(int system) { assert(system == SYSTEM_MVS); }
void geo_set_div68k(int div) { assert(div == 1); }
void geo_lspc_set_buffer(uint32_t *v) { target = v; }
void geo_lspc_set_sprlimit(unsigned n) { assert(n == 96); }
void geo_lspc_set_palette(unsigned n) { assert(n == 1); }
void geo_lspc_set_fix(unsigned fix) { assert(fix == LSPC_FIX_CART); }
void geo_lspc_set_fix_banksw(unsigned b) { assert(b == FIX_BANKSW_NONE); }
void geo_lspc_postload(void) {}
void geo_m68k_postload(void) {}
void geo_m68k_board_set(unsigned b) { assert(b == BOARD_DEFAULT); }
const void *geo_lspc_vram_ptr(void) { return fake_vram; }
const void *geo_m68k_ram_ptr(void) { return ram; }
uint16_t geo_lspc_palram_rd16(uint32_t a) { return pal[a / 2]; }
int16_t *geo_ymfm_get_buffer(void) { return audio; }
unsigned m68k_get_reg(void *ctx, m68k_register_t reg) {
  (void)ctx;
  return reg == M68K_REG_PC ? 77 : 101;
}
void m68k_write_memory_8(unsigned a, unsigned v) {
  latched_address = a;
  latch = v;
}

int main(void) {
  uint8_t chip[9] = {0};
  pr_geo_init(chip, 42, chip + 1, chip + 2, chip + 3, chip + 4, chip + 5,
              chip + 6, chip + 7, chip + 8);
  assert(cart.b == chip && cart.bsz == 42 && cart.c == chip + 5 &&
         cart.v1 == cart.v2 && cart.v2 == chip + 8);
  assert(system_port[1]() == 0xbf);
  pr_geo_step(256 | 4);
  assert(port[0](0) == 0xfb && port[1](1) == 0xff);
  assert(system_port[0]() == 7 && system_port[1]() == 0xbe &&
         system_port[2]() == 0xc0 && system_port[3]() == 255);
  target[24 * 320] = 0x7f112233;
  assert(pr_geo_pixels()[0] == 0xff332211);
  geo_mixer_output(2);
  assert(pr_geo_audio()[1] == -2 && pr_geo_stat(1) == 2);
  fake_vram[0x8201] = 1;
  fake_vram[0x8202] = 0x40;
  fake_vram[0x8204] = 0x40;
  pal[17] = 5;
  pal[18] = 9;
  pal[32] = 20;
  pr_geo_watchdog_trip();
  pr_geo_unsupported_bank_write(42);
  pr_geo_unsupported_bank_write(51);
  const unsigned expected[] = {1, 2, 9, 16, 19, 12, 1, 77, 2, 2, 2, 42, 101, 0};
  for (unsigned i = 0; i < sizeof(expected) / sizeof(*expected); i++)
    assert(pr_geo_stat(i) == expected[i]);
  ram[65535] = 23;
  assert(pr_geo_ram(65535) == 23 && pr_geo_ram(65536) == 0);
  pr_geo_sound_command(99);
  assert(latched_address == 0x320000 && latch == 99);
  return 0;
}
