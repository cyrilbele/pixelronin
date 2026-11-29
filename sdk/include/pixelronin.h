#ifndef PIXELRONIN_H
#define PIXELRONIN_H
#include <stdint.h>

/* Memory-mapped cartridge bus. Host-side SDK tests can supply a register bank. */
#ifndef PR_MMIO8
#define PR_MMIO8(address) (*(volatile uint8_t *)(address))
#endif
#ifndef PR_MMIO16
#define PR_MMIO16(address) (*(volatile uint16_t *)(address))
#endif

#define PR_WIDTH 320
#define PR_HEIGHT 224
#define PR_UP 1u
#define PR_DOWN 2u
#define PR_LEFT 4u
#define PR_RIGHT 8u
#define PR_A 16u
#define PR_B 32u
#define PR_C 64u
#define PR_D 128u
#define PR_START 256u
#define PR_FLIP_X 1u
#define PR_FLIP_Y 2u
#define PR_SFX_START 0x20u
#define PR_SFX_POINT 0x21u
#define PR_SFX_HIT 0x22u
#define PR_MUSIC_START 0x30u
#define PR_MUSIC_STOP 0x31u

typedef struct { int16_t x, y, w, h; } PrBox;
typedef struct { uint16_t held, pressed, released; } PrInput;
typedef struct { uint16_t first, count, period; } PrAnimation;
typedef struct { uint16_t next, last; } PrSpritePool;

void pr_init(void);
uint16_t pr_vblank(void);
PrInput pr_input(void);
void pr_sound(uint8_t command);
/* Include generated pr_audio.h for PR_SONG_* and PR_EFFECT_* constants. */
static inline void pr_audio_command(uint8_t command) {
    volatile uint8_t *latch = &PR_MMIO8(0x320000);
    uint8_t previous = *latch;
    *latch = command;
    /* The library driver toggles its reply for each queued command, including repeats. */
    for (uint16_t wait = 0; wait < 1024 && *latch == previous; ++wait) { }
}
static inline void pr_song_play(uint8_t song) { pr_audio_command(song); }
static inline void pr_song_stop(void) { pr_audio_command(PR_MUSIC_STOP); }
static inline void pr_effect_play(uint8_t effect) { pr_audio_command(effect); }
static inline void pr_effects_stop(void) { pr_audio_command(0x32); }
void pr_background(uint16_t color);
void pr_palette(uint16_t bank, const uint16_t colors[16]);
void pr_fix_clear(void);
void pr_fix(uint16_t x, uint16_t y, uint16_t tile, uint16_t palette);
void pr_text(uint16_t x, uint16_t y, const char *text, uint16_t palette);
void pr_number(uint16_t x, uint16_t y, uint16_t value, uint16_t digits, uint16_t palette);
void pr_strip(uint16_t column, int16_t x, int16_t y, uint16_t first_tile,
              uint16_t rows, uint16_t stride, uint16_t palette, uint16_t flip);
void pr_sprite(uint16_t column, int16_t x, int16_t y, uint16_t tile, uint16_t palette, uint16_t flip);
void pr_move(uint16_t column, int16_t x, int16_t y, uint16_t rows);
void pr_hide(uint16_t column);

/* Named resources are declared by the generated pr_sprites.h. Frames are zero-based in C. */
typedef struct {
    uint16_t columns, rows, stride, count, fps, loop, palette;
    const uint16_t *colors, *first_tiles;
} PrGraphic;

static inline void pr_graphic_palette(const PrGraphic *clip) {
    if (clip && clip->colors) pr_palette(clip->palette, clip->colors);
}
static inline uint16_t pr_graphic_frame(const PrGraphic *clip, uint16_t vblanks) {
    if (!clip || !clip->count) return 0;
    /* One video frame lasts 405504 / 24000000 seconds. */
    uint32_t frame = (uint32_t)vblanks * clip->fps * 264u / 15625u;
    return clip->loop ? (uint16_t)(frame % clip->count) :
        (frame < clip->count ? (uint16_t)frame : (uint16_t)(clip->count - 1));
}
static inline void pr_graphic_draw(const PrGraphic *clip, uint16_t frame,
                                   uint16_t column, int16_t x, int16_t y) {
    if (!clip || frame >= clip->count || !column || column > 381 ||
        clip->columns > 382u - column) return;
    for (uint16_t i = 0; i < clip->columns; ++i)
        pr_strip(column + i, x + 16*i, y, clip->first_tiles[frame] + i,
                 clip->rows, clip->stride, clip->palette, 0);
}
static inline void pr_graphic_move(const PrGraphic *clip, uint16_t column, int16_t x, int16_t y) {
    if (!clip || !column || column > 381 || clip->columns > 382u - column) return;
    for (uint16_t i = 0; i < clip->columns; ++i) pr_move(column + i, x + 16*i, y, clip->rows);
}
static inline void pr_graphic_hide(const PrGraphic *clip, uint16_t column) {
    if (!clip || !column || column > 381 || clip->columns > 382u - column) return;
    for (uint16_t i = 0; i < clip->columns; ++i) pr_hide(column + i);
}
/* Draw a screen-wide background once, reserving 21 consecutive columns. This wraps it horizontally. */
static inline void pr_background_scroll_x(const PrGraphic *layer, uint16_t column,
                                          int16_t camera_x, int16_t y) {
    if (!layer || layer->columns != PR_WIDTH/16 || !column || column > 381 - PR_WIDTH/16) return;
    int16_t offset = camera_x % PR_WIDTH;
    if (offset < 0) offset += PR_WIDTH;
    int16_t x = -offset;
    for (uint16_t i = 0; i < layer->columns; ++i, x += 16)
        pr_move(column + i, x < 0 ? x + PR_WIDTH : x, y, layer->rows);
    uint16_t seam = column + layer->columns;
    if (offset & 15)
        pr_strip(seam, -(offset & 15), y, layer->first_tiles[0] + offset / 16,
                 layer->rows, layer->stride, layer->palette, 0);
    else pr_hide(seam);
}
/* Draw once, then set SCB2 shrinking and chain the remaining columns to the first. */
static inline void pr_graphic_zoom(const PrGraphic *clip, uint16_t column,
                                   uint16_t horizontal, uint16_t vertical) {
    if (!clip || !column || column > 381 || clip->columns > 382u - column ||
        horizontal > 15 || vertical > 255) return;
    volatile uint16_t *address = &PR_MMIO16(0x3c0000);
    volatile uint16_t *data = &PR_MMIO16(0x3c0002);
    for (uint16_t i = 0; i < clip->columns; ++i) {
        *address = 0x8000 + column + i;
        *data = (horizontal << 8) | vertical;
        if (i) { *address = 0x8200 + column + i; *data = 0x0040; }
    }
}
uint16_t pr_alloc(PrSpritePool *pool);
uint16_t pr_animate(PrAnimation animation, uint16_t tick);
uint16_t pr_random(uint16_t *seed);
uint16_t pr_score_add(uint16_t score, uint16_t increment);
uint16_t pr_overlap(PrBox a, PrBox b);
PrInput pr_input_edges(uint16_t before, uint16_t held);
/* ENTER once, then use the elapsed VBlank count for a short transition or animation.
   Unsigned subtraction preserves elapsed time when the 16-bit clock wraps. */
typedef struct { uint16_t id, entered_at; } PrScene;
static inline void pr_scene_enter(PrScene *scene, uint16_t id, uint16_t tick) {
    scene->id = id;
    scene->entered_at = tick;
}
static inline uint16_t pr_scene_age(const PrScene *scene, uint16_t tick) {
    return (uint16_t)(tick - scene->entered_at);
}
#endif
