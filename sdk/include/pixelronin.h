#ifndef PIXELRONIN_H
#define PIXELRONIN_H
#include <stdint.h>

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

typedef struct { int16_t x, y, w, h; } PrBox;
typedef struct { uint16_t held, pressed, released; } PrInput;
typedef struct { uint16_t first, count, period; } PrAnimation;
typedef struct { uint16_t next, last; } PrSpritePool;

void pr_init(void);
uint16_t pr_vblank(void);
PrInput pr_input(void);
void pr_sound(uint8_t command);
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
