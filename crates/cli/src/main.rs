mod machine;
mod native;
mod web;
use anyhow::{ensure, Context, Result};
use clap::{Parser, Subcommand};
use machine::{Machine, Stats};
use pixelronin_core::{hash, Cartridge, CHIPS, HEIGHT, PACKAGE_LIMIT, PROFILE, WIDTH};
use pixelronin_kit::{build, docs, export, replay::Replay, template, workspace};
use serde_json::{json, Value};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    process::ExitCode,
};

#[derive(Parser)]
#[command(
    name = "pixelronin",
    version,
    about = "New games. Legendary hardware. SDK C pour Neo Geo.",
    after_help = "Manuel embarqué : pixelronin docs search <mots>"
)]
struct Args {
    /// Émettre un document JSON versionné sur stdout.
    #[arg(long, global = true)]
    json: bool,
    /// Dossier du projet WDoc.
    #[arg(long, global = true, default_value = ".")]
    project: PathBuf,
    #[command(subcommand)]
    command: Cmd,
}
#[derive(Subcommand)]
enum Cmd {
    /// Créer un projet C et son archive WDoc.
    New {
        directory: PathBuf,
        #[arg(long, default_value = "ronin-dodge")]
        template: String,
    },
    /// Ouvrir un projet WDoc dans un nouveau dossier.
    Open {
        archive: PathBuf,
        directory: PathBuf,
    },
    /// Enregistrer la projection de travail dans game.wdoc.
    Save,
    /// Afficher les révisions WDoc archivées.
    History,
    /// Restaurer une révision dans un nouveau dossier.
    Restore {
        revision: String,
        directory: PathBuf,
    },
    /// Compiler le projet et publier un paquet ROM reproductible.
    Build,
    /// Ouvrir la fenêtre macOS et jouer au dernier build.
    Play {
        #[arg(long)]
        cart: Option<PathBuf>,
        #[arg(long)]
        mute: bool,
        #[arg(long, conflicts_with = "record")]
        replay: Option<PathBuf>,
        #[arg(long)]
        record: Option<PathBuf>,
        #[arg(long,value_parser=clap::value_parser!(u32).range(1..))]
        frames: Option<u32>,
    },
    /// Générer un lecteur HTML hors ligne, avec son module WASM et sa ROM.
    Web {
        #[arg(long)]
        cart: Option<PathBuf>,
        #[arg(long, default_value = "pixelronin.html")]
        out: PathBuf,
    },
    /// Émuler un nombre exact d’images et écrire une capture PNG.
    Render {
        #[arg(long)]
        cart: Option<PathBuf>,
        #[arg(long,default_value_t=120,value_parser=clap::value_parser!(u32).range(1..=10_000_000))]
        frame: u32,
        #[arg(long)]
        replay: Option<PathBuf>,
        #[arg(long, default_value = "frame.png")]
        out: PathBuf,
    },
    /// Lire l’inventaire, les empreintes et le rapport du compilateur.
    Inspect {
        #[arg(long)]
        cart: Option<PathBuf>,
    },
    /// Vérifier la cartouche et mesurer le budget de la scène en émulation.
    Check {
        #[arg(long)]
        cart: Option<PathBuf>,
        #[arg(long)]
        hardware: bool,
        #[arg(long,default_value_t=120,value_parser=clap::value_parser!(u32).range(1..=10_000_000))]
        frames: u32,
        #[arg(long)]
        replay: Option<PathBuf>,
    },
    /// Exporter les puces, un fichier NeoSD ou une vérification MAME.
    Export {
        #[arg(long)]
        cart: Option<PathBuf>,
        #[arg(long)]
        target: String,
        #[arg(long)]
        out: Option<PathBuf>,
    },
    /// Lire et rechercher le manuel Markdown, même hors d’un projet.
    Docs {
        #[command(subcommand)]
        action: Option<DocCmd>,
    },
    /// Vérifier la présence des outils locaux.
    Doctor,
}
#[derive(Subcommand)]
enum DocCmd {
    /// Lister les pages du manuel.
    List,
    /// Chercher dans le texte complet, les titres et les mots-clés.
    Search {
        #[arg(required=true,num_args=1..)]
        words: Vec<String>,
    },
    /// Afficher le Markdown original d’une page.
    Show { id: String },
    /// Copier toutes les pages Markdown dans un nouveau dossier.
    Export { directory: PathBuf },
}
struct Reply {
    cmd: &'static str,
    data: Value,
    human: String,
    code: u8,
}
fn done(cmd: &'static str, data: Value, human: impl Into<String>) -> Reply {
    Reply {
        cmd,
        data,
        human: human.into(),
        code: 0,
    }
}
struct Game {
    data: Vec<u8>,
    cart: Cartridge,
    sha: String,
    build: Option<PathBuf>,
}
fn load(root: &Path, cart: &Option<PathBuf>) -> Result<Game> {
    let dir = if cart.is_some() {
        None
    } else {
        Some(build::current(root)?)
    };
    let path = cart
        .clone()
        .unwrap_or_else(|| dir.as_ref().unwrap().join("game.zip"));
    let data = workspace::read_bounded(&path, PACKAGE_LIMIT)?;
    let cart = Cartridge::decode(&data)?;
    let sha = hash(&data);
    Ok(Game {
        data,
        cart,
        sha,
        build: dir,
    })
}
fn replay(path: &Option<PathBuf>, game: &Game) -> Result<Replay> {
    match path {
        Some(p) => Replay::read(&workspace::read_bounded(p, 1_048_576)?, &game.sha),
        None => Ok(Replay::default()),
    }
}
fn watched(m: &mut Machine, game: &Game) -> Result<BTreeMap<String, u16>> {
    let mut result = BTreeMap::new();
    if let Some(dir) = &game.build {
        let map: BTreeMap<String, u32> = serde_json::from_slice(&workspace::read_bounded(
            &dir.join("symbols.json"),
            1_000_000,
        )?)?;
        for name in [
            "game_scene",
            "game_score",
            "game_best",
            "game_x",
            "game_y",
            "game_tick",
        ] {
            if let Some(&addr) = map.get(name) {
                if (0x100000..0x10ffff).contains(&addr) {
                    result.insert(name.into(), m.word(addr)?);
                }
            }
        }
    }
    Ok(result)
}
fn png_bytes(rgba: &[u8]) -> Result<Vec<u8>> {
    let mut out = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut out, WIDTH as u32, HEIGHT as u32);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        encoder.write_header()?.write_image_data(rgba)?;
    }
    Ok(out)
}
fn run(args: Args) -> Result<Reply> {
    let root = &args.project;
    match args.command {
        Cmd::New {
            directory,
            template: name,
        } => {
            ensure!(
                name == "ronin-dodge",
                "unknown template {name}; available: ronin-dodge"
            );
            let destination = root.join(directory);
            let files = template::for_directory(
                destination
                    .file_name()
                    .and_then(|v| v.to_str())
                    .context("choose a project folder name")?,
            )?;
            workspace::create(&destination, &files)?;
            Ok(done(
                "new",
                json!({"directory":destination,"archive":destination.join(workspace::ARCHIVE),"template":name}),
                format!(
                    "Projet créé dans {}\nOuvrez ce dossier puis lancez pixelronin build.",
                    destination.display()
                ),
            ))
        }
        Cmd::Open { archive, directory } => {
            workspace::open(&archive, &directory)?;
            Ok(done(
                "open",
                json!({"source":archive,"directory":directory}),
                format!("Projet ouvert dans {}", directory.display()),
            ))
        }
        Cmd::Save => {
            let s = workspace::save(root)?;
            Ok(done(
                "save",
                json!({"changed":s.changed,"revision":s.revision}),
                format!("WDoc enregistré · {}", s.revision),
            ))
        }
        Cmd::History => {
            let history = workspace::read(root)?.history()?;
            let rows: Vec<_> = history
                .iter()
                .map(|(id, date)| json!({"id":id,"date":date}))
                .collect();
            let human = history
                .iter()
                .map(|(id, date)| format!("{date}  {id}"))
                .collect::<Vec<_>>()
                .join("\n");
            Ok(done("history", json!({"revisions":rows}), human))
        }
        Cmd::Restore {
            revision,
            directory,
        } => {
            workspace::checkout_revision(root, &revision, &directory)?;
            Ok(done(
                "restore",
                json!({"revision":revision,"directory":directory}),
                format!("Révision restaurée dans {}", directory.display()),
            ))
        }
        Cmd::Build => {
            let b = build::build(root)?;
            let msg = format!(
                "{} · {}\n{}",
                if b.cache_hit {
                    "Build en cache"
                } else {
                    "Compilation réussie"
                },
                PROFILE,
                b.package.display()
            );
            Ok(done("build", serde_json::to_value(&b)?, msg))
        }
        Cmd::Play {
            cart,
            mute,
            frames,
            replay: path,
            record,
        } => {
            let g = load(root, &cart)?;
            let inputs = if path.is_some() {
                Some(replay(&path, &g)?)
            } else {
                None
            };
            let mut session = native::play(
                &g.data,
                &g.cart.manifest.title,
                frames,
                mute,
                inputs.as_ref(),
                record.is_some(),
            )?;
            if let (Some(p), Some(r)) = (&record, session.recorded.take()) {
                workspace::write_atomic(p, &serde_json::to_vec_pretty(&r)?)?;
            }
            Ok(done(
                "play",
                json!({"sha256":g.sha,"session":session,"recorded":record}),
                format!(
                    "{} · {} images",
                    g.cart.manifest.title, session.emulated_frames
                ),
            ))
        }
        Cmd::Web { cart, out } => {
            let g = load(root, &cart)?;
            web::write(&g.data, &out)?;
            Ok(done(
                "web",
                json!({"path":out,"cartridge_sha256":g.sha}),
                format!("Lecteur hors ligne prêt · {}", out.display()),
            ))
        }
        Cmd::Inspect { cart } => {
            let g = load(root, &cart)?;
            let report = match &g.build {
                Some(d) => Some(serde_json::from_slice::<Value>(&workspace::read_bounded(
                    &d.join("report.json"),
                    1_000_000,
                )?)?),
                None => None,
            };
            let mut human = format!(
                "{} ({}) · {}\nSHA-256  {}",
                g.cart.manifest.title, g.cart.manifest.id, PROFILE, g.sha
            );
            for (n, s) in CHIPS {
                human.push_str(&format!(
                    "\n{n:10} {s:8} octets  {}",
                    g.cart.manifest.chips[n]
                ));
            }
            Ok(done(
                "inspect",
                json!({"manifest":g.cart.manifest,"package_bytes":g.data.len(),"package_sha256":g.sha,"build_report":report}),
                human,
            ))
        }
        Cmd::Render {
            cart,
            frame,
            replay: path,
            out,
        } => {
            let g = load(root, &cart)?;
            let replay = replay(&path, &g)?;
            let mut m = Machine::new(&g.data)?;
            for f in 1..=frame {
                m.step(replay.buttons(f))?;
            }
            let rgba = m.pixels()?;
            let digest = hash(rgba);
            workspace::write_atomic(&out, &png_bytes(rgba)?)?;
            Ok(done(
                "render",
                json!({"path":out,"frame":frame,"width":WIDTH,"height":HEIGHT,"rgba_sha256":digest,"cartridge_sha256":g.sha,"stats":m.stats()?,"ram":watched(&mut m,&g)?}),
                format!("Image {frame} · {}\nRGBA SHA-256  {digest}", out.display()),
            ))
        }
        Cmd::Check {
            cart,
            hardware,
            frames,
            replay: path,
        } => {
            let g = load(root, &cart)?;
            let record = replay(&path, &g)?;
            let mut findings = Vec::new();
            let mut diagnostics = Value::Null;
            let mut summary = String::new();
            let mut fail = false;
            if hardware {
                let mut m = Machine::new(&g.data)?;
                let mut peak = Stats::default();
                let mut max_running = 0;
                let mut global_columns = 0;
                let mut global_frame = 0;
                let mut palettes = 0;
                let mut busy_frame = 0;
                let mut busy_pc = 0;
                let mut first_reset = None;
                let mut first_bank_frame = None;
                let mut sound_peak = 0;
                let mut st = Stats::default();
                for f in 1..=frames {
                    m.step(record.buttons(f))?;
                    st = m.stats()?;
                    if st.peak_columns > peak.peak_columns {
                        peak = st.clone();
                    }
                    if st.enabled_sprite_columns > global_columns {
                        global_columns = st.enabled_sprite_columns;
                        global_frame = f;
                    }
                    palettes = palettes.max(st.populated_palettes);
                    if st.non_stopped_cycles > max_running {
                        max_running = st.non_stopped_cycles;
                        busy_frame = f;
                        busy_pc = st.pc;
                    }
                    if st.watchdog_resets > 0 && first_reset.is_none() {
                        first_reset = Some(f);
                    }
                    if st.unsupported_bank_writes > 0 && first_bank_frame.is_none() {
                        first_bank_frame = Some(f);
                    }
                    for s in m.sound()? {
                        sound_peak = sound_peak.max(s.unsigned_abs());
                    }
                }
                if peak.peak_columns > 96 {
                    findings.push(json!({"severity":"warning","kind":"sprite_line_limit","frame":peak.frame,"y":peak.scanline,"columns":peak.peak_columns,"limit":96}));
                }
                if st.watchdog_resets > 0 {
                    fail = true;
                    findings.push(json!({"severity":"error","kind":"watchdog_reset","count":st.watchdog_resets,"first_frame":first_reset}));
                }
                if let Some(frame) = first_bank_frame {
                    fail = true;
                    findings.push(json!({"severity":"error","kind":"unsupported_bank_select","count":st.unsupported_bank_writes,
                        "first_frame":frame,"address":st.first_bank_address,"pc":st.first_bank_pc}));
                }
                let static_build = match &g.build {
                    Some(d) => {
                        let v: Value = serde_json::from_slice(&workspace::read_bounded(
                            &d.join("report.json"),
                            1_000_000,
                        )?)?;
                        json!({
                            "program_bytes": v["program_bytes"],
                            "ram_static_bytes": v["ram_static_bytes"],
                            "stack_top": v["ram_stack_boundary"],
                            "sprites": v["sprites"],
                            "fix": v["fix"]
                        })
                    }
                    None => Value::Null,
                };
                diagnostics = json!({
                    "frames": frames,
                    "work_ram_capacity": 65536,
                    "vram_capacity": 69632,
                    "build_resources": static_build,
                    "chip_bytes": CHIPS.iter().copied().collect::<BTreeMap<_,_>>(),
                    "max_enabled_sprite_columns": global_columns,
                    "global_columns_frame": global_frame,
                    "sprite_column_capacity": 381,
                    "max_populated_palettes": palettes,
                    "palettes_per_bank": 256,
                    "max_cpu_frame": busy_frame,
                    "end_pc_at_max_cpu": busy_pc,
                    "max_sprite_columns_per_line": peak.peak_columns,
                    "peak_frame": peak.frame,
                    "peak_y": peak.scanline,
                    "max_non_stopped_cpu_cycles": max_running,
                    "frame_cpu_cycles_nominal": 202752,
                    "audio_peak_i16": sound_peak,
                    "last_frame": st,
                    "ram": watched(&mut m,&g)?,
                    "rgba_sha256": hash(m.pixels()?)
                });
                summary = format!(
                    "\nÉmulation MVS · {frames} images · {} colonnes sur la ligne {} (image {}) · {} resets watchdog",
                    peak.peak_columns, peak.scanline, peak.frame, st.watchdog_resets
                );
                if let Some(frame) = first_bank_frame {
                    summary.push_str(&format!("\nSélection de banque sans puce P2 à l’image {frame}, adresse {:#08x}, PC {:#08x}", st.first_bank_address, st.first_bank_pc));
                }
            }
            let status = if fail {
                "FAIL"
            } else if findings.is_empty() {
                "PASS"
            } else {
                "WARNING"
            };
            let mut r = done(
                "check",
                json!({"status":status,"physical_aes":"NOT TESTED","physical_mvs":"NOT TESTED","cartridge_sha256":g.sha,"diagnostics":diagnostics,"findings":findings}),
                format!("{status} · {PROFILE}{summary}\nConsole physique AES / MVS · NOT TESTED"),
            );
            if fail {
                r.code = 3;
            }
            Ok(r)
        }
        Cmd::Export { cart, target, out } => {
            let g = load(root, &cart)?;
            let filename = format!(
                "{}-{}.{}",
                g.cart.manifest.id,
                target,
                if target == "neosd" { "neo" } else { "zip" }
            );
            let out = out.unwrap_or_else(|| PathBuf::from(filename));
            export::export(&g.data, &target, &out)?;
            let sha = hash(&workspace::read_bounded(&out, 8_000_000)?);
            Ok(done(
                "export",
                json!({"target":target,"path":out,"sha256":sha}),
                format!("Export {target} · {}\nSHA-256  {sha}", out.display()),
            ))
        }
        Cmd::Docs { action } => match action.unwrap_or(DocCmd::List) {
            DocCmd::List => {
                let pages: Vec<_> = docs::PAGES
                    .iter()
                    .map(|p| json!({"id":p.id,"title":p.title()}))
                    .collect();
                let mut msg = String::from("Manuel PixelRonin\n");
                for p in docs::PAGES {
                    msg.push_str(&format!("\n  {:16} {}", p.id, p.title()));
                }
                msg.push_str("\n\npixelronin docs show <page>\npixelronin docs search <mots>\npixelronin docs export <dossier>");
                Ok(done("docs", json!({"pages":pages}), msg))
            }
            DocCmd::Show { id } => {
                let p = docs::PAGES
                    .iter()
                    .find(|p| p.id == id)
                    .with_context(|| format!("page inconnue {id}; lancez pixelronin docs"))?;
                Ok(done(
                    "docs",
                    json!({"id":id,"markdown":p.markdown}),
                    p.markdown.trim_end(),
                ))
            }
            DocCmd::Export { directory } => {
                workspace::publish_directory(&directory, |stage| {
                    for page in docs::PAGES {
                        std::fs::write(stage.join(format!("{}.md", page.id)), page.markdown)?;
                    }
                    std::fs::write(stage.join("README.md"), docs::markdown_index())?;
                    Ok(())
                })?;
                Ok(done(
                    "docs",
                    json!({"directory":directory,"count":docs::PAGES.len(),"index":"README.md"}),
                    format!(
                        "{} pages Markdown dans {}",
                        docs::PAGES.len(),
                        directory.display()
                    ),
                ))
            }
            DocCmd::Search { words } => {
                let query = words.join(" ");
                let results = docs::search(&query);
                let msg = if results.is_empty() {
                    format!("Aucun résultat pour « {query} ».")
                } else {
                    results
                        .iter()
                        .map(|r| {
                            format!("{} · {} (ligne {})\n  {}", r.id, r.title, r.line, r.excerpt)
                        })
                        .collect::<Vec<_>>()
                        .join("\n\n")
                };
                Ok(done("docs", json!({"query":query,"results":results}), msg))
            }
        },
        Cmd::Doctor => {
            let tc = build::toolchain()?;
            let mut m = String::new();
            for (k, v) in [
                ("Architecture", std::env::consts::ARCH),
                ("Cible hôte", std::env::consts::OS),
                ("Toolchain", tc.to_str().unwrap_or("?")),
                ("Cartouche", PROFILE),
            ] {
                m.push_str(&format!("{k:14} {v}\n"));
            }
            Ok(done(
                "doctor",
                json!({
                    "version": env!("CARGO_PKG_VERSION"),
                    "arch": std::env::consts::ARCH,
                    "os": std::env::consts::OS,
                    "toolchain": tc,
                    "kernel_sha256": hash(machine::KERNEL),
                    "manual_pages": docs::PAGES.len()
                }),
                m.trim_end(),
            ))
        }
    }
}
fn main() -> ExitCode {
    let args = match Args::try_parse() {
        Ok(v) => v,
        Err(e) => {
            let code = e.exit_code();
            if code != 0 && std::env::args_os().any(|v| v == "--json") {
                println!(
                    "{}",
                    json!({"schema":1,"ok":false,"error":e.to_string(),"code":code})
                );
            } else {
                let _ = e.print();
            }
            return ExitCode::from(code as u8);
        }
    };
    let machine_readable = args.json;
    match run(args) {
        Ok(r) => {
            if machine_readable {
                println!(
                    "{}",
                    json!({"schema":1,"ok":r.code==0,"command":r.cmd,"data":r.data})
                );
            } else {
                println!("{}", r.human);
            }
            ExitCode::from(r.code)
        }
        Err(e) => {
            if machine_readable {
                println!(
                    "{}",
                    json!({"schema":1,"ok":false,"error":format!("{e:#}"),"code":1})
                );
            } else {
                eprintln!("PixelRonin · {e:#}");
            }
            ExitCode::FAILURE
        }
    }
}
