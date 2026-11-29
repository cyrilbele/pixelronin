# Interpret validation results

`pixelronin check --hardware` verifies the cartridge profile and runs the game in the emulation core. MVS counters use a 24 MHz master clock and 405,504 master cycles per frame, or about 59.1856 frames per second. CPU usage counts 68000 cycles spent outside STOP. Stack usage and electrical timing on a console require physical measurements.

The build's `report.json` lists the useful P1 program size, static RAM linked by GCC, palette colors and packed tiles. `check` reports the busiest scanline, peak column count and watchdog resets over the replay. The hardware allows up to 96 sprite columns per scanline and 381 across the scene. Exceeding the scanline limit may hide sprites.

During the 430-frame demo replay, the score reaches 50 and reads 2 after a restart. The Mac and browser players match all six reference frames. MAME 0.289 matches RAM values on its AES and MVS machines at seven checkpoints. The NeoSD export also matches ngdevkit's converter byte for byte.

## Physical hardware

| Target | Status |
|---|---|
| AES console and flashcart | NOT TESTED |
| MVS console and flashcart | NOT TESTED |

The physical test procedure is in `pixelronin docs show mame`. The release validation report identifies the exact builds, replays and comparisons exercised.

An `unsupported_bank_select` diagnostic means that the 68000 wrote to a program bank selector on a fixed-P1 cartridge. The JSON includes the first affected frame, the instruction's program counter and the selector address. This error and a watchdog reset both return exit code 3.

The JSON identifies the frame and y coordinate with the most sprite columns before clipping to 96. It also reports enabled SCB3 columns, including chained columns, and palettes in the active bank with at least one nonzero word. An all-zero black palette does not increment that counter. `max_cpu_frame` identifies the peak number of cycles outside STOP. `end_pc_at_max_cpu` gives the program counter at the end of that frame. The measured interval and replay determine the peaks.

Inside a project, `build_resources` includes the program size, static RAM bytes from linker symbols and both atlas reports. With a standalone ZIP this field is `null`. Both inputs expose all six physical chip sizes.
