use super::*;
use std::cell::Cell;
#[path = "../../../../tests/unit/rust/cartridge.rs"]
mod fixture;

thread_local! {
    static INPUT: Cell<u32> = const {Cell::new(u32::MAX)};
    static COMMAND: Cell<u32> = const {Cell::new(0)};
    static INITIALIZED: Cell<bool> = const {Cell::new(false)};
}
static PIXEL: u32 = 0xffaabbcc;
static PCM: i16 = -123;

#[export_name = "pr_geo_init"]
unsafe extern "C" fn init(
    b: *mut u8,
    size: usize,
    zoom: *mut u8,
    sf: *mut u8,
    sm: *mut u8,
    p: *mut u8,
    c: *mut u8,
    s: *mut u8,
    m: *mut u8,
    v: *mut u8,
) {
    // Inspect only the four known bytes from the two interleaved fixture planes.
    let valid = size > 0
        && [b, zoom, sf, sm, p, c, s, m, v]
            .iter()
            .all(|ptr| !ptr.is_null())
        && std::slice::from_raw_parts(c, 4) == [0xa1, 0xb1, 0xa2, 0xb2];
    INITIALIZED.set(valid);
}
#[export_name = "pr_geo_step"]
extern "C" fn step(v: u32) {
    INPUT.set(v);
}
#[export_name = "pr_geo_sound_command"]
extern "C" fn command(v: u32) {
    COMMAND.set(v);
}
#[export_name = "pr_geo_pixels"]
extern "C" fn pixels() -> *const u32 {
    &PIXEL
}
#[export_name = "pr_geo_audio"]
extern "C" fn audio() -> *const i16 {
    &PCM
}
#[export_name = "pr_geo_stat"]
extern "C" fn stat(key: u32) -> u32 {
    key + 3
}
#[export_name = "pr_geo_ram"]
extern "C" fn ram(offset: u32) -> u32 {
    offset & 255
}

#[test]
fn power_on_requires_a_valid_cartridge_and_keeps_banks_alive() {
    assert_eq!(pr_abi(), 1);
    assert!(pr_reserve(0).is_null() && pr_reserve(PACKAGE_LIMIT + 1).is_null());
    assert_eq!(pr_step(0), 1);
    pr_sound_command(0x40);
    assert_eq!(COMMAND.get(), 0);
    assert_eq!(pr_load(), 1);
    assert!(!pr_error_ptr().is_null() && pr_error_len() > 0);
    let bytes = fixture::original_cart().encode().unwrap();
    unsafe { std::ptr::copy_nonoverlapping(bytes.as_ptr(), pr_reserve(bytes.len()), bytes.len()) };
    assert_eq!(pr_load(), 0);
    assert!(INITIALIZED.get());
    assert_eq!(pr_error_len(), 0);
    let read = |p, n| unsafe { std::str::from_utf8(std::slice::from_raw_parts(p, n)).unwrap() };
    assert_eq!(read(pr_title_ptr(), pr_title_len()), "Test ROM");
    assert_eq!(read(pr_id_ptr(), pr_id_len()), "fixture");
    assert_eq!(pr_step(0xffff), 0);
    assert_eq!(INPUT.get(), 511);
    pr_sound_command(0xdf);
    pr_sound_command(0xe0);
    pr_sound_command(0x1f);
    assert_eq!(COMMAND.get(), 0xdf);
    assert_eq!(pr_pixels(), &PIXEL as *const _);
    assert_eq!(pr_audio(), &PCM as *const _);
    assert_eq!(pr_stat(2), 5);
    assert_eq!(pr_ram(0x123), 0x23);
    assert!(pr_reserve(32).is_null());
    assert_eq!(pr_load(), 1);
}
