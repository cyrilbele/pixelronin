#!/bin/sh
# Run inside an extracted relink.zip. The optional second argument selects the ELF filename.
set -eu
test "$#" -ge 1 || { echo 'Usage: sh relink-game.sh /path/to/toolchain [game.elf]' >&2; exit 2; }
tools=$(cd "$1" && pwd)
elf=${2:-relinked.elf}
"$tools/bin/ld" -L"$tools/lib" --defsym rom_NGH_ID=0x0999 --defsym rom_eye_catcher_mode=2 \
    -T "$tools/lib/ngdevkit.ld" -o "$elf" "$tools/lib/ngdevkit-crt0.o" "$tools/lib/ngdevkit-crti.o" \
    obj/*.o "$tools/lib/ngdevkit-crtn.o" -lngdevkit -lgcc
"$tools/bin/objcopy" -O binary "$elf" "$elf.bin"
echo "$elf.bin"
