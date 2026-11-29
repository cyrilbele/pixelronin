# PixelRonin SDK and Studio components and licenses

The macOS kit, standalone player and demo ROMs use the components below. The distribution's `licenses` directory contains the authors' original notices. The HTML player also offers an offline download of the notices and BIOS source. WDoc preserves users' C and PNG files as supplied.

| Component | Role | License and provenance |
|---|---|---|
| Geolith revision `138ce218` | MVS emulation in the WASM module | BSD-3-Clause. Musashi 4.60 and the Z80 carry their own MIT notices. YMFM uses BSD-3-Clause. [Source](https://github.com/libretro/geolith-libretro/tree/138ce218fd8ce43c39473f6495a0b4c0a6b61b6e) |
| ngdevkit revision `6962480` | Replacement AES/MVS BIOS, zoom ROM, startup and linker script | LGPL-3.0-or-later. The distribution includes the licenses, complete source for this revision and objects for relinking. [Source](https://github.com/dciabrin/ngdevkit/tree/6962480b4aaab53c85235a383ff6ab8d59330bc1) |
| ngdevkit-toolchain revision `5479fbf` | Cross-toolchain recipe and patches | LGPL-3.0-or-later for the recipe. Individual tools retain their upstream licenses. [Recipe](https://github.com/dciabrin/ngdevkit-toolchain/tree/5479fbf10bfb214e1476412c62013244447a9f18) |
| GCC 15.3.0 and binutils 2.44 | C compiler, assembler, linker and inspection tools | GPL-3.0-or-later for the executables. The GCC Runtime Library Exception 3.1 applies to the libgcc files that carry it. [GCC](https://gcc.gnu.org/onlinedocs/libstdc++/manual/license.html) and [binutils](https://sourceware.org/binutils/) |
| SDCC 4.4.0, SDAS and SDLD | Z80 assembly and linking | GPL-3.0-or-later for the SDAS/SDLD tools used here. The source kit includes the complete SDCC distribution sources. [SDCC](https://sourceforge.net/projects/sdcc/files/sdcc/4.4.0/) |
| gettext 1.0, GMP 6.3.0, MPC 1.3.1, MPFR 4.2.2, isl 0.27 and zstd 1.5.7 | Mac compiler runtime libraries | Upstream notices and Homebrew recipes are in the toolchain sources. libintl uses the LGPL, GMP uses LGPL-3.0-or-later or GPL-2.0-or-later, MPC and MPFR use LGPL-3.0-or-later, isl uses MIT, and zstd uses BSD-3-Clause or GPLv2. [gettext](https://www.gnu.org/software/gettext/), [GMP](https://gmplib.org/), [MPC](https://www.multiprecision.org/mpc/), [MPFR](https://www.mpfr.org/), [isl](https://libisl.sourceforge.io/) and [zstd](https://github.com/facebook/zstd) |
| Wasmtime 36.0.23 and Cranelift | Native execution of the WASM kernel | Apache-2.0 WITH LLVM-exception. [Wasmtime](https://github.com/bytecodealliance/wasmtime) |
| Rust-SDL2 0.38.1 and SDL 2.26.4 | Window, audio and input | MIT for the bindings and zlib for SDL. The macOS CLI links SDL statically. [Rust-SDL2](https://github.com/Rust-SDL2/rust-sdl2) and [SDL](https://github.com/libsdl-org/SDL) |
| Rust standard library and Cargo dependencies | CLI and portable kernel | `Cargo.lock` pins versions. See `licenses/cargo-index.md` for shipped targets and `licenses/rust-standard` for the Rust 1.90.0 notices. [Rust](https://www.rust-lang.org/policies/licenses) |
| CodeMirror 6 and Lezer | Local source editor, C syntax and search | MIT. The editor library, pinned package versions and original notices ship with Studio. [CodeMirror](https://github.com/codemirror/dev) |
| markdown-it and its dependencies | Render the embedded user manual | markdown-it uses MIT. The full dependency notices, including entities and argparse, are in `Editor/vendor/NOTICES.md` inside the app. [markdown-it](https://github.com/markdown-it/markdown-it) |
| WDoc 0.1 | Project format and integration reference validator | WDoc uses MIT. PixelRonin implements the local project profile in Rust. [WDoc](https://github.com/wdoc-info/monorepo) |

Ronin Dodge's artwork, glyphs, C game and sound driver were created for this example. Caravan Pass adds original lantern-house animation, scenery and C code. The PixelRonin icon and brand board came from the original brief. Hashes identify the distributed game ROMs and development BIOS. MAME is the independent validation tool. The MIT-licensed ppu.toys project informed the CLI development loop and manual. [MAME](https://github.com/mamedev/mame) and [ppu.toys](https://github.com/LioraLabs/ppu.toys)

## Corresponding source and rebuilding

`PixelRonin-toolchain-sources.tar` contains upstream archives, the Homebrew recipes used, ngdevkit patches and the relocation script. `third_party/toolchain/sources.json` pins the hashes. The binary kit also contains the adapted kernel source, SDK runtime, examples and rebuild instructions. An extracted kit can compile a game offline.

Each build provides `relink.zip` with game objects and generated tables. The development guide explains how to link them against your chosen ngdevkit runtime. The MAME export ZIP includes the BIOS source and licenses.
