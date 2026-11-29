use pixelronin_core::{archive::Files, Cartridge, CHIPS, NGH};

pub fn original_cart() -> Cartridge {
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
