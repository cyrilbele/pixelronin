# PixelRonin SDK development brief

Build PixelRonin, an SDK for creating new Neo Geo games with AI assistance. Its tagline is **New games. Legendary hardware.** Read TASKS.md, ARCHITECTURE.md and branding/BRAND.md before implementation. Work in testable increments, keep the checklist current, and record decisions and the hardware actually tested.

## Delivery objective

A user can create a project, edit an original C game, compile it, play it in native macOS and browser WASM players, and export native P/C/S/M/V ROM chips for a documented cartridge profile. The same build must run in an independent emulator. Validation on a physical AES or MVS is a separate milestone that requires a real console.

## Constraints

- Use stable Rust and a Cargo workspace. Keep the portable core independent of host OS and browser APIs. Target native Apple Silicon Macs starting with M1 and `wasm32-unknown-unknown` for browsers. Keep Linux and Windows ports possible for a later release.
- Compile C games with an existing 68000 toolchain and use Z80 for audio as needed. Exclude Rust/Lua transpilers from the MVP. Expose the console's actual limits in the SDK.
- Use WDoc for project storage. Inspect the existing WDoc implementation, API, licenses, data model and tests before integrating. If it is inaccessible, record the blocker and identify any temporary adapter explicitly. Verify integration against the real format.
- Use original assets. Distribute only ROMs and BIOS files you have the right to redistribute. Audit dependency, asset, emulator and toolchain licenses and supply THIRD_PARTY_NOTICES. An independent replacement BIOS or a lawful local import may be needed. Identify which BIOS each supported game requires.
- Put the CLI first and provide a minimal playable web interface. Keep MCP optional. Prioritize the edit–build–play loop over a community platform.
- Select and document a proven compilation backend for the browser workflow. Options include local compilation via Connect, an isolated service or a working WASM toolchain. Verify m68k GCC on WASM before offering it. The browser must play a build and export its package. Document the requirements for compilation.
- Use English throughout the product and its documentation.

## Implementation and verification

1. Inspect the repository, WDoc and existing components. Record the emulator, toolchain, ROM format and web compilation choices in an ADR. Build a minimal test ROM before investing in the studio.
2. Complete P0 tasks in dependency order. Include tests, documentation, reproducible commands and a coherent commit when authorized. Document failures and identify any tests that use mocks.
3. Use original deterministic fixtures. Compare output with MAME or another independent oracle. Measure timing and resource use and label estimates explicitly.
4. Deliver a quickstart, a complete example, the available builds, a test report and the remaining limitations.

## Demonstration

Exercise `pixelronin new demo --template ronin-dodge`, `pixelronin build`, `pixelronin play`, `pixelronin render --frame 120`, `pixelronin check --hardware` and `pixelronin export --target <profile>`. Open the same build in the web player. Verify the package in MAME and, when available, on a compatible flashcart and console. Record **NOT TESTED** for unavailable hardware.
