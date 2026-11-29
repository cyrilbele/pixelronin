use super::*;

pub(crate) fn fixture(rom: &[u8]) -> Result<Machine> {
    static MODULE: std::sync::OnceLock<Module> = std::sync::OnceLock::new();
    let module = MODULE.get_or_init(|| {
        Module::new(
            &Engine::default(),
            include_bytes!("../../../../tests/unit/fixtures/machine.wasm"),
        )
        .unwrap()
    });
    Machine::start(module.clone(), rom)
}
