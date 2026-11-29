#include <stdint.h>
volatile uint8_t *unit_reg8(unsigned address);
volatile uint16_t *unit_reg16(unsigned address);
void rom_callback_VBlank(void);
#define PR_MMIO8(a) (*unit_reg8(a))
#define PR_MMIO16(a) (*unit_reg16(a))
#define PR_WAIT_INTERRUPT() rom_callback_VBlank()
