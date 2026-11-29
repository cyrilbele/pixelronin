use pixelronin_kit::{
    audio,
    composer::{
        self as c,
        midi::{InstrumentMap, Midi},
        sample::Wave,
    },
    template,
};
use std::collections::BTreeMap;

#[test]
fn legacy_partial_bar_and_reserved_voice_conflicts() {
    let mut files = template::ronin_dodge();
    let mut old = audio::Score::default();
    old.voices[0].steps.truncate(7);
    old.voices[1].steps.truncate(7);
    old.music_enabled = true;
    files.insert(audio::SCORE_PATH.into(), serde_json::to_vec(&old).unwrap());
    let mut lib = c::seed(&mut files).unwrap();
    assert_eq!(lib.songs[0].patterns[0].length(4), 7);
    assert_eq!(lib.startup, Some(lib.songs[0].command));
    let orig = files.clone();
    assert!(!files.contains_key(c::PATH));
    lib.store(&mut files).unwrap();
    assert_eq!(
        c::Library::read(&files).unwrap().songs[0].tracks[1].voice,
        6
    );
    assert_eq!(files[audio::SCORE_PATH], orig[audio::SCORE_PATH]);
    lib.reserved.push(5);
    assert!(lib
        .validate(&files)
        .unwrap_err()
        .to_string()
        .contains("reserved"));
}
#[test]
fn concurrent_instances_need_disjoint_compatible_voices() {
    let mut files = template::ronin_dodge();
    let mut lib = c::seed(&mut files).unwrap();
    let mut effect = lib.effects[2].clone();
    effect.layers.truncate(1);
    effect.instances = 3;
    assert_eq!(
        lib.variants(&effect).unwrap(),
        vec![vec![10], vec![11], vec![12]]
    );
    effect.instances = 4;
    assert!(lib.variants(&effect).is_err());
    lib.effects[2] = effect;
    assert!(lib.store(&mut files).is_err());
    assert!(!files.contains_key(c::PATH));
}
#[test]
fn samples_preserve_source_and_compile_both_codecs() {
    let mut files = template::ronin_dodge();
    let mut lib = c::seed(&mut files).unwrap();
    let s = &lib.samples[0];
    let source = &files[&s.path];
    let wav = Wave::parse(source).unwrap();
    let edit = c::Cut {
        start_ms: 21,
        end_ms: Some(145),
        fade_in_ms: 14,
        fade_out_ms: 36,
        normalize: true,
        repeat: false,
    };
    let a = wav.encode(&edit, false, 0x80000).unwrap();
    let b = wav.encode(&edit, true, 0x80000).unwrap();
    assert_eq!(a.len() % 256, 0);
    assert_ne!(a, b);
    assert!(a.iter().any(|x| *x != 0));
    assert!(wav.encode(&edit, false, 255).is_err());
    assert!(wav
        .bounds(&c::Cut {
            end_ms: Some(9999),
            ..edit.clone()
        })
        .is_err());
    lib.effects[2].layers[0].cut = edit.clone();
    lib.effects[2].layers[0].cut.repeat = true;
    assert!(lib.validate(&files).is_err());
    let truncated = &source[..source.len() - 1];
    assert!(Wave::parse(truncated).is_err());
}
#[test]
fn midi_chords_map_explicitly_and_choose_presets() {
    let mut files = template::ronin_dodge();
    let lib = c::seed(&mut files).unwrap();
    let tr = [
        0, 0x90, 60, 100, 0, 64, 96, 96, 0x80, 60, 0, 0, 64, 0, 0, 0xff, 0x2f, 0,
    ]; // running status for chord and note-offs
    let mut bytes = b"MThd\x00\x00\x00\x06\x00\x00\x00\x01\x00\x60MTrk".to_vec();
    bytes.extend((tr.len() as u32).to_be_bytes());
    bytes.extend(tr);
    let m = Midi::parse(&bytes).unwrap();
    assert_eq!(m.info.channels[0].polyphony, 2);
    let opts = BTreeMap::from([(
        1,
        InstrumentMap {
            preset: Some("Glass bell".into()),
            sample: None,
        },
    )]);
    let fail = m
        .song(&lib, "Intro", &BTreeMap::from([(1, vec![0])]), None, &opts)
        .unwrap_err();
    assert!(fail.to_string().contains("chord"));
    let s = m
        .song(
            &lib,
            "Intro",
            &BTreeMap::from([(1, vec![0, 1])]),
            None,
            &opts,
        )
        .unwrap();
    assert_eq!(s.tracks.len(), 2);
    assert_eq!(s.tracks[0].instrument.preset, "Glass bell");
    assert_eq!(s.patterns[0].notes[1].length, 4);
    assert!(m
        .song(
            &lib,
            "Intro",
            &BTreeMap::from([(1, vec![222])]),
            None,
            &opts
        )
        .is_err());
    assert!(Midi::parse(&bytes[..bytes.len() - 1]).is_err());
}
#[test]
fn repeated_arrangement_blocks_share_pattern_and_sample_data() {
    let mut files = template::ronin_dodge();
    let mut lib = c::seed(&mut files).unwrap();
    let first = c::chip::compile(&lib, &files).unwrap();
    let repeated = lib.songs[0].order[0].clone();
    lib.songs[0].order.push(repeated);
    let second = c::chip::compile(&lib, &files).unwrap();
    assert_eq!(first.samples, second.samples);
    assert!(second.assembly.len() - first.assembly.len() < 400);
    assert!(second.header.contains("#define PR_SONG_CARAVAN_ROAD 64u"));
}

#[test]
fn opening_the_starter_preserves_a_preexisting_sample_name() {
    let mut files = template::ronin_dodge();
    let path = "assets/samples/studio_drum.wav";
    files.insert(path.into(), b"unrelated recording".to_vec());
    let library = c::seed(&mut files).unwrap();
    assert_eq!(files[path], b"unrelated recording");
    assert_eq!(library.samples[0].id, "studio_drum_2");
    assert_eq!(
        library.effects[2].layers[0].sample.as_deref(),
        Some("studio_drum_2")
    );
}
