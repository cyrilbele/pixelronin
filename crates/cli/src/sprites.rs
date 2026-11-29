use crate::{done, Reply};
use anyhow::{Context, Result};
use clap::{Args, Subcommand, ValueEnum};
use pixelronin_kit::{
    graphics::{self, Kind, Operation},
    studio::{Changes, Session},
    workspace,
};
use serde_json::json;
use std::{
    io::{self, IsTerminal, Write},
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

#[derive(Clone, ValueEnum)]
pub enum Type {
    Sprite,
    Background,
}
#[derive(Args)]
pub struct Frame {
    /// Resource and animation identifiers from sprites list.
    id: String,
    animation: String,
    /// Frames are numbered from 1 in the CLI and Studio.
    frame: u16,
}
#[derive(Subcommand)]
pub enum Action {
    /// List resources, dimensions, animations, timing and frame counts.
    List,
    /// Save named resources sliced from an older Ronin Dodge atlas.
    Migrate,
    /// Create a sprite or a screen-sized background.
    New {
        name: String,
        #[arg(long, value_enum, default_value = "sprite")]
        kind: Type,
        #[arg(long)]
        width: Option<u16>,
        #[arg(long)]
        height: Option<u16>,
        #[arg(long)]
        animation: Option<String>,
        #[arg(long)]
        frames: Option<u16>,
        #[arg(long)]
        fps: Option<u16>,
    },
    /// Add an animation with blank full-size frames.
    AddAnimation {
        id: String,
        name: String,
        #[arg(long)]
        frames: u16,
        #[arg(long, default_value_t = 8)]
        fps: u16,
    },
    /// Set the frame rate and whether the animation repeats.
    Timing {
        id: String,
        animation: String,
        #[arg(long)]
        fps: u16,
        #[arg(long)]
        once: bool,
    },
    /// Set one pixel to #RRGGBB or transparent.
    Paint {
        #[command(flatten)]
        target: Frame,
        x: u16,
        y: u16,
        color: String,
    },
    /// Flood-fill a connected region of the current color.
    Fill {
        #[command(flatten)]
        target: Frame,
        x: u16,
        y: u16,
        color: String,
    },
    /// Replace a whole frame with a PNG of the resource's exact size.
    Import {
        #[command(flatten)]
        target: Frame,
        png: PathBuf,
    },
    /// Export one frame as a transparent PNG.
    Export {
        #[command(flatten)]
        target: Frame,
        #[arg(long)]
        out: PathBuf,
    },
    /// Read one full-frame pixel as RGBA.
    Sample {
        #[command(flatten)]
        target: Frame,
        x: u16,
        y: u16,
    },
    /// Play the clip in a terminal or return a timed frame sequence with --json.
    Play {
        id: String,
        animation: String,
        #[arg(long,default_value_t=1,value_parser=clap::value_parser!(u16).range(1..))]
        cycles: u16,
    },
    /// Export a playable animated PNG with the clip's frame rate and loop setting.
    Preview {
        id: String,
        animation: String,
        #[arg(long)]
        out: PathBuf,
    },
}
pub fn run(project: &Path, action: Action, json_output: bool) -> Result<Reply> {
    let cache = PathBuf::from(std::env::var_os("HOME").context("missing user home directory")?)
        .join("Library/Caches/org.pixelronin.studio/Projects");
    let mut session = Session::open(project, &cache)?;
    let version = session.info()?.version.to_owned();
    let mut files = session.draft(&Changes::new())?;
    let before = files.clone();
    session.sync_graphics(&mut files)?;
    if let Action::Sample {
        target: Frame {
            id,
            animation,
            frame,
        },
        x,
        y,
    } = &action
    {
        let lib = graphics::seed(&mut files)?;
        let r = lib.resource(id)?;
        let a = r.animation(animation)?;
        anyhow::ensure!(
            *x < r.width && *y < r.height,
            "pixel is outside the full frame"
        );
        let pixels = graphics::frame_pixels(&files, r, a, *frame)?;
        let offset = (usize::from(*y) * usize::from(r.width) + usize::from(*x)) * 4;
        let color = &pixels[offset..offset + 4];
        return Ok(done(
            "sprites",
            json!({"id":id,"animation":animation,"frame":frame,"x":x,"y":y,"rgba":color}),
            format!("#{color}", color = hex::encode(color)),
        ));
    }
    if let Action::Play {
        id,
        animation,
        cycles,
    } = &action
    {
        let lib = graphics::seed(&mut files)?;
        let r = lib.resource(id)?;
        let a = r.animation(animation)?;
        let paths = (1..=a.frames)
            .map(|n| r.frame_path(a, n))
            .collect::<Result<Vec<_>>>()?;
        if !json_output && io::stdout().is_terminal() {
            let frames = (1..=a.frames)
                .map(|f| graphics::frame_pixels(&files, r, a, f))
                .collect::<Result<Vec<_>>>()?;
            let step = usize::from(r.width)
                .div_ceil(64)
                .max(usize::from(r.height).div_ceil(36));
            let mut stdout = io::stdout().lock();
            let mut lines = 0;
            for _ in 0..*cycles {
                for (i, pixels) in frames.iter().enumerate() {
                    let start = Instant::now();
                    if lines > 0 {
                        write!(stdout, "\x1b[{lines}A")?;
                    }
                    writeln!(
                        stdout,
                        "{} / {}   Frame {} / {}   {} FPS   ",
                        r.name,
                        a.name,
                        i + 1,
                        a.frames,
                        a.fps
                    )?;
                    lines = 1;
                    let color = |x, y| {
                        let at = (y * usize::from(r.width) + x) * 4;
                        if pixels[at + 3] == 0 {
                            [36, 38, 44]
                        } else {
                            [pixels[at], pixels[at + 1], pixels[at + 2]]
                        }
                    };
                    for y in (0..usize::from(r.height)).step_by(step * 2) {
                        for x in (0..usize::from(r.width)).step_by(step) {
                            let [r1, g1, b1] = color(x, y);
                            let [r2, g2, b2] = color(x, (y + step).min(usize::from(r.height) - 1));
                            write!(stdout, "\x1b[38;2;{r1};{g1};{b1};48;2;{r2};{g2};{b2}m▀")?;
                        }
                        writeln!(stdout, "\x1b[0m")?;
                        lines += 1;
                    }
                    stdout.flush()?;
                    std::thread::sleep(
                        Duration::from_secs_f64(1.0 / f64::from(a.fps))
                            .saturating_sub(start.elapsed()),
                    );
                }
            }
        }
        return Ok(done(
            "sprites",
            json!({"id":id,"animation":animation,"frames":paths,"fps":a.fps,"loop":a.looping,"cycles":cycles}),
            format!(
                "{} / {} · {} frames at {} FPS",
                r.name, a.name, a.frames, a.fps
            ),
        ));
    }
    let mut png = None;
    let mut write = true;
    let mut output = None;
    let op = match action {
        Action::Sample { .. } | Action::Play { .. } => unreachable!(),
        Action::List => {
            write = false;
            Operation::List
        }
        Action::Migrate => Operation::List,
        Action::New {
            name,
            kind,
            width,
            height,
            animation,
            frames,
            fps,
        } => Operation::Create {
            name,
            kind: match kind {
                Type::Sprite => Kind::Sprite,
                Type::Background => Kind::Background,
            },
            width,
            height,
            animation,
            frames,
            fps,
        },
        Action::AddAnimation {
            id,
            name,
            frames,
            fps,
        } => Operation::AddAnimation {
            id,
            name,
            frames,
            fps,
        },
        Action::Timing {
            id,
            animation,
            fps,
            once,
        } => Operation::Timing {
            id,
            animation,
            fps,
            looping: !once,
        },
        Action::Paint {
            target:
                Frame {
                    id,
                    animation,
                    frame,
                },
            x,
            y,
            color,
        } => Operation::Paint {
            id,
            animation,
            frame,
            x,
            y,
            color,
            fill: false,
        },
        Action::Fill {
            target:
                Frame {
                    id,
                    animation,
                    frame,
                },
            x,
            y,
            color,
        } => Operation::Paint {
            id,
            animation,
            frame,
            x,
            y,
            color,
            fill: true,
        },
        Action::Import {
            target:
                Frame {
                    id,
                    animation,
                    frame,
                },
            png: path,
        } => {
            png = Some(workspace::read_bounded(&path, 10_000_000)?);
            Operation::Import {
                id,
                animation,
                frame,
            }
        }
        Action::Export {
            target:
                Frame {
                    id,
                    animation,
                    frame,
                },
            out,
        } => {
            output = Some((out, id, animation, Some(frame)));
            write = false;
            Operation::List
        }
        Action::Preview { id, animation, out } => {
            output = Some((out, id, animation, None));
            write = false;
            Operation::List
        }
    };
    let lib = graphics::operate(&mut files, &op, png.as_deref())?;
    if let Some((out, id, anim, frame)) = output {
        let r = lib.resource(&id)?;
        let a = r.animation(&anim)?;
        let data = match frame {
            Some(f) => files[&r.frame_path(a, f)?].clone(),
            None => graphics::preview(&files, r, a)?,
        };
        workspace::write_atomic(&out, &data)?;
        return Ok(done(
            "sprites",
            json!({"path":out,"animation":anim,"frames":frame.map_or(a.frames,|_|1),"bytes":data.len()}),
            format!("Exported {}", out.display()),
        ));
    }
    if write {
        let updates = files
            .iter()
            .filter(|(k, v)| before.get(*k) != Some(v))
            .map(|(k, v)| (k.clone(), Some(v.clone())))
            .collect();
        session.save(&version, &updates)?;
    }
    let mut lines = Vec::new();
    for r in &lib.resources {
        let kind = if r.kind == Kind::Background {
            "Background"
        } else {
            "Sprite"
        };
        lines.push(format!(
            "{kind}  {}  {} × {}  [{}]",
            r.name, r.width, r.height, r.id
        ));
        for a in &r.animations {
            lines.push(format!(
                "  {}  {} frames  {} FPS  [{}]",
                a.name, a.frames, a.fps, a.id
            ));
        }
    }
    if lines.is_empty() {
        lines.push("No graphics resources yet.".into());
    }
    Ok(done(
        "sprites",
        json!({"library":lib,"revision":session.info()?.revision,"version":session.info()?.version}),
        lines.join("\n"),
    ))
}
