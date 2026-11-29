/* Independent observations of the standard board from a real 68000 program. */
#include "pixelronin.h"
#define BYTE(p) (*(volatile uint8_t *)(p))
#define WORD(p) (*(volatile uint16_t *)(p))
volatile uint16_t bus_observations[15];
static volatile uint16_t storage;

int main(void) {
    pr_init();
    storage = 0x1234;
    volatile uint8_t *ram = (volatile uint8_t *)&storage;
    bus_observations[0] = ram[0];
    bus_observations[1] = ram[1];
    BYTE((uintptr_t)ram + 0x10000u) = 0xa7;
    bus_observations[2] = storage;
    bus_observations[3] = WORD(0x000100);
    bus_observations[4] = WORD(0x000108);
    bus_observations[5] = WORD(0x200100);
    bus_observations[6] = WORD(0x000122);

    /* Both banks and the mirror use hardware word addressing. */
    BYTE(0x3a001f) = 0;
    WORD(0x400042) = 0x1234;
    bus_observations[7] = WORD(0x402042);
    bus_observations[8] = BYTE(0x400042);
    bus_observations[9] = BYTE(0x400043);
    BYTE(0x400042) = 0xab;
    bus_observations[10] = WORD(0x400042);
    BYTE(0x400043) = 0xcd;
    bus_observations[11] = WORD(0x400042);
    BYTE(0x3a000f) = 0;
    WORD(0x400042) = 0x4bcd;
    bus_observations[12] = WORD(0x400042);
    BYTE(0x3a001f) = 0;
    bus_observations[13] = WORD(0x400042);
    bus_observations[14] = 0xcafe;
    for (;;) pr_vblank();
}
