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

#[test]
fn software_player_records_pcm_and_input_from_the_supplied_machine() -> Result<()> {
    // SDL owns process-global state. Isolate the dummy drivers from other tests and host devices.
    const CHILD: &str = "PIXELRONIN_SDL_UNIT_CHILD";
    if std::env::var_os(CHILD).is_none() {
        let status = std::process::Command::new(std::env::current_exe()?)
            .args([
                "--exact",
                "native::tests::software_player_records_pcm_and_input_from_the_supplied_machine",
            ])
            .env(CHILD, "1")
            .env("SDL_VIDEODRIVER", "dummy")
            .env("SDL_AUDIODRIVER", "dummy")
            .env("SDL_RENDER_DRIVER", "software")
            .status()?;
        anyhow::ensure!(status.success(), "dummy SDL player test failed");
        return Ok(());
    }
    let rom = [1];
    let input = Replay {
        events: vec![
            InputEvent {
                frame: 1,
                buttons: A,
            },
            InputEvent {
                frame: 3,
                buttons: 0,
            },
        ],
        ..Replay::default()
    };
    let run = play_with_machine(
        crate::machine::fixture(&rom)?,
        &rom,
        "Unit",
        Some(3),
        false,
        Some(&input),
        true,
    )?;
    assert_eq!(run.emulated_frames, 3);
    assert_eq!(run.audio_frames, 6);
    assert_eq!(run.audio_peak_i16, 4321);
    let events = run.recorded.unwrap().events;
    assert_eq!(events.len(), 2);
    assert_eq!((events[0].frame, events[0].buttons), (1, A));
    assert_eq!((events[1].frame, events[1].buttons), (3, 0));
    Ok(())
}
