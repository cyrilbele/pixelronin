# Export a Neo Geo cartridge

The `mvs-linear-v1` profile describes an unencrypted homebrew cartridge with a linear program ROM. Local builds share development ID `0x0999`. Commercial releases require their own assigned ID.

| ROM in the ZIP | Size | Contents and byte order |
|---|---:|---|
| `pr-p1.p1` | 1 MiB | 68000 program at 0x000000–0x0FFFFF. Each 16-bit word from the big-endian ELF is byte-swapped for P1. Padding is 0xFF. |
| `pr-c1.c1`, `pr-c2.c2` | 512 KiB each | Bitplanes 0/1 and 2/3 of 16 × 16 tiles. C1 supplies even graphics-bus addresses, C2 odd addresses. Padding is 0x00. |
| `pr-s1.s1` | 128 KiB | 8 × 8 FIX tiles with two pixels per byte and transparent padding. |
| `pr-m1.m1` | 128 KiB | Z80 program. The supplied driver fits in the fixed 0x0000–0x7FFF window. Padding is 0xFF. |
| `pr-v1.v1` | 512 KiB | Shared ADPCM-A and ADPCM-B sample ROM. The audio library packs edited WAVs here. The stock SSG-only demo uses a zero-filled V1. |

P1 begins with the 68000 vector table. `NEO-GEO` starts at 0x100 and the `USER` entry is at 0x122. The program and its initialized data must fit in the first MiB. `cartridge.json` records the profile version and SHA-256 of each chip.

The profile has one fixed P1 chip. A write to a bank selector at 0x2FFFF0–0x2FFFFF is outside this profile. `pixelronin check --hardware` identifies the instruction. To set both halves of a palette entry independently, build the 16-bit word and write it in one operation. A byte write on this bus duplicates the value in both halves.

```sh
pixelronin export --target mvs-linear-v1 --out chips.zip
pixelronin export --target neosd --out ronin.neo
pixelronin export --target mame --out verification.zip
```

NeoSD v1 starts with a 4,096-byte header, followed by P, S, M, V1 and interleaved C data. V2 has size zero. Use a flashcart model intended for your AES or MVS and follow its manufacturer's instructions. Copy the `.neo` file and record the SHA-256 printed by the CLI. See `pixelronin docs show validation` for the tested configurations.
