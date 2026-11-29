# Find licenses and corresponding source

`THIRD_PARTY_NOTICES.md` inventories the distributed components. In the extracted kit, open `licenses/cargo-index.md` for Rust package versions and associated license texts. The distribution also includes the Geolith core code, replacement ngdevkit BIOS images and their source archive.

The HTML player's **Licenses and BIOS source** link works offline. The MAME export includes the license texts and sources for the open-source BIOS used with its AES and MVS configurations.

The companion `PixelRonin-toolchain-sources.tar` contains the sources for the m68k compiler, Z80 tools and their libraries, together with build and relocation recipes. The demo uses original C code, graphics and sound effects.

To replace the ngdevkit runtime when linking a project, use the objects in the build's `relink.zip`. See `pixelronin docs show development` for the commands.
