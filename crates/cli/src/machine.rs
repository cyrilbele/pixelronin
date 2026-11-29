use anyhow::{ensure, Context, Result};
use pixelronin_core::{HEIGHT, PACKAGE_LIMIT, WIDTH};
use serde::Serialize;
use wasmtime::{Engine, Instance, Memory, Module, Store, TypedFunc};

pub const KERNEL: &[u8] = include_bytes!("../../../runtime/pixelronin.wasm");

pub struct Machine {
    module: Module,
    store: Store<()>,
    memory: Memory,
    step: TypedFunc<i32, i32>,
    pixels: TypedFunc<(), i32>,
    audio: TypedFunc<(), i32>,
    command: TypedFunc<i32, ()>,
    stat: TypedFunc<i32, i32>,
    ram: TypedFunc<i32, i32>,
}
#[derive(Default, Serialize, Clone)]
pub struct Stats {
    pub frame: u32,
    pub audio_frames: u32,
    pub peak_columns: u32,
    pub scanline: u32,
    pub cpu_cycles: u32,
    pub non_stopped_cycles: u32,
    pub watchdog_resets: u32,
    pub pc: u32,
    pub enabled_sprite_columns: u32,
    pub populated_palettes: u32,
    pub unsupported_bank_writes: u32,
    pub first_bank_address: u32,
    pub first_bank_pc: u32,
}
impl Machine {
    pub fn new(rom: &[u8]) -> Result<Self> {
        let engine = Engine::default();
        let module = Module::new(&engine, KERNEL)?;
        Self::start(module, rom)
    }
    fn start(module: Module, rom: &[u8]) -> Result<Self> {
        ensure!(
            !rom.is_empty() && rom.len() <= PACKAGE_LIMIT,
            "cartridge exceeds input budget"
        );
        let mut store = Store::new(module.engine(), ());
        let i = Instance::new(&mut store, &module, &[])?;
        let memory = i
            .get_memory(&mut store, "memory")
            .context("missing guest memory")?;
        ensure!(
            i.get_typed_func::<(), i32>(&mut store, "pr_abi")?
                .call(&mut store, ())?
                == 1,
            "unsupported runner ABI"
        );
        let addr = i
            .get_typed_func::<i32, i32>(&mut store, "pr_reserve")?
            .call(&mut store, rom.len() as i32)?;
        ensure!(addr > 0, "cartridge input buffer rejected");
        memory.write(&mut store, addr as usize, rom)?;
        if i.get_typed_func::<(), i32>(&mut store, "pr_load")?
            .call(&mut store, ())?
            != 0
        {
            let at = i
                .get_typed_func::<(), i32>(&mut store, "pr_error_ptr")?
                .call(&mut store, ())? as usize;
            let size = i
                .get_typed_func::<(), i32>(&mut store, "pr_error_len")?
                .call(&mut store, ())? as usize;
            let msg = memory
                .data(&store)
                .get(at..at.saturating_add(size))
                .context("invalid error buffer")?;
            anyhow::bail!("{}", String::from_utf8_lossy(msg));
        }
        Ok(Self {
            module,
            step: i.get_typed_func(&mut store, "pr_step")?,
            pixels: i.get_typed_func(&mut store, "pr_pixels")?,
            command: i.get_typed_func(&mut store, "pr_sound_command")?,
            audio: i.get_typed_func(&mut store, "pr_audio")?,
            stat: i.get_typed_func(&mut store, "pr_stat")?,
            ram: i.get_typed_func(&mut store, "pr_ram")?,
            store,
            memory,
        })
    }
    pub fn reset(&mut self, rom: &[u8]) -> Result<()> {
        *self = Self::start(self.module.clone(), rom)?;
        Ok(())
    }
    pub fn step(&mut self, buttons: u16) -> Result<()> {
        ensure!(
            self.step.call(&mut self.store, i32::from(buttons))? == 0,
            "machine is not ready"
        );
        Ok(())
    }
    pub fn pixels(&mut self) -> Result<&[u8]> {
        let p = self.pixels.call(&mut self.store, ())? as usize;
        self.memory
            .data(&self.store)
            .get(p..p + WIDTH * HEIGHT * 4)
            .context("invalid framebuffer")
    }
    pub fn sound_command(&mut self, command: u8) -> Result<()> {
        self.command.call(&mut self.store, i32::from(command))?;
        Ok(())
    }
    pub fn sound(&mut self) -> Result<Vec<i16>> {
        let n = self.stat.call(&mut self.store, 1)? as usize;
        ensure!(n <= 1024, "unexpected YM2610 buffer size");
        let p = self.audio.call(&mut self.store, ())? as usize;
        let bytes = self
            .memory
            .data(&self.store)
            .get(p..p + n * 4)
            .context("invalid audio buffer")?;
        Ok(bytes
            .chunks_exact(2)
            .map(|s| i16::from_le_bytes([s[0], s[1]]))
            .collect())
    }
    pub fn stats(&mut self) -> Result<Stats> {
        let mut data = [0; 13];
        for (k, value) in data.iter_mut().enumerate() {
            *value = self.stat.call(&mut self.store, k as i32)? as u32;
        }
        let [frame, audio_frames, peak_columns, scanline, cpu_cycles, non_stopped_cycles, watchdog_resets, pc, enabled_sprite_columns, populated_palettes, unsupported_bank_writes, first_bank_address, first_bank_pc] =
            data;
        Ok(Stats {
            frame,
            audio_frames,
            peak_columns,
            scanline,
            cpu_cycles,
            non_stopped_cycles,
            watchdog_resets,
            pc,
            enabled_sprite_columns,
            populated_palettes,
            unsupported_bank_writes,
            first_bank_address,
            first_bank_pc,
        })
    }
    pub fn word(&mut self, addr: u32) -> Result<u16> {
        ensure!(
            (0x100000..0x10ffff).contains(&addr),
            "address outside 68000 work RAM"
        );
        let offset = (addr - 0x100000) as i32;
        let hi = self.ram.call(&mut self.store, offset)? as u16;
        let lo = self.ram.call(&mut self.store, offset + 1)? as u16;
        Ok((hi << 8) | lo)
    }
}

#[cfg(test)]
#[path = "../tests/unit/machine.rs"]
mod test_machine;
#[cfg(test)]
pub(crate) use test_machine::fixture;
