use super::*;
use serde_json::{json, Value};

fn action(files: &mut Files, op: Value, image: Option<&[u8]>) -> Result<Library> {
    operate(files, &serde_json::from_value(op)?, image)
}

#[test]
fn independent_frames_pack_into_separate_tile_ranges_and_preserve_neighbors() -> Result<()> {
    let mut files = crate::template::for_directory("Fixture")?;
    let p = Project::read(&files)?;
    let before = Raster::decode(&files[&p.sprites])?;
    let base = assets::convert_image(&before, Layer::Sprite, p.strict_palette)?;
    let create =
        json!({"type":"create","kind":"sprite","name":"Split","width":32,"height":16,"frames":2});
    let lib = action(&mut files, create, None)?;
    let r = lib.resource("split")?;
    let a = r.animation("idle")?;
    let first = files[&r.frame_path(a, 1)?].clone();
    action(
        &mut files,
        json!({"type":"paint","id":"split","animation":"idle","frame":2,"x":31,"y":15,"color":"#ff4400","fill":true}),
        None,
    )?;
    assert_eq!(files[&r.frame_path(a, 1)?], first);
    assert_eq!(&frame_pixels(&files, r, a, 2)?[..4], &[255, 68, 0, 255]);
    let (atlas, header) = pack(&files, &p)?;
    assert_eq!(atlas.tiles.len(), base.tiles.len() + 4);
    assert_eq!(
        &atlas.tiles[base.tiles.len()..base.tiles.len() + 2],
        &[0, 0]
    );
    assert_ne!(atlas.tiles[base.tiles.len() + 2], 0);
    assert!(
        header.contains("pr_split_idle")
            && header.contains(&format!(
                "pr_split_idle_frames[] = {{{}, {}}}",
                base.tiles.len(),
                base.tiles.len() + 2
            ))
    );
    let invalid = Raster::blank(16, 16)?.encode()?;
    assert!(action(
        &mut files,
        json!({"type":"import","id":"split","animation":"idle","frame":1}),
        Some(&invalid)
    )
    .is_err());
    assert_eq!(files[&r.frame_path(a, 1)?], first);
    Ok(())
}

#[test]
fn atlas_edits_merge_disjoint_regions_and_reject_overlapping_frame_edits() -> Result<()> {
    let original = crate::template::for_directory("Merge")?;
    let p = Project::read(&original)?;
    let lib = Library::read(&original)?;
    let r = lib.resource("ronin")?;
    let a = r.animation("idle")?;
    let path = r.frame_path(a, 1)?;
    let [x, y] = a.atlas_origins[0];
    let mut next = original.clone();
    let mut frame = Raster::decode(&original[&path])?;
    frame.pixels[..4].copy_from_slice(&[100, 0, 0, 255]);
    next.insert(path.clone(), frame.encode()?);
    synchronize(&original, &mut next)?;
    let mut atlas = Raster::decode(&next[&p.sprites])?;
    let at = 4 * (usize::from(y) * atlas.width + usize::from(x));
    assert_eq!(&atlas.pixels[at..at + 4], &[100, 0, 0, 255]);
    atlas.pixels[at..at + 4].copy_from_slice(&[0, 100, 0, 255]);
    let png = atlas.encode()?;
    next.insert(p.sprites.clone(), png.clone());
    assert!(synchronize(&original, &mut next)
        .unwrap_err()
        .to_string()
        .contains("both"));
    let mut one = original.clone();
    one.insert(p.sprites, png);
    synchronize(&original, &mut one)?;
    assert_eq!(&Raster::decode(&one[&path])?.pixels[..4], &[0, 100, 0, 255]);
    assert_eq!(one[&r.frame_path(a, 2)?], original[&r.frame_path(a, 2)?]);
    Ok(())
}
