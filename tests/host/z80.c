/* Runs only the sound-driver unit under test. ROM, RAM, YM timer and command
 * ports are fixtures. */
#include "z80.h"
#include <assert.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>

static uint8_t memory[65536], hit[65536], selected[2], command, reply;
static unsigned writes[2][256], seen_volume, timer;
static uint8_t read_byte(void *ctx, uint16_t addr) {
  (void)ctx;
  return memory[addr];
}
static void write_byte(void *ctx, uint16_t addr, uint8_t val) {
  (void)ctx;
  assert(addr >= 0xf800);
  memory[addr] = val;
}
static uint8_t port_in(z80 *cpu, uint16_t port) {
  (void)cpu;
  return (port & 255) == 0 ? command : (port & 255) == 4 ? timer : 0;
}
static void port_out(z80 *cpu, uint16_t port, uint8_t value) {
  (void)cpu;
  switch (port & 255) {
  case 4:
  case 6:
    selected[((port & 255) - 4) / 2] = value;
    break;
  case 5:
  case 7: {
    unsigned bus = ((port & 255) - 5) / 2, reg = selected[bus];
    writes[bus][reg]++;
    if (!bus && reg == 8 && value)
      seen_volume++;
    break;
  }
  case 12:
    reply = value;
    break;
  }
}
static void step(z80 *cpu, unsigned count) {
  while (count--) {
    if (!cpu->halted)
      hit[cpu->pc] = 1;
    z80_step(cpu);
  }
}
static void send(z80 *cpu, uint8_t request) {
  command = request;
  z80_pulse_nmi(cpu);
  step(cpu, 10000);
}
int main(int argc, char **argv) {
  assert(argc == 4);
  FILE *rom = fopen(argv[1], "rb");
  assert(rom && fread(memory, 1, 32768, rom) > 0);
  fclose(rom);
  z80 cpu;
  z80_init(&cpu);
  cpu.read_byte = read_byte;
  cpu.write_byte = write_byte;
  cpu.port_in = port_in;
  cpu.port_out = port_out;
  step(&cpu, 8000);
  int library = !strcmp(argv[3], "library-driver"),
      simple = !strcmp(argv[3], "driver");
  if (library) {
    send(&cpu, 64);
    assert(memory[0xf806] == 64);
    send(&cpu, 128);
    assert(memory[0xf80e] == 128);
    uint8_t first_ack = reply;
    send(&cpu, 129);
    assert(memory[0xf80e] == 128 && reply != first_ack);
    send(&cpu, 128);
    assert(memory[0xf80e] == 128);
    timer = 2;
    step(&cpu, 35000);
    assert(writes[0][0x28] && writes[1][0x18]);
    send(&cpu, 0x31);
    assert(memory[0xf806] == 0);
    send(&cpu, 0x32);
    assert(memory[0xf80e] == 0);
    send(&cpu, 0x30);
    send(&cpu, 0x20);
    send(&cpu, 223);
  } else {
    timer = 2;
    if (!simple) {
      send(&cpu, 0x30);
      step(&cpu, 20000);
      assert(writes[0][9] && writes[0][10]);
    }
    send(&cpu, 0x20);
    send(&cpu, 0x21);
    send(&cpu, 0x22);
    assert(seen_volume >= 3 && writes[0][0] >= 3 && writes[0][1] >= 3);
    send(&cpu, 0x31);
    if (!simple)
      assert(memory[0xf801] == 0);
  }
  send(&cpu, 0xe1);
  send(&cpu, 1);
  assert(reply == 1 && cpu.pc == (library ? 0xf8a0 : 0xf810));
  send(&cpu, 3);
  assert(reply == 3 && cpu.pc < 0x8000);
  FILE *out = fopen(argv[2], "wb");
  assert(out && fwrite(hit, 1, sizeof(hit), out) == sizeof(hit));
  fclose(out);
  return 0;
}
