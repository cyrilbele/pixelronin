/* PixelRonin's I/O-free bindings to the standard MVS cartridge board. */
#include <stddef.h>
#include <stdint.h>

#include "geo.h"
#include "geo_lspc.h"
#include "geo_m68k.h"
#include "geo_ymfm.h"
#include "m68k/m68k.h"

static uint32_t video[LSPC_WIDTH * LSPC_SCANLINES];
static uint32_t rgba[320 * 224];
static const int16_t *pcm;
static unsigned samples, input, frame, peak_columns, peak_y, watchdog_resets;
static uint32_t cpu_cycles, running_cycles;
static unsigned unsupported_bank_writes, first_bank_address, first_bank_pc;
static unsigned system_a(void) { return 0x07; }
static unsigned system_b(void) { return (input & 256) ? 0xbe : 0xbf; }
static unsigned system_type(void) { return 0xc0; }
static unsigned switches(void) { return 0xff; }
static unsigned joystick(unsigned port) { return port ? 0xff : (~input & 255); }
static void record_log(int level, const char *fmt, ...) {
    (void)level; (void)fmt;
}
void pr_geo_watchdog_trip(void) { ++watchdog_resets; }
void pr_geo_unsupported_bank_write(unsigned addr) {
    if (unsupported_bank_writes == 0) {
        first_bank_address = addr;
        first_bank_pc = m68k_get_reg(NULL, M68K_REG_PPC);
    }
    ++unsupported_bank_writes;
}
static void capture_audio(size_t stereo_frames) {
    pcm = geo_ymfm_get_buffer();
    samples = stereo_frames;
}
void (*geo_mixer_output)(size_t) = capture_audio;
void pr_geo_columns(unsigned line, unsigned columns) {
    if (line >= 16 && line < 240 && columns > peak_columns) {
        peak_columns = columns;
        peak_y = line - 16;
    }
}
void pr_geo_cycles(unsigned cycles, int stopped) {
    cpu_cycles += cycles;
    if (!stopped) running_cycles += cycles;
}

/* Rust validates sizes, decompresses the free BIOS and owns each buffer for
   the life of this WebAssembly instance. Geolith word-swaps B/P in place. */
void pr_geo_init(uint8_t *b, size_t bs, uint8_t *zoom, uint8_t *sfix,
                 uint8_t *sm1, uint8_t *p, uint8_t *c, uint8_t *s,
                 uint8_t *m, uint8_t *v) {
    geo_log_set_callback(record_log);
    geo_set_region(REGION_EU);
    geo_set_system(SYSTEM_MVS);
    geo_set_div68k(1);
    geo_lspc_set_buffer(video);
    geo_lspc_set_sprlimit(96);
    geo_lspc_set_palette(1);
    geo_init();
    romdata_t *rom = geo_romdata_ptr();
    rom->b = b; rom->bsz = bs;
    rom->l0 = zoom; rom->l0sz = 0x20000;
    rom->sfix = sfix; rom->sfixsz = 0x20000;
    rom->sm = sm1; rom->smsz = 0x20000;
    rom->p = p; rom->psz = 0x100000;
    rom->c = c; rom->csz = 0x100000;
    rom->s = s; rom->ssz = 0x20000;
    rom->m = m; rom->msz = 0x20000;
    rom->v1 = rom->v2 = v; rom->v1sz = rom->v2sz = 0x80000;
    geo_lspc_postload();
    geo_lspc_set_fix(LSPC_FIX_CART);
    geo_lspc_set_fix_banksw(FIX_BANKSW_NONE);
    geo_m68k_postload();
    geo_m68k_board_set(BOARD_DEFAULT);
    geo_input_set_callback(0, joystick);
    geo_input_set_callback(1, joystick);
    geo_input_sys_set_callback(0, system_a);
    geo_input_sys_set_callback(1, system_b);
    geo_input_sys_set_callback(2, system_type);
    geo_input_sys_set_callback(3, switches);
    geo_input_sys_set_callback(4, switches);
    geo_reset(1);
}
void pr_geo_sound_command(unsigned command) {
    m68k_write_memory_8(0x320000, command);
}
void pr_geo_step(unsigned buttons) {
    input = buttons;
    peak_columns = peak_y = cpu_cycles = running_cycles = 0;
    geo_exec();
    ++frame;
}
const uint32_t *pr_geo_pixels(void) {
    const uint32_t *display = video + 24 * 320;
    for (size_t i = 0; i < 320*224; ++i) {
        uint32_t argb = display[i];
        rgba[i] = 0xff000000 | ((argb & 255) << 16) | (argb & 0xff00) | ((argb >> 16) & 255);
    }
    return rgba;
}
const int16_t *pr_geo_audio(void) { return pcm; }
/* Count enabled SCB3 columns, including chained columns inheriting their leader's height. */
static unsigned enabled_columns(void) {
    const uint16_t *vram = geo_lspc_vram_ptr();
    unsigned total = 0, height = 0;
    for (unsigned i = 1; i <= 381; ++i) {
        uint16_t attr = vram[0x8200 + i];
        if (!(attr & 0x40)) height = attr & 0x3f;
        if (height) ++total;
    }
    return total;
}

/* Number of 16-entry palettes with a nonzero word in the selected hardware bank. */
static unsigned populated_palettes(void) {
    unsigned count = 0;
    for (unsigned group = 0; group < 256; ++group) {
        for (unsigned index = 0; index < 16; ++index) {
            if (geo_lspc_palram_rd16(2 * (group * 16 + index)) != 0) {
                ++count;
                break;
            }
        }
    }
    return count;
}
unsigned pr_geo_stat(unsigned key) {
    switch (key) {
        case 0: return frame;
        case 1: return samples;
        case 2: return peak_columns;
        case 3: return peak_y;
        case 4: return cpu_cycles;
        case 5: return running_cycles;
        case 6: return watchdog_resets;
        case 7: return m68k_get_reg(NULL,M68K_REG_PC);
        case 8: return enabled_columns();
        case 9: return populated_palettes();
        case 10: return unsupported_bank_writes;
        case 11: return first_bank_address;
        case 12: return first_bank_pc;
        default: return 0;
    }
}
unsigned pr_geo_ram(unsigned offset) {
    const uint8_t *ram = geo_m68k_ram_ptr();
    return offset < 0x10000 ? ram[offset] : 0;
}
