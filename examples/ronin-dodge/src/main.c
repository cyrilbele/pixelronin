/* Ronin Dodge. The same 68000 program drives cartridges, macOS and the web. */
#include "pixelronin.h"

/* The spritesheet is 20 tiles wide. Its first 14 rows form the mountain pass. */
enum { ATLAS_WIDTH = 20, HERO = 280, STAR = 284, SEAL = 286, ITEMS = 10 };
enum { TITLE, PLAYING, FALLEN };
typedef struct { int16_t x, y; uint16_t speed, type, active; } Item;

/* These symbols are also useful when watching a replay in MAME's debugger. */
volatile uint16_t game_scene, game_score, game_best, game_tick;
volatile int16_t game_x, game_y;
static uint16_t random_seed, wave;
static Item items[ITEMS];

static void hero(uint16_t tick) {
    uint16_t tile = HERO + ((tick >> 3) & 1) * 2;
    pr_strip(24, game_x, game_y, tile, 2, ATLAS_WIDTH, 1, 0);
    pr_strip(25, game_x + 16, game_y, tile + 1, 2, ATLAS_WIDTH, 1, 0);
}
static void hide_items(void) {
    for (uint16_t n = 0; n < ITEMS; ++n) { items[n].active = 0; pr_hide(32+n); }
}
static void hud(void) {
    pr_text(2, 1, "SCORE", 2); pr_number(8, 1, game_score, 5, 2);
    pr_text(25, 1, "BEST", 2); pr_number(30, 1, game_best, 5, 2);
}
static void start_game(void) {
    pr_fix_clear(); hide_items(); game_scene = PLAYING; game_score = 0; game_tick = 0;
    game_x = 144; game_y = 170; wave = 0; random_seed = 0x4157;
    hud(); hero(0); pr_sound(PR_SFX_START);
}
static void game_over(void) {
    game_scene = FALLEN; if (game_score > game_best) game_best = game_score;
    hud();
    for (uint16_t y = 10; y < 19; ++y)
        for (uint16_t x = 7; x < 33; ++x) pr_fix(x, y, 127, 2);
    pr_text(14, 11, "RONIN FALLEN", 2);
    pr_text(12, 14, "SCORE", 2); pr_number(21, 14, game_score, 5, 2);
    pr_text(11, 17, "PRESS A TO RESTART", 2);
    pr_sound(PR_SFX_HIT);
}
static void spawn(void) {
    for (uint16_t n = 0; n < ITEMS; ++n) {
        if (items[n].active) continue;
        Item *it = &items[n];
        it->x = wave % 4 == 0 ? game_x + 8 : 14 + pr_random(&random_seed) % 278;
        it->y = -16; it->type = wave % 4 == 2 ? SEAL : STAR;
        it->speed = 2 + (wave / 12 > 3 ? 3 : wave / 12); it->active = 1;
        ++wave; return;
    }
}
static void update(PrInput pad) {
    ++game_tick;
    if ((pad.held & PR_LEFT) && game_x > 6) game_x -= 3;
    if ((pad.held & PR_RIGHT) && game_x < 280) game_x += 3;
    if ((pad.held & PR_UP) && game_y > 108) game_y -= 2;
    if ((pad.held & PR_DOWN) && game_y < 190) game_y += 2;
    if (game_tick % 29 == 1) spawn();
    PrBox hitbox = {game_x+8, game_y+6, 15, 21};
    for (uint16_t n = 0; n < ITEMS; ++n) {
        Item *it = &items[n]; if (!it->active) continue;
        it->y += it->speed;
        PrBox box = {it->x+3, it->y+3, 10, 10};
        if (it->y > PR_HEIGHT || pr_overlap(box,hitbox)) {
            if (it->y <= PR_HEIGHT && it->type == STAR) {game_over(); return;}
            if (it->type == SEAL && it->y <= PR_HEIGHT) {
                game_score = pr_score_add(game_score,25); pr_sound(PR_SFX_POINT);
            } else if (it->type == STAR) game_score = pr_score_add(game_score,5);
            it->active = 0; pr_hide(32+n); continue;
        }
        uint16_t tile = it->type == STAR ? pr_animate((PrAnimation){STAR,2,5},game_tick) : SEAL;
        pr_sprite(32+n,it->x,it->y,tile,1,0);
    }
    if (game_tick % 12 == 0) game_score = pr_score_add(game_score,1);
    pr_number(8,1,game_score,5,2); hero(game_tick);
}
int main(void) {
    pr_init();
    for (uint16_t col = 0; col < 20; ++col)
        pr_strip(1+col,col*16,0,col,14,ATLAS_WIDTH,1,0);
    for (uint16_t y = 0; y < 28; ++y)
        for (uint16_t x = 0; x < 40; ++x) pr_fix(x,y,160+y*40+x,2);
    game_x = 227; game_y = 146; game_scene = TITLE;
    for (;;) {
        uint16_t tick = pr_vblank(); PrInput pad = pr_input();
        if (game_scene == PLAYING) update(pad);
        else if (pad.pressed & (PR_A | PR_START)) start_game();
        else if (game_scene == TITLE) hero(tick);
    }
}
