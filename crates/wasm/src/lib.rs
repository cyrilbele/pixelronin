//! A fresh WebAssembly instance represents a power-on. Its exports never reach the host OS.
#![cfg(any(target_arch = "wasm32", test))]
use pixelronin_core::{archive, Cartridge, CHIPS, PACKAGE_LIMIT};
use std::cell::RefCell;

extern "C" {
    fn pr_geo_init(
        b: *mut u8,
        bs: usize,
        zoom: *mut u8,
        sfix: *mut u8,
        sm1: *mut u8,
        p: *mut u8,
        c: *mut u8,
        s: *mut u8,
        m: *mut u8,
        v: *mut u8,
    );
    fn pr_geo_step(buttons: u32);
    fn pr_geo_sound_command(command: u32);
    fn pr_geo_pixels() -> *const u32;
    fn pr_geo_audio() -> *const i16;
    fn pr_geo_stat(key: u32) -> u32;
    fn pr_geo_ram(offset: u32) -> u32;
}
#[derive(Default)]
struct Guest {
    input: Vec<u8>,
    banks: Vec<Vec<u8>>,
    error: String,
    title: String,
    id: String,
}
thread_local! {static GUEST: RefCell<Guest> = RefCell::default();}

#[no_mangle]
pub extern "C" fn pr_abi() -> u32 {
    1
}
#[no_mangle]
pub extern "C" fn pr_reserve(n: usize) -> *mut u8 {
    GUEST.with_borrow_mut(|g| {
        if n == 0 || n > PACKAGE_LIMIT || !g.banks.is_empty() {
            g.error = "Invalid package length or machine already started".into();
            return std::ptr::null_mut();
        }
        g.input.resize(n, 0);
        g.input.as_mut_ptr()
    })
}
#[no_mangle]
pub extern "C" fn pr_load() -> u32 {
    GUEST.with_borrow_mut(|g| {
        if !g.banks.is_empty() {
            g.error = "A cartridge is already loaded".into();
            return 1;
        }
        let mut cart = match Cartridge::decode(&g.input) {
            Ok(c) => c,
            Err(e) => {
                g.error = format!("{e:#}");
                return 1;
            }
        };
        let mut fw = archive::unpack(include_bytes!("../../../third_party/ngdevkit/neogeo.zip"))
            .expect("bundled nullbios ZIP");
        let mut banks: Vec<Vec<u8>> = ["sp-s2.sp1", "000-lo.lo", "sfix.sfix", "sm1.sm1"]
            .into_iter()
            .map(|n| fw.remove(n).expect("bundled firmware bank"))
            .collect();
        let c1 = cart.chips.remove(CHIPS[1].0).unwrap();
        let c2 = cart.chips.remove(CHIPS[2].0).unwrap();
        let combined = c1.into_iter().zip(c2).flat_map(|(a, b)| [a, b]).collect();
        banks.push(cart.chips.remove(CHIPS[0].0).unwrap());
        banks.push(combined);
        for chip in &CHIPS[3..] {
            banks.push(cart.chips.remove(chip.0).unwrap());
        }
        let size = banks[0].len();
        let ptr: Vec<_> = banks.iter_mut().map(Vec::as_mut_ptr).collect();
        // Validated fixed-size buffers remain owned by this guest until its instance is dropped.
        unsafe {
            pr_geo_init(
                ptr[0], size, ptr[1], ptr[2], ptr[3], ptr[4], ptr[5], ptr[6], ptr[7], ptr[8],
            );
        }
        g.title = cart.manifest.title;
        g.id = cart.manifest.id;
        g.banks = banks;
        g.input = Vec::new();
        g.error.clear();
        0
    })
}
#[no_mangle]
pub extern "C" fn pr_error_ptr() -> *const u8 {
    GUEST.with_borrow(|g| g.error.as_ptr())
}
#[no_mangle]
pub extern "C" fn pr_error_len() -> usize {
    GUEST.with_borrow(|g| g.error.len())
}
#[no_mangle]
pub extern "C" fn pr_step(buttons: u32) -> u32 {
    if GUEST.with_borrow(|g| g.banks.is_empty()) {
        return 1;
    }
    unsafe {
        pr_geo_step(buttons & 511);
    }
    0
}
/// Issue a game audio command through the same 68000 sound latch used by pr_sound().
#[no_mangle]
pub extern "C" fn pr_sound_command(command: u32) {
    if (0x20..=0xdf).contains(&command) && GUEST.with_borrow(|g| !g.banks.is_empty()) {
        unsafe { pr_geo_sound_command(command) }
    }
}
#[no_mangle]
pub extern "C" fn pr_pixels() -> *const u32 {
    unsafe { pr_geo_pixels() }
}
#[no_mangle]
pub extern "C" fn pr_audio() -> *const i16 {
    unsafe { pr_geo_audio() }
}
#[no_mangle]
pub extern "C" fn pr_stat(key: u32) -> u32 {
    unsafe { pr_geo_stat(key) }
}
#[no_mangle]
pub extern "C" fn pr_ram(offset: u32) -> u32 {
    unsafe { pr_geo_ram(offset) }
}

#[no_mangle]
pub extern "C" fn pr_title_ptr() -> *const u8 {
    GUEST.with_borrow(|g| g.title.as_ptr())
}
#[no_mangle]
pub extern "C" fn pr_title_len() -> usize {
    GUEST.with_borrow(|g| g.title.len())
}
#[no_mangle]
pub extern "C" fn pr_id_ptr() -> *const u8 {
    GUEST.with_borrow(|g| g.id.as_ptr())
}
#[no_mangle]
pub extern "C" fn pr_id_len() -> usize {
    GUEST.with_borrow(|g| g.id.len())
}

#[cfg(all(test, not(target_arch = "wasm32")))]
#[path = "../tests/unit/abi.rs"]
mod tests;
