# Verify a build in MAME

The MAME export includes your game ROMs, the `hash/neogeo.xml` software list and the ngdevkit replacement BIOS for AES and MVS. The six game chips come directly from the ZIP used by PixelRonin. Install MAME separately for an independent check.

```sh
pixelronin export --target mame --out verification.zip
unzip verification.zip -d verification
cd verification
mame aes demo -rompath roms -hashpath hash
mame neogeo demo -bios euro -rompath roms -hashpath hash
```

These commands assume `pixelronin new demo`. For another project, substitute the ID from `pixelronin inspect`. The software list gives the CRC, SHA-1, size and load flag of every chip. MAME checks the replacement BIOS against the hashes in its catalog, so a BIOS checksum warning is expected. Investigate any error on a `pr-*` game chip.

## Test a physical AES or MVS

Record the SDK version, `.neo` SHA-256, console revision, and flashcart model and firmware. With the console off, install the cartridge according to the manufacturer's instructions. Power on and check cold boot, the edges of the display, directional input, button A, the start sound, collision, scoring and restart. Repeat from a second cold boot. Keep a photo or capture, the date and a result for each step. The kit records its own physical tests as **NOT TESTED**.
