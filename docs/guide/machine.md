# Portable machine contract

A fresh WASM instance powers on the emulated machine with the MVS development BIOS. The module imports no functions. The CLI and browser feed it the bytes of the same cartridge ZIP and an input mask for each frame, then read pixels and audio samples. The core runs independently of the host clock, network and file system.

| ABI v1 export | Contract |
|---|---|
| `pr_abi()` | Returns 1. |
| `pr_reserve(n)`, then `pr_load()` | Reserve up to 4 MiB and return an address for writing the ZIP. Create a view of `memory.buffer` after allocation. `pr_load()` returns 0 on success. |
| `pr_error_ptr/len`, `pr_title_ptr/len`, `pr_id_ptr/len` | Address and length of a UTF-8 string in linear memory. |
| `pr_step(buttons)` | Advance one complete MVS frame. The first call produces frame 1. Create a fresh instance to power on again. |
| `pr_sound_command(command)` | Send a Studio audition command (0x20–0xDF) to the running cartridge through the emulated 68000 sound latch. |
| `pr_pixels()` | Address of the latest visible 320 × 224 RGBA framebuffer, in row order with alpha 255. |
| `pr_audio()`, `pr_stat(1)` | Address of interleaved stereo i16 samples and number of sample pairs for the last frame. Nominal sample rate is 55,556 Hz. |
| `pr_ram(offset)` | Read a work RAM byte at offset 0 through 65,535 from 0x100000. |
| `pr_stat(k)` | 0 frame, 1 audio pairs, 2 peak columns on a scanline, 3 y coordinate of that peak, 4 cycles in the 68000 slice, 5 cycles outside STOP, 6 cumulative watchdog resets, 7 end-of-frame program counter, 8 enabled columns, 9 palettes in the selected bank containing at least one nonzero word. |

Indices 10 through 12 of `pr_stat(k)` hold the count of unsupported program bank selections in the fixed-P1 profile, the address of the first access and the corresponding instruction's program counter. All three start at zero.

The 24 MHz crystal yields 405,504 periods per frame or about 59.1856 frames per second. Players pace emulation against wall time. A replay maps increasing frame numbers to 9-bit input masks. Each mask persists until the next event. Bits 0 through 8 represent Up, Down, Left, Right, A, B, C, D and Start. Native recordings include the cartridge ZIP's SHA-256. Fixtures that omit the hash can compare two builds.

RAM and VRAM values come from the core. Scanlines 0 through 223 are relative to the visible output. Cycles outside STOP include busy waits and startup. They do not directly measure time in an individual C function.
