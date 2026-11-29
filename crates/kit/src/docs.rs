use serde::Serialize;
use unicode_normalization::{char::is_combining_mark, UnicodeNormalization};

pub struct Page {
    pub id: &'static str,
    pub markdown: &'static str,
    pub tags: &'static str,
}
macro_rules! page {
    ($id:literal,$tags:literal) => {
        Page {
            id: $id,
            markdown: include_str!(concat!("../../../docs/guide/", $id, ".md")),
            tags: $tags,
        }
    };
}
pub static PAGES: &[Page] = &[
    page!(
        "installation",
        "installer offline hors ligne doctor toolchain GCC"
    ),
    page!(
        "demarrage",
        "quickstart tutoriel new build play premier jeu"
    ),
    page!(
        "commandes",
        "CLI options commandes JSON flags code retour export docs"
    ),
    page!(
        "projets-wdoc",
        "sauvegarder révision conflit archive historique open save restore"
    ),
    page!(
        "sdk-c",
        "api fonctions collision input score C VBlank RNG scene audio"
    ),
    page!(
        "graphismes",
        "palette sprite png tile atlas couleurs tuiles alpha transparence déduplication FIX"
    ),
    page!(
        "lecture",
        "macOS wasm web clavier manette frame replay capture audio navigateur"
    ),
    page!(
        "lecteur-intel",
        "Mac Intel x86_64 Rosetta lecture émulation binaire cartouche"
    ),
    page!(
        "cartouche",
        "export ROM P1 C1 C2 S1 M1 V1 banks NeoSD flashcart format"
    ),
    page!(
        "validation",
        "diagnostics hardware timing cycles limites RAM VRAM scanline tests"
    ),
    page!(
        "mame",
        "émulateur indépendant BIOS hardware console physique oracle AES MVS"
    ),
    page!(
        "machine",
        "ABI framebuffer audio VBlank horloge replay WASM noyau hôte"
    ),
    page!(
        "developpement",
        "build Rust WASM compilation code source outils"
    ),
    page!(
        "licences",
        "sources copyright GCC LGPL MAME redistribution BIOS notices"
    ),
];
impl Page {
    pub fn title(&self) -> &str {
        self.markdown
            .lines()
            .next()
            .unwrap()
            .trim_start_matches("# ")
    }
}
fn normalize(s: &str) -> String {
    s.nfd()
        .filter(|c| !is_combining_mark(*c))
        .flat_map(char::to_lowercase)
        .collect::<String>()
        .replace('œ', "oe")
        .replace('æ', "ae")
        .replace('’', "'")
}
pub fn markdown_index() -> String {
    let mut index = String::from("# Manuel PixelRonin\n\n");
    for page in PAGES {
        index.push_str(&format!("- [{}]({}.md)\n", page.title(), page.id));
    }
    index
}
fn excerpt(line: &str, terms: &[&str]) -> String {
    const WIDTH: usize = 170;
    let line = line.trim_start_matches('#').trim();
    let characters: Vec<_> = line.chars().collect();
    if characters.len() <= WIDTH {
        return line.into();
    }
    let normalized = normalize(line);
    let first = terms
        .iter()
        .filter_map(|term| normalized.find(term))
        .min()
        .unwrap_or(0);
    // Match offsets in normalized UTF-8 can differ from the spelling in the manual.
    let mut bytes = 0;
    let matched = characters
        .iter()
        .position(|c| {
            bytes += normalize(&c.to_string()).len();
            bytes > first
        })
        .unwrap_or(0);
    let start = matched
        .saturating_sub(WIDTH / 3)
        .min(characters.len() - WIDTH);
    let mut result = String::new();
    if start > 0 {
        result.push('…');
    }
    result.extend(&characters[start..start + WIDTH]);
    if start + WIDTH < characters.len() {
        result.push('…');
    }
    result
}
#[derive(Serialize)]
pub struct Hit {
    pub id: &'static str,
    pub title: &'static str,
    pub line: usize,
    pub excerpt: String,
    #[serde(skip)]
    score: usize,
}
pub fn search(query: &str) -> Vec<Hit> {
    let query = normalize(query);
    let terms: Vec<_> = query.split_whitespace().collect();
    if terms.is_empty() {
        return Vec::new();
    }
    let mut hits = Vec::new();
    for p in PAGES {
        let title = normalize(p.title());
        let tags = normalize(p.tags);
        let text = normalize(p.markdown);
        if !terms
            .iter()
            .all(|t| text.contains(t) || tags.contains(t) || p.id.contains(t))
        {
            continue;
        }
        let (line, matched_line) = p
            .markdown
            .lines()
            .enumerate()
            .filter(|(_, l)| !l.is_empty() && !l.starts_with("```"))
            .max_by_key(|(i, l)| {
                let l = normalize(l);
                (
                    terms.iter().filter(|&&t| l.contains(t)).count(),
                    l.contains(&query),
                    std::cmp::Reverse(*i),
                )
            })
            .unwrap();
        let score = terms
            .iter()
            .map(|t| {
                20 * usize::from(title.contains(t))
                    + 10 * usize::from(p.id.contains(t))
                    + 5 * usize::from(tags.contains(t))
                    + text.matches(t).count().min(5)
            })
            .sum();
        hits.push(Hit {
            id: p.id,
            title: p.title(),
            line: line + 1,
            excerpt: excerpt(matched_line, &terms),
            score,
        });
    }
    hits.sort_by(|a, b| b.score.cmp(&a.score).then(a.id.cmp(b.id)));
    hits
}
