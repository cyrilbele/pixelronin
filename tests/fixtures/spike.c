/* Original cartridge smoke test. The joystick moves one patterned sprite. */
#include <stdint.h>
#define BYTE(address) (*(volatile uint8_t *)(address))
#define WORD(address) (*(volatile uint16_t *)(address))

volatile uint16_t spike_vblanks;
volatile int16_t spike_x = 120;

void rom_callback_VBlank(void) { ++spike_vblanks; }

static void video_word(uint16_t address, uint16_t value) {
    WORD(0x3c0000) = address;
    WORD(0x3c0002) = value;
}

int main(void) {
    WORD(0x3c0004) = 1;
    WORD(0x401ffe) = 0x0123;
    WORD(0x400022) = 0x7f84;
    video_word(0x40, 1);
    video_word(0x41, 0x0100);
    video_word(0x8001, 0x0fff);
    video_word(0x8201, ((496-90) << 7) | 1);
    for (;;) {
        uint16_t old = spike_vblanks;
        while (old == spike_vblanks) __asm__ volatile ("stop #0x2000");
        const uint8_t pad = (uint8_t)~BYTE(0x300000);
        if ((pad & 4) && spike_x > 0) --spike_x;
        if ((pad & 8) && spike_x < 304) ++spike_x;
        video_word(0x8401, (uint16_t)spike_x << 7);
    }
}
