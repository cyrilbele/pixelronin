#include "pixelronin.h"

uint16_t pr_overlap(PrBox a, PrBox b) {
    return a.w > 0 && a.h > 0 && b.w > 0 && b.h > 0 &&
        a.x < (int32_t)b.x + b.w && b.x < (int32_t)a.x + a.w &&
        a.y < (int32_t)b.y + b.h && b.y < (int32_t)a.y + a.h;
}

uint16_t pr_score_add(uint16_t score, uint16_t increment) {
    return (uint32_t)score + increment > 65535 ? 65535 : (uint16_t)(score + increment);
}

uint16_t pr_random(uint16_t *seed) {
    uint16_t x = *seed ? *seed : 1;
    x ^= (uint16_t)(x << 7);
    x ^= x >> 9;
    x ^= (uint16_t)(x << 8);
    return *seed = x;
}

uint16_t pr_alloc(PrSpritePool *pool) {
    if (!pool || !pool->next || pool->next > pool->last || pool->next > 381) return 0;
    return pool->next++;
}

uint16_t pr_animate(PrAnimation a, uint16_t tick) {
    if (!a.period || !a.count) return a.first;
    return a.first + (tick / a.period) % a.count;
}

PrInput pr_input_edges(uint16_t before, uint16_t held) {
    PrInput result = {held, held & (uint16_t)~before, before & (uint16_t)~held};
    return result;
}
