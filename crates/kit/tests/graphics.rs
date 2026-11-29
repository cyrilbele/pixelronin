use pixelronin_kit::{
    graphics::{self, Kind, Operation},
    studio::{Changes, Session},
    template, workspace,
};
use tempfile::tempdir;

#[test]
fn studio_synchronizes_numeric_atlases_and_whole_frames_in_both_directions() {
    let tmp = tempdir().unwrap();
    let root = tmp.path().join("project");
    let original = template::for_directory("demo").unwrap();
    workspace::create(&root, &original).unwrap();
    let mut session = Session::open(&root, tmp.path()).unwrap();
    let mut files = session.draft(&Changes::new()).unwrap();
    let lib = graphics::operate(
        &mut files,
        &Operation::Paint {
            id: "ronin".into(),
            animation: "idle".into(),
            frame: 2,
            x: 1,
            y: 1,
            color: "#a34b48".into(),
            fill: false,
        },
        None,
    )
    .unwrap();
    let ronin = lib.resource("ronin").unwrap();
    let clip = ronin.animation("idle").unwrap();
    let path = ronin.frame_path(clip, 2).unwrap();
    let frame = files[&path].clone();
    let v = session.info().unwrap().version.to_owned();
    session
        .save(&v, &Changes::from([(path.clone(), Some(frame.clone()))]))
        .unwrap();
    let changed = std::fs::read(root.join("assets/sprites.png")).unwrap();
    assert_ne!(changed, original["assets/sprites.png"]);
    assert_eq!(session.file(&path).unwrap(), frame);
    // A numeric atlas editor restores its previous image. The named frame follows it.
    std::fs::write(
        root.join("assets/sprites.png"),
        &original["assets/sprites.png"],
    )
    .unwrap();
    workspace::save(&root).unwrap();
    session.reload().unwrap();
    let current = session.draft(&Changes::new()).unwrap();
    let pixels = |files| graphics::frame_pixels(files, ronin, clip, 2).unwrap();
    assert_eq!(pixels(&current), pixels(&original));
    assert_eq!(std::fs::read(root.join(&path)).unwrap(), current[&path]);
    assert_eq!(workspace::read(&root).unwrap().projection(), current);
}

#[test]
fn legacy_sheets_and_reserved_names_survive_migration_without_guessing_poses() {
    let mut files = template::ronin_dodge();
    files.insert(
        "src/main.c".into(),
        b"int main(void) { return 0; }".to_vec(),
    );
    let lib = graphics::seed(&mut files).unwrap();
    let sheet = lib.resource("imported_sheet").unwrap();
    assert_eq!((sheet.width, sheet.height), (320, 256));
    assert_eq!(
        graphics::frame_pixels(&files, sheet, &sheet.animations[0], 1)
            .unwrap()
            .len(),
        320 * 256 * 4
    );
    let new = |kind| Operation::Create {
        name: "BG".into(),
        kind,
        width: None,
        height: None,
        animation: None,
        frames: None,
        fps: None,
    };
    assert!(graphics::operate(&mut files, &new(Kind::Sprite), None).is_err());
    let lib = graphics::operate(&mut files, &new(Kind::Background), None).unwrap();
    let bg = lib.resource("bg").unwrap();
    assert!(files.contains_key(&bg.frame_path(&bg.animations[0], 1).unwrap()));
    let new = Operation::Create {
        name: "Hero".into(),
        kind: Kind::Sprite,
        width: Some(32),
        height: Some(48),
        animation: Some("Run".into()),
        frames: Some(4),
        fps: Some(12),
    };
    let lib = graphics::operate(&mut files, &new, None).unwrap();
    assert_eq!(
        lib.resource("hero")
            .unwrap()
            .animation("run")
            .unwrap()
            .frames,
        4
    );
}
