# macOS arm64 toolchain sources

`recipe.tar.gz` contains ngdevkit-toolchain revision `5479fbf10bfb214e1476412c62013244447a9f18` with its patches. The Homebrew formulas for the bottles and six local libraries are under `recipes/`. The SDK's companion archive carries the source archives pinned in `sources.json`.

To rebuild the tools, extract `recipe.tar.gz`, install the build dependencies listed in the two ngdevkit formulas and run GNU Make inside the extracted repository. Supply the absolute path to the source package's `archives` directory.

```sh
gmake install-ngbinutils install-nggcc install-ngsdcc \
  prefix="$PWD/out" LOCAL_PACKAGE_DIR="/path/to/archives"
```

The recipe uses newlib 4.0.0 headers to build libgcc. To rebuild ngdevkit, see the macOS README in `ngdevkit-source.tar.gz` and its formula. `relocate-toolchain.py` selects the required executables and libraries, replaces Homebrew Mach-O references with relative paths and applies a local ad hoc signature. The shipped profile compiles freestanding C programs.

For a development environment from verified bottles, run `python3 scripts/bootstrap-macos.py` at the repository root. The embedded `development` guide lists the remaining build dependencies.

This release uses gettext 1.0, GMP 6.3.0, isl 0.27, MPC 1.3.1, MPFR 4.2.2 and zstd 1.5.7 (Homebrew revision 1). The extracted kit can compile games independently of Homebrew.

Bootstrap defaults to the six relocated dynamic libraries in `host-libs-macos-arm64.tar.gz`. The `host-libs.json` manifest pins the archive and individual dylib hashes. The companion package contains their recipes and sources. This path uses the bundled libraries independently of the developer's installed copies.

## Verify tools from source

On an Apple Silicon Mac with Command Line Tools, pass the extracted kit and companion archive to the following script. It rebuilds `as`, `ld`, `nm`, `objcopy` and `size` in a temporary directory, substitutes them in a copy of the kit and compares a newly compiled demo ZIP with the shipped one.

```sh
python3 scripts/check-toolchain-sources.py --kit dist/PixelRonin-macOS-arm64 \
  --sources dist/PixelRonin-toolchain-sources.tar --output .work/binutils.json
```

`--full` also rebuilds the GCC driver, C compiler `cc1`, Z80 assembler and linker. It uses local GMP, MPFR, MPC and isl development libraries and the Boost headers required to configure SDCC. `--brew-prefix` selects the library prefix. `--boost-include` points to the directory containing `boost/`. The tested kit supplies the 68000 startup objects and target libraries. The full check builds a cartridge with all nine reconstructed executables.

```sh
python3 scripts/check-toolchain-sources.py --full --kit dist/PixelRonin-macOS-arm64 \
  --sources dist/PixelRonin-toolchain-sources.tar --boost-include /path/to/include \
  --output .work/cross-tools.json
```
