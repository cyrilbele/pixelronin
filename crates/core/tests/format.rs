use pixelronin_core::{
    archive::{self, Files},
    Cartridge, CHIPS, FRAME_CLOCKS, MASTER_HZ, NGH,
};

fn original_cart() -> Cartridge {
    let mut chips: Files = CHIPS
        .into_iter()
        .map(|(n, l)| (n.into(), vec![0; l]))
        .collect();
    let program = chips.get_mut("pr-p1.p1").unwrap();
    program[0x100..0x108].copy_from_slice(b"NEO-GEO\0");
    program[0x108..0x10a].copy_from_slice(&NGH.to_be_bytes());
    program[0x10a..0x10e].copy_from_slice(&0x100000u32.to_be_bytes());
    program[0x122..0x124].copy_from_slice(&[0x4e, 0xf9]);
    for pair in program.chunks_exact_mut(2) {
        pair.swap(0, 1);
    }
    chips.get_mut("pr-c1.c1").unwrap()[..2].copy_from_slice(&[0xa1, 0xa2]);
    chips.get_mut("pr-c2.c2").unwrap()[..2].copy_from_slice(&[0xb1, 0xb2]);
    Cartridge::new("fixture", "Test ROM", chips).unwrap()
}

#[test]
fn zip_roundtrip_preserves_bytes_and_orders_entries() {
    let files = Files::from([
        ("empty".into(), vec![]),
        ("écran/tuile.png".into(), (0..255).collect()),
        ("many".into(), vec![42; 9000]),
    ]);
    let zip = archive::pack(&files).unwrap();
    assert_eq!(archive::unpack(&zip).unwrap(), files);
    assert_eq!(archive::pack(&archive::unpack(&zip).unwrap()).unwrap(), zip);
    for name in [
        "../outside",
        "a/../b",
        "C:/a",
        "\\a",
        "/a",
        "a//b",
        "a\0b",
        "a/./b",
        "__proto__/a",
    ] {
        assert!(
            archive::pack(&Files::from([(name.into(), vec![])])).is_err(),
            "{name}"
        );
    }
    assert!(archive::pack(&Files::from([("a".into(), vec![]), ("a/b".into(), vec![])])).is_err());
}

#[test]
fn zip_checks_names_crc_bounds_and_headers_before_use() {
    let zip = archive::pack(&Files::from([("a".into(), vec![12, 13])])).unwrap();
    let cd = zip.windows(4).position(|w| w == b"PK\x01\x02").unwrap();
    for (at, value) in [
        (30, b'b'),
        (31, 77),
        (cd + 8, 1),
        (cd + 10, 99),
        (cd + 24, 0xff),
        (cd + 27, 0x7f),
        (cd + 42, 1),
    ] {
        let mut bad = zip.clone();
        bad[at] = value;
        assert!(archive::unpack(&bad).is_err(), "modified offset {at}");
    }
    for n in [0, 4, 20, 31, zip.len() - 1] {
        assert!(archive::unpack(&zip[..n]).is_err());
    }
    assert!(archive::pack(&Files::from([("large".into(), vec![0; 10_000_001])])).is_err());
}

#[test]
fn rom_headers_hashes_and_flash_layout_match_the_profile() {
    let cart = original_cart();
    let bytes = cart.encode().unwrap();
    assert_eq!(Cartridge::decode(&bytes).unwrap().encode().unwrap(), bytes);
    let neo = cart.neo().unwrap();
    assert_eq!(&neo[..4], b"NEO\x01");
    let word = |n: usize| u32::from_le_bytes(neo[4 + n * 4..8 + n * 4].try_into().unwrap());
    assert_eq!(
        (0..6).map(word).collect::<Vec<_>>(),
        [0x100000, 0x20000, 0x20000, 0x80000, 0, 0x100000]
    );
    assert_eq!(word(9), u32::from(NGH));
    assert_eq!(&neo[0x1c1000..0x1c1004], &[0xa1, 0xb1, 0xa2, 0xb2]);
    let mut files = archive::unpack(&bytes).unwrap();
    files.get_mut("pr-c1.c1").unwrap()[5] ^= 1;
    assert!(Cartridge::decode(&archive::pack(&files).unwrap()).is_err());
    let mut bad = original_cart();
    bad.manifest.profile = "other".into();
    assert!(bad.encode().is_err());
    assert_eq!(FRAME_CLOCKS, 405504);
    assert_eq!(MASTER_HZ, 24_000_000);
}
