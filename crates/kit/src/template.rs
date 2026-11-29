use crate::project::Project;
use anyhow::Result;
use pixelronin_core::archive::Files;

pub fn ronin_dodge() -> Files {
    macro_rules! asset {
        ($path:literal) => {
            (
                $path.to_owned(),
                include_bytes!(concat!("../../../examples/ronin-dodge/", $path)).to_vec(),
            )
        };
    }
    Files::from([
        asset!("README.md"),
        asset!("pixelronin.json"),
        asset!("src/main.c"),
        asset!("assets/sprites.png"),
        asset!("assets/fix.png"),
    ])
}
pub fn for_directory(name: &str) -> Result<Files> {
    named("ronin-dodge", name)
}
pub fn named(template: &str, name: &str) -> Result<Files> {
    let mut files = match template {
        "ronin-dodge" => ronin_dodge(),
        "caravan-pass" => {
            crate::wdoc::Document::read(include_bytes!("../../../examples/Caravan-Pass.wdoc"))?
                .projection()
        }
        _ => anyhow::bail!(
            "unknown template {template}. Available templates are ronin-dodge and caravan-pass"
        ),
    };
    let mut project = Project::read(&files)?;
    let mut id: String = name
        .to_ascii_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect();
    if !id.starts_with(|c: char| c.is_ascii_lowercase()) {
        id.insert_str(0, "game_");
    }
    id.truncate(16);
    project.id = id;
    let mut config = serde_json::to_vec_pretty(&project)?;
    config.push(b'\n');
    files.insert("pixelronin.json".into(), config);
    crate::graphics::seed(&mut files)?;
    Ok(files)
}
