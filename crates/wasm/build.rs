use std::{env, path::PathBuf};
fn main() {
    if env::var("CARGO_CFG_TARGET_ARCH").as_deref() != Ok("wasm32") {
        return;
    }
    let sdk = PathBuf::from(
        env::var_os("WASI_SDK_PATH")
            .expect("Set WASI_SDK_PATH to WASI SDK 25 (see docs/guide/developpement.md)"),
    );
    let src = PathBuf::from("../../third_party/geolith/src");
    println!("cargo:rerun-if-env-changed=WASI_SDK_PATH");
    println!("cargo:rerun-if-changed={}", src.display());
    println!("cargo:rerun-if-changed=native/board.c");
    let mut b = cc::Build::new();
    b.target("wasm32-wasip1")
        .compiler(sdk.join("bin/clang"))
        .archiver(sdk.join("bin/llvm-ar"))
        .include(&src)
        .include(sdk.join("share/wasi-sysroot/include/wasm32-wasi"))
        .flag("-std=c11")
        .flag("-fno-strict-aliasing")
        .define("NDEBUG", None)
        .opt_level(3)
        .warnings(false);
    for file in [
        "geo",
        "geo_lspc",
        "geo_m68k",
        "geo_memcard",
        "geo_rtc",
        "geo_serial",
        "geo_ymfm",
        "geo_z80",
        "m68k/m68kcpu",
        "m68k/m68kops",
        "ymfm/ymfm_adpcm",
        "ymfm/ymfm_opn",
        "ymfm/ymfm_ssg",
        "z80/z80",
    ] {
        b.file(src.join(format!("{file}.c")));
    }
    b.file("native/board.c").compile("geolith");
}
