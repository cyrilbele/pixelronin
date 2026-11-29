/* Test double for the host player's WebAssembly ABI, with known RAM, pixels and
   samples. Rebuild with the WASI SDK clang: --target=wasm32 -Oz -nostdlib
   -Wl,--no-entry,--export-all,--strip-all */
static unsigned char input[65536], frame[320 * 224 * 4];
static short samples[4] = {-1234, 4321, 0, 123};
static unsigned ticks;
unsigned pr_abi(void) { return 1; }
void *pr_reserve(unsigned size) {
  return size && size <= sizeof(input) ? input : 0;
}
unsigned pr_load(void) { return input[0] == 0; }
char *pr_error_ptr(void) { return "empty test package"; }
unsigned pr_error_len(void) { return 18; }
unsigned pr_step(unsigned buttons) {
  ++ticks;
  frame[0] = buttons;
  frame[3] = 255;
  return 0;
}
void pr_sound_command(unsigned value) { frame[1] = value; }
void *pr_pixels(void) { return frame; }
void *pr_audio(void) { return samples; }
unsigned pr_stat(unsigned key) { return key == 0 ? ticks : key == 1 ? 2 : 0; }
unsigned pr_ram(unsigned addr) { return addr & 255; }

char *pr_title_ptr(void) { return "Unit Cartridge"; }
unsigned pr_title_len(void) { return 14; }
char *pr_id_ptr(void) { return "unit"; }
unsigned pr_id_len(void) { return 4; }
