# Install the offline SDK

Extract `PixelRonin-macOS-arm64.tar.gz` into a writable directory. Double-click **PixelRonin Studio.app** to open the editor. The app contains a complete SDK and also runs when copied by itself to Applications. Keep the original kit layout to use its `bin/pixelronin` command. From the extracted directory, run the following commands to make the CLI available in your current terminal.

```sh
export PATH="$PWD/bin:$PATH"
pixelronin --version
pixelronin doctor
pixelronin docs search sprites
pixelronin studio
```

`doctor` reports the toolchain location. Compilation works offline. The standalone CLI can also search the manual and play a compiled ZIP. If your Mac has no audio output available, use `pixelronin play --mute`.

The native kit requires an Apple Silicon Mac starting with M1 and macOS 26 or later. The compiler and player run directly as arm64 programs. To build the SDK from source, read `pixelronin docs show development`.

## Use a different toolchain copy

Set `PIXELRONIN_TOOLCHAIN` to a directory with the same structure as the kit's `toolchain`. It contains `bin`, `include`, `lib` and the relocated macOS dynamic libraries. The build cache key includes the contents of the tools, libraries and headers.
