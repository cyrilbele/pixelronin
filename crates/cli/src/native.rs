use crate::machine::{Machine, Stats};
use anyhow::{Context, Result};
use pixelronin_core::{A, B, C, D, DOWN, FPS, HEIGHT, LEFT, RIGHT, SAMPLE_RATE, START, UP, WIDTH};
use pixelronin_kit::replay::{Event as InputEvent, Replay};
use sdl2::{
    audio::AudioSpecDesired,
    controller::{Axis, Button, GameController},
    event::{Event, WindowEvent},
    keyboard::{Keycode, Scancode},
    pixels::{Color, PixelFormatEnum},
    rect::Rect,
};
use serde::Serialize;
use std::time::{Duration, Instant};

#[derive(Serialize)]
pub struct Session {
    pub stats: Stats,
    pub peak_columns: u32,
    pub audio_peak_i16: u16,
    pub emulated_frames: u32,
    pub audio_frames: u64,
    pub elapsed_seconds: f64,
    pub recorded: Option<Replay>,
}

fn sdl<T, E: std::fmt::Display>(r: Result<T, E>) -> Result<T> {
    r.map_err(|e| anyhow::anyhow!("SDL: {e}"))
}
fn controller_pad(c: &GameController) -> u16 {
    let mut mask = 0;
    for (b, bit) in [
        (Button::DPadLeft, LEFT),
        (Button::DPadRight, RIGHT),
        (Button::DPadUp, UP),
        (Button::DPadDown, DOWN),
        (Button::A, A),
        (Button::B, B),
        (Button::X, C),
        (Button::Y, D),
        (Button::Start, START),
    ] {
        if c.button(b) {
            mask |= bit;
        }
    }
    let x = c.axis(Axis::LeftX);
    let y = c.axis(Axis::LeftY);
    if x < -12000 {
        mask |= LEFT;
    }
    if x > 12000 {
        mask |= RIGHT;
    }
    if y < -12000 {
        mask |= UP;
    }
    if y > 12000 {
        mask |= DOWN;
    }
    mask
}
/// SDL is linked statically in the macOS SDK. Local window and audio own wall-clock scheduling.
pub fn play(
    rom: &[u8],
    title: &str,
    limit: Option<u32>,
    mute: bool,
    replay: Option<&Replay>,
    record: bool,
) -> Result<Session> {
    let mut machine = Machine::new(rom)?;
    let context = sdl(sdl2::init())?;
    let video = sdl(context.video())?;
    let controllers = sdl(context.game_controller())?;
    let window = sdl(video
        .window(
            &format!("{title} · PixelRonin"),
            WIDTH as u32 * 3,
            HEIGHT as u32 * 3,
        )
        .position_centered()
        .resizable()
        .allow_highdpi()
        .build())?;
    sdl2::hint::set("SDL_RENDER_SCALE_QUALITY", "nearest");
    let mut canvas = sdl(window.into_canvas().build())?;
    let factory = canvas.texture_creator();
    let mut texture = sdl(factory.create_texture_streaming(
        PixelFormatEnum::RGBA32,
        WIDTH as u32,
        HEIGHT as u32,
    ))?;
    let audio = if mute {
        None
    } else {
        let subsystem = sdl(context.audio())?;
        let desired = AudioSpecDesired {
            freq: Some(SAMPLE_RATE as i32),
            channels: Some(2),
            samples: Some(1024),
        };
        let queue = sdl(subsystem.open_queue::<i16, _>(None, &desired))
            .context("initializing sound (use --mute for silent playback)")?;
        queue.resume();
        Some(queue)
    };
    let mut active = Vec::new();
    for i in 0..sdl(controllers.num_joysticks())? {
        if controllers.is_game_controller(i) {
            if let Ok(c) = controllers.open(i) {
                active.push(c);
            }
        }
    }
    let mut pump = sdl(context.event_pump())?;
    let mut paused = false;
    let mut focused = true;
    let period = Duration::from_secs_f64(1.0 / FPS);
    let mut deadline = Instant::now();
    let mut count = 0;
    let started = Instant::now();
    let mut timeline = 0;
    let mut last_mask = 0;
    let mut peak_columns = 0;
    let mut audio_peak = 0;
    let mut total_audio = 0u64;
    let mut recorded = record.then(|| Replay {
        cartridge_sha256: Some(pixelronin_core::hash(rom)),
        ..Replay::default()
    });
    'run: loop {
        for event in pump.poll_iter() {
            match event {
                Event::Quit { .. }
                | Event::KeyDown {
                    keycode: Some(Keycode::Escape),
                    ..
                } => break 'run,
                Event::KeyDown {
                    keycode: Some(Keycode::P),
                    repeat: false,
                    ..
                } => {
                    paused = !paused;
                    if let Some(q) = &audio {
                        q.clear();
                    }
                    let t = if paused {
                        format!("{title} · Pause")
                    } else {
                        format!("{title} · PixelRonin")
                    };
                    sdl(canvas.window_mut().set_title(&t))?;
                }
                Event::KeyDown {
                    keycode: Some(Keycode::R),
                    repeat: false,
                    ..
                } => {
                    machine.reset(rom)?;
                    timeline = 0;
                    last_mask = 0;
                    if let Some(r) = &mut recorded {
                        r.events.clear();
                    }
                    if let Some(q) = &audio {
                        q.clear();
                    }
                }
                Event::Window {
                    win_event: WindowEvent::FocusLost,
                    ..
                } => {
                    focused = false;
                    if let Some(q) = &audio {
                        q.clear();
                    }
                }
                Event::Window {
                    win_event: WindowEvent::FocusGained,
                    ..
                } => focused = true,
                Event::ControllerDeviceAdded { which, .. } => {
                    if let Ok(c) = controllers.open(which) {
                        if !active.iter().any(|a| a.instance_id() == c.instance_id()) {
                            active.push(c);
                        }
                    }
                }
                Event::ControllerDeviceRemoved { which, .. } => {
                    active.retain(|c| c.instance_id() != which)
                }
                _ => {}
            }
        }
        let mut mask = active.iter().fold(0, |a, c| a | controller_pad(c));
        let keys = pump.keyboard_state();
        for (sc, bit) in [
            (Scancode::Left, LEFT),
            (Scancode::Right, RIGHT),
            (Scancode::Up, UP),
            (Scancode::Down, DOWN),
            (Scancode::Z, A),
            (Scancode::Space, A),
            (Scancode::X, B),
            (Scancode::C, C),
            (Scancode::V, D),
            (Scancode::Return, START),
        ] {
            if keys.is_scancode_pressed(sc) {
                mask |= bit;
            }
        }
        if !paused && (focused || limit.is_some()) {
            timeline += 1;
            if let Some(r) = replay {
                mask = r.buttons(timeline);
            }
            if let Some(r) = &mut recorded {
                if mask != last_mask {
                    r.events.push(InputEvent {
                        frame: timeline,
                        buttons: mask,
                    });
                    last_mask = mask;
                }
            }
            machine.step(mask)?;
            count += 1;
            let stats = machine.stats()?;
            peak_columns = peak_columns.max(stats.peak_columns);
            total_audio += u64::from(stats.audio_frames);
            let pcm = machine.sound()?;
            for s in &pcm {
                audio_peak = audio_peak.max(s.unsigned_abs());
            }
            if let Some(q) = &audio {
                if q.size() < SAMPLE_RATE * 4 / 8 {
                    sdl(q.queue_audio(&pcm))?;
                }
            }
        }
        sdl(texture.update(None, machine.pixels()?, WIDTH * 4))?;
        canvas.set_draw_color(Color::RGB(14, 15, 20));
        canvas.clear();
        let (w, h) = sdl(canvas.output_size())?;
        let scale = (w as f64 / WIDTH as f64).min(h as f64 / HEIGHT as f64);
        let scale = if scale >= 1.0 { scale.floor() } else { scale };
        let dw = (WIDTH as f64 * scale) as u32;
        let dh = (HEIGHT as f64 * scale) as u32;
        if dw > 0 && dh > 0 {
            sdl(canvas.copy(
                &texture,
                None,
                Rect::new(((w - dw) / 2) as i32, ((h - dh) / 2) as i32, dw, dh),
            ))?;
        }
        canvas.present();
        if limit.is_some_and(|max| count >= max) {
            break;
        }
        deadline += period;
        let now = Instant::now();
        if deadline > now {
            std::thread::sleep(deadline - now);
        } else if now.duration_since(deadline) > period * 4 {
            deadline = now;
        }
    }
    Ok(Session {
        stats: machine.stats()?,
        peak_columns,
        audio_peak_i16: audio_peak,
        emulated_frames: count,
        audio_frames: total_audio,
        elapsed_seconds: started.elapsed().as_secs_f64(),
        recorded,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use sdl2::sys;

    #[test]
    fn sdl_virtual_controller_maps_digital_and_analog_inputs() {
        let sdl = sdl2::init().unwrap();
        let controllers = sdl.game_controller().unwrap();
        // This test creates only an SDL virtual device and never writes to a physical one.
        let index = unsafe {
            sys::SDL_JoystickAttachVirtual(
                sys::SDL_JoystickType::SDL_JOYSTICK_TYPE_GAMECONTROLLER,
                6,
                21,
                0,
            )
        };
        assert!(index >= 0, "{}", sdl2::get_error());
        let controller = controllers.open(index as u32).unwrap();
        let joystick = unsafe { sys::SDL_JoystickFromInstanceID(controller.instance_id() as i32) };
        assert!(!joystick.is_null());
        unsafe {
            assert_eq!(
                sys::SDL_JoystickSetVirtualButton(joystick, Button::A as i32, 1),
                0
            );
            assert_eq!(
                sys::SDL_JoystickSetVirtualButton(joystick, Button::DPadRight as i32, 1),
                0
            );
            assert_eq!(
                sys::SDL_JoystickSetVirtualAxis(joystick, Axis::LeftY as i32, -24000),
                0
            );
            sys::SDL_JoystickUpdate();
        }
        assert_eq!(controller_pad(&controller), A | RIGHT | UP);
        unsafe {
            assert_eq!(
                sys::SDL_JoystickSetVirtualButton(joystick, Button::A as i32, 0),
                0
            );
            assert_eq!(
                sys::SDL_JoystickSetVirtualButton(joystick, Button::DPadRight as i32, 0),
                0
            );
            assert_eq!(
                sys::SDL_JoystickSetVirtualAxis(joystick, Axis::LeftY as i32, 1000),
                0
            );
            sys::SDL_JoystickUpdate();
        }
        assert_eq!(controller_pad(&controller), 0);
        drop(controller);
        assert_eq!(unsafe { sys::SDL_JoystickDetachVirtual(index) }, 0);
    }
}
