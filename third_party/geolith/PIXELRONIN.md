# PixelRonin's Geolith adaptation

The cartridge core comes from commit `138ce218fd8ce43c39473f6495a0b4c0a6b61b6e`. The kit and source distribution include C sources, individual author notices, the open-source zoom ROM and replacement BIOS source. [Geolith revision](https://github.com/libretro/geolith-libretro/tree/138ce218fd8ce43c39473f6495a0b4c0a6b61b6e)

PixelRonin builds the modules listed in `crates/wasm/build.rs`. The wrapper in `crates/wasm/native/board.c` connects validated in-memory P/C/S/M/V regions, active-low inputs, stereo PCM output and the framebuffer. Each power-on creates a fresh WASM instance. The module runs independently of the file loader, libretro frontend and host system services.

Local changes cover in-memory initialization, a deterministic calendar, the unused bus-fault path for this board's 68000, ROM read bounds, watchdog counters, 68000 cycles outside STOP and sprite columns before hardware clipping. Video and audio use the emulated processors. MAME receives the same exported ROM bytes.

The 68000 probe in `tests/fixtures/memory.c` compares ROM, RAM, mirrors and the two palette banks against MAME. An 8-bit palette write repeats the byte on both lanes and updates the color converter with the full word. A program bank selection on the fixed-P1 profile leaves the board state intact and reports the address and instruction PC to the CLI.

Geolith uses BSD-3-Clause. Musashi files carry Karl Stenerud's MIT notice, the Z80 engine carries its MIT notice, and YMFM carries BSD-3-Clause notices from Aaron Giles and Rupert Carmichael.
