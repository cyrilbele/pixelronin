use super::*;
use pixelronin_core::archive::Files;

struct Draft {
    files: Files,
    version: u32,
}
impl Draft {
    fn new() -> Result<Self> {
        Ok(Self {
            files: template::for_directory("Unit")?,
            version: 1,
        })
    }
    fn run(&mut self, area: &str, args: &[&str]) -> Result<Reply> {
        let parsed =
            Args::try_parse_from(["pixelronin", area].into_iter().chain(args.iter().copied()))?;
        let mut files = self.files.clone();
        let (reply, write) = match parsed.command {
            Cmd::Sprites { action } => sprites::edit(&mut files, action, true)?,
            Cmd::Audio {
                action: action @ composer::Action::MidiInfo { .. },
            } => return composer::run(Path::new("."), action),
            Cmd::Audio { action } => {
                composer::edit(&mut files, &self.version.to_string(), action, |_| {
                    machine::fixture(&[1])
                })?
            }
            _ => unreachable!(),
        };
        if write {
            self.files = files;
            self.version += 1;
        }
        Ok(reply)
    }
}

#[test]
fn sprite_commands_address_one_frame_and_keep_read_operations_clean() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let mut draft = Draft::new()?;
    draft.run("sprites", &["migrate"])?;
    draft.run(
        "sprites",
        &[
            "new",
            "Side kick",
            "--width",
            "32",
            "--height",
            "16",
            "--frames",
            "2",
        ],
    )?;
    draft.run(
        "sprites",
        &["add-animation", "side_kick", "Jump", "--frames", "3"],
    )?;
    draft.run(
        "sprites",
        &["timing", "side_kick", "jump", "--fps", "12", "--once"],
    )?;
    draft.run(
        "sprites",
        &["fill", "side_kick", "jump", "2", "3", "0", "#ff0044"],
    )?;
    draft.run(
        "sprites",
        &["paint", "side_kick", "jump", "2", "3", "0", "transparent"],
    )?;
    assert_eq!(
        draft
            .run("sprites", &["sample", "side_kick", "jump", "2", "4", "0"])?
            .data["rgba"],
        json!([255, 0, 68, 255])
    );
    assert_eq!(
        draft
            .run("sprites", &["sample", "side_kick", "jump", "2", "3", "0"])?
            .data["rgba"],
        json!([0, 0, 0, 0])
    );
    assert!(draft
        .run("sprites", &["sample", "side_kick", "jump", "2", "32", "0"])
        .is_err());
    let png = tmp.path().join("sprite.png");
    let png = png.to_str().unwrap();
    draft.run(
        "sprites",
        &["export", "side_kick", "jump", "2", "--out", png],
    )?;
    draft.run("sprites", &["import", "side_kick", "jump", "1", png])?;
    assert_eq!(
        draft
            .run("sprites", &["sample", "side_kick", "jump", "1", "4", "0"])?
            .data["rgba"][0],
        255
    );
    let revision = draft.version;
    let clip = draft.run("sprites", &["play", "side_kick", "jump"])?;
    assert_eq!(clip.data["fps"], 12);
    assert_eq!(clip.data["loop"], false);
    let apng = tmp.path().join("animation.png");
    draft.run(
        "sprites",
        &[
            "preview",
            "side_kick",
            "jump",
            "--out",
            apng.to_str().unwrap(),
        ],
    )?;
    assert!(fs::read(apng)?.windows(4).any(|b| b == b"acTL"));
    assert!(draft.run("sprites", &["list"])?.human.contains("Side kick"));
    assert_eq!(revision, draft.version);
    assert!(draft.run("sprites", &["new", "BG"]).is_err());
    Ok(())
}
#[test]
fn audio_commands_preserve_sample_data_and_reject_a_stale_revision() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let mut draft = Draft::new()?;
    let initial = draft.run("audio", &["list"])?;
    let version = draft.version.to_string();
    assert!(initial.human.contains("Caravan Road"));
    let model = tmp.path().join("audio.json");
    let model = model.to_str().unwrap();
    draft.run("audio", &["get", "--out", model])?;
    let old = fs::read(model)?;
    assert_eq!(
        serde_json::from_slice::<Value>(&old)?,
        initial.data["library"]
    );
    draft.run("audio", &["new-song", "Bridge", "--bpm", "131"])?;
    draft.run("audio", &["duplicate", "song", "bridge", "Coda"])?;
    let renamed = draft.run("audio", &["rename", "song", "bridge", "Quiet bridge"])?;
    let songs = renamed.data["library"]["songs"].as_array().unwrap();
    assert!(songs
        .iter()
        .any(|s| s["name"] == "Quiet bridge" && s["id"] == "bridge" && s["bpm"] == 131));
    draft.run("audio", &["new-effect", "Wind"])?;
    draft.run("audio", &["duplicate", "effect", "wind", "Storm"])?;
    assert!(draft
        .run("audio", &["rename", "effect", "storm", "Thunder"])?
        .human
        .contains("Thunder"));
    let wav = tmp.path().join("snare.wav");
    let bytes = include_bytes!("../../../../sdk/audio/studio-drum.wav");
    fs::write(&wav, bytes)?;
    draft.run(
        "audio",
        &["import-wav", wav.to_str().unwrap(), "--root", "58"],
    )?;
    assert_eq!(draft.files["assets/samples/snare.wav"], bytes.as_slice());
    let midi = tmp.path().join("standard.mid");
    fs::write(&midi, b"MThd\x00\x00\x00\x06\x00\x00\x00\x01\x00\x60MTrk\x00\x00\x00\x0c\x00\x90\x3c\x64\x60\x80\x3c\x00\x00\xff\x2f\x00")?;
    let midi = midi.to_str().unwrap();
    assert!(draft.run("audio", &["midi-info", midi])?.data["channels"].is_array());
    let imported = draft.run(
        "audio",
        &[
            "import-midi",
            midi,
            "--name",
            "Imported",
            "--map",
            r#"{"1":[0]}"#,
        ],
    )?;
    assert!(imported.data["library"]["songs"]
        .as_array()
        .unwrap()
        .iter()
        .any(|s| s["id"] == "imported" && s["patterns"][0]["notes"][0]["pitch"] == 60));
    let before = draft.files.clone();
    assert!(draft
        .run("audio", &["set", model, "--if-version", &version])
        .is_err());
    assert_eq!(before, draft.files);
    assert_eq!(
        draft.run("audio", &["set", model])?.data["library"],
        initial.data["library"]
    );
    assert!(draft
        .run(
            "audio",
            &["audition", "--effect", "no-such-effect", "--out", model]
        )
        .is_err());
    assert_eq!(fs::read(model)?, old);
    let rendered = tmp.path().join("preview.wav");
    let reply = draft.run(
        "audio",
        &[
            "audition",
            "--song",
            "caravan_road",
            "--effect",
            "hit",
            "--duration-ms",
            "3",
            "--effect-at-ms",
            "1",
            "--out",
            rendered.to_str().unwrap(),
        ],
    )?;
    assert_eq!(reply.data["peak"], 4321);
    let pcm = fs::read(rendered)?;
    assert_eq!(&pcm[0..4], b"RIFF");
    assert_eq!(&pcm[44..46], &(-1234_i16).to_le_bytes());
    assert_eq!(pcm.len(), 44 + 166 * 4);
    Ok(())
}
