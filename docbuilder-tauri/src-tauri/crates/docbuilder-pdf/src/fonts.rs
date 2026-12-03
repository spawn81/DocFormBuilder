//! Scelta dei font per il testo nuovo: font del computer (se si possono incorporare) e famiglie libere incluse.
//!
//! Ordine di preferenza per ogni stile richiesto: lo stesso font installato, la famiglia libera con le stesse
//! misure (Carlito per Calibri, Caladea per Cambria, Liberation per Arial e Times), Liberation Sans o Serif.
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

/// Arial Narrow ha circa l'82% della larghezza di Arial.
pub const NARROW_SCALE: f64 = 0.82;

const BUNDLED: [(&str, [&[u8]; 4]); 4] = [
    (
        "LiberationSans",
        [
            include_bytes!("../fonts/LiberationSans-Regular.ttf"),
            include_bytes!("../fonts/LiberationSans-Italic.ttf"),
            include_bytes!("../fonts/LiberationSans-Bold.ttf"),
            include_bytes!("../fonts/LiberationSans-BoldItalic.ttf"),
        ],
    ),
    (
        "LiberationSerif",
        [
            include_bytes!("../fonts/LiberationSerif-Regular.ttf"),
            include_bytes!("../fonts/LiberationSerif-Italic.ttf"),
            include_bytes!("../fonts/LiberationSerif-Bold.ttf"),
            include_bytes!("../fonts/LiberationSerif-BoldItalic.ttf"),
        ],
    ),
    (
        "Carlito",
        [
            include_bytes!("../fonts/Carlito-Regular.ttf"),
            include_bytes!("../fonts/Carlito-Italic.ttf"),
            include_bytes!("../fonts/Carlito-Bold.ttf"),
            include_bytes!("../fonts/Carlito-BoldItalic.ttf"),
        ],
    ),
    (
        "Caladea",
        [
            include_bytes!("../fonts/Caladea-Regular.ttf"),
            include_bytes!("../fonts/Caladea-Italic.ttf"),
            include_bytes!("../fonts/Caladea-Bold.ttf"),
            include_bytes!("../fonts/Caladea-BoldItalic.ttf"),
        ],
    ),
];
const STYLE_NAMES: [&str; 4] = ["Regular", "Italic", "Bold", "BoldItalic"];

/// Famiglie libere incluse nel programma.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Bundled {
    LiberationSans = 0,
    LiberationSerif = 1,
    Carlito = 2,
    Caladea = 3,
}

struct Entry {
    data: &'static [u8],
    face: u32,
    base_name: String,
    bold: bool,
    italic: bool,
}

fn registry() -> &'static Mutex<Vec<Entry>> {
    static REG: OnceLock<Mutex<Vec<Entry>>> = OnceLock::new();
    REG.get_or_init(|| {
        let mut v = vec![];
        for (family, styles) in BUNDLED {
            for (i, data) in styles.iter().enumerate() {
                v.push(Entry {
                    data,
                    face: 0,
                    base_name: format!("{family}-{}", STYLE_NAMES[i]),
                    bold: i >= 2,
                    italic: i % 2 == 1,
                });
            }
        }
        Mutex::new(v)
    })
}

/// Un font utilizzabile per il testo nuovo: incluso nel programma o installato nel computer.
/// È solo un numero: i dati stanno in un registro condiviso.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Variant(u16);

impl Variant {
    pub fn bundled(family: Bundled, bold: bool, italic: bool) -> Self {
        Self(family as u16 * 4 + u16::from(bold) * 2 + u16::from(italic))
    }
    /// Liberation Sans o Serif.
    pub fn liberation(serif: bool, bold: bool, italic: bool) -> Self {
        Self::bundled(
            if serif {
                Bundled::LiberationSerif
            } else {
                Bundled::LiberationSans
            },
            bold,
            italic,
        )
    }
    fn with<R>(&self, f: impl FnOnce(&Entry) -> R) -> R {
        f(&registry().lock().unwrap()[self.0 as usize])
    }
    /// Vero se è un font installato nel computer (non incluso nel programma).
    pub fn is_installed(&self) -> bool {
        self.0 as usize >= BUNDLED.len() * 4
    }
    pub fn data(&self) -> &'static [u8] {
        self.with(|e| e.data)
    }
    /// Indice del font dentro il file (le raccolte `.ttc` ne contengono più d'uno).
    pub fn face_index(&self) -> u32 {
        self.with(|e| e.face)
    }
    pub fn base_name(&self) -> String {
        self.with(|e| e.base_name.clone())
    }
    pub fn bold(&self) -> bool {
        self.with(|e| e.bold)
    }
    pub fn italic(&self) -> bool {
        self.with(|e| e.italic)
    }
    pub fn face(&self) -> Option<ttf_parser::Face<'static>> {
        ttf_parser::Face::parse(self.data(), self.face_index()).ok()
    }
    /// Nome della risorsa font nella pagina (sempre di sei caratteri).
    pub fn resource_name(&self) -> String {
        format!("DBF{:03X}", self.0)
    }

    /// Il font migliore per il nome PostScript del font originale (`ABCDEF+ArialNarrow-Bold`).
    /// Restituisce anche il fattore di scala orizzontale.
    pub fn from_base_font(name: &str) -> (Self, f64) {
        Self::candidates(name, None, None)[0]
    }

    /// I font da provare, in ordine, per scrivere con lo stile del font originale `name`.
    /// `bold` e `italic` forzano lo stile; con `None` resta quello del font originale.
    /// Il secondo valore è la scala orizzontale da applicare.
    pub fn candidates(name: &str, bold: Option<bool>, italic: Option<bool>) -> Vec<(Self, f64)> {
        Self::candidates_with(name, bold, italic, true)
    }

    /// Come `candidates`, ma solo con i font inclusi nel programma.
    pub fn bundled_candidates(
        name: &str,
        bold: Option<bool>,
        italic: Option<bool>,
    ) -> Vec<(Self, f64)> {
        Self::candidates_with(name, bold, italic, false)
    }

    fn candidates_with(
        name: &str,
        bold: Option<bool>,
        italic: Option<bool>,
        system: bool,
    ) -> Vec<(Self, f64)> {
        let n = base_name_of(name);
        let flags = NameFlags::of(&n);
        let (b, i) = (bold.unwrap_or(flags.bold), italic.unwrap_or(flags.italic));
        let mut out: Vec<(Self, f64)> = vec![];
        let mut push = |v: Self, s: f64| {
            if !out.iter().any(|(x, _)| *x == v) {
                out.push((v, s));
            }
        };
        if system && let Some(v) = system_font(&n, b, i) {
            push(v, 1.0);
        }
        let scale = if flags.narrow { NARROW_SCALE } else { 1.0 };
        let fam = flags.free_family;
        push(Self::bundled(fam, b, i), scale);
        let serif = matches!(fam, Bundled::LiberationSerif | Bundled::Caladea);
        push(Self::liberation(serif, b, i), scale);
        push(Self::liberation(false, b, i), scale);
        out
    }
}

/// Nome del font senza il prefisso del subset (`ABCDEF+`).
fn base_name_of(name: &str) -> String {
    name.rsplit('+').next().unwrap_or(name).to_string()
}

struct NameFlags {
    bold: bool,
    italic: bool,
    narrow: bool,
    free_family: Bundled,
}

impl NameFlags {
    fn of(name: &str) -> Self {
        let n = name.to_lowercase();
        let has = |words: &[&str]| words.iter().any(|w| n.contains(w));
        let free_family = if has(&["calibri", "carlito"]) {
            Bundled::Carlito
        } else if has(&["cambria", "caladea"]) {
            Bundled::Caladea
        } else if has(&[
            "times", "serif", "minion", "georgia", "garamond", "palatino", "book",
        ]) && !has(&["sans"])
        {
            Bundled::LiberationSerif
        } else {
            Bundled::LiberationSans
        };
        Self {
            bold: has(&["bold", "black", "heavy", "semibold", "demi"]),
            italic: has(&["italic", "oblique"]),
            narrow: has(&["narrow", "condensed"]),
            free_family,
        }
    }
}

// ---------------------------------------------------------------- font installati

#[derive(Debug, Clone)]
struct Installed {
    path: PathBuf,
    face: u32,
    /// nome PostScript normalizzato (minuscolo, solo lettere e cifre)
    ps: String,
    /// famiglia normalizzata
    family: String,
    bold: bool,
    italic: bool,
    ps_name: String,
}

fn norm(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(|c| c.to_lowercase())
        .collect()
}

/// Cartelle dei font. `DOCBUILDER_FONT_DIRS` (elenco di percorsi) le sostituisce: serve ai test.
fn font_dirs() -> Vec<PathBuf> {
    if let Some(v) = std::env::var_os("DOCBUILDER_FONT_DIRS") {
        return std::env::split_paths(&v).collect();
    }
    let mut dirs = vec![];
    if cfg!(target_os = "macos") {
        dirs.push("/System/Library/Fonts".into());
        dirs.push("/System/Library/Fonts/Supplemental".into());
        dirs.push("/Library/Fonts".into());
        if let Some(h) = std::env::var_os("HOME") {
            dirs.push(PathBuf::from(h).join("Library/Fonts"));
        }
    } else if cfg!(target_os = "windows") {
        let root = std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into());
        dirs.push(PathBuf::from(root).join("Fonts"));
        if let Some(l) = std::env::var_os("LOCALAPPDATA") {
            dirs.push(PathBuf::from(l).join("Microsoft/Windows/Fonts"));
        }
    } else {
        dirs.push("/usr/share/fonts".into());
        dirs.push("/usr/local/share/fonts".into());
        if let Some(h) = std::env::var_os("HOME") {
            let h = PathBuf::from(h);
            dirs.push(h.join(".fonts"));
            dirs.push(h.join(".local/share/fonts"));
        }
    }
    dirs
}

fn walk(dir: &Path, depth: u32, out: &mut Vec<PathBuf>) {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return;
    };
    for e in rd.flatten() {
        let p = e.path();
        if p.is_dir() {
            if depth < 4 {
                walk(&p, depth + 1, out);
            }
        } else if let Some(ext) = p.extension().and_then(|x| x.to_str())
            && matches!(ext.to_ascii_lowercase().as_str(), "ttf" | "ttc")
        {
            out.push(p);
        }
    }
}

fn name_of(face: &ttf_parser::Face, id: u16) -> Option<String> {
    face.names()
        .into_iter()
        .filter(|n| n.name_id == id)
        .find_map(|n| n.to_string())
}

/// Font installati che si possono incorporare: contorni TrueType, permesso di incorporare e di usarne un sottoinsieme.
fn index() -> &'static Vec<Installed> {
    static IDX: OnceLock<Vec<Installed>> = OnceLock::new();
    IDX.get_or_init(|| {
        let mut files = vec![];
        for d in font_dirs() {
            walk(&d, 0, &mut files);
        }
        let mut out = vec![];
        for path in files {
            // i file molto grandi sono quasi sempre font orientali: inutili qui
            if std::fs::metadata(&path)
                .map(|m| m.len() > 40_000_000)
                .unwrap_or(true)
            {
                continue;
            }
            let Ok(data) = std::fs::read(&path) else {
                continue;
            };
            let count = ttf_parser::fonts_in_collection(&data).unwrap_or(1);
            for i in 0..count {
                let Ok(face) = ttf_parser::Face::parse(&data, i) else {
                    continue;
                };
                if face.tables().glyf.is_none() || !face_allows_embedding(&face) {
                    continue;
                }
                let Some(ps_name) = name_of(&face, 6) else {
                    continue;
                };
                let family = name_of(&face, 16)
                    .or_else(|| name_of(&face, 1))
                    .unwrap_or_default();
                out.push(Installed {
                    path: path.clone(),
                    face: i,
                    ps: norm(&ps_name),
                    family: norm(&family),
                    bold: face.is_bold(),
                    italic: face.is_italic() || face.is_oblique(),
                    ps_name,
                });
            }
        }
        out
    })
}

/// Il permesso di incorporazione del font: libero oppure modificabile, e con il sottoinsieme permesso.
fn face_allows_embedding(face: &ttf_parser::Face) -> bool {
    use ttf_parser::Permissions::*;
    face.is_subsetting_allowed()
        && face.is_outline_embedding_allowed()
        && matches!(
            face.permissions(),
            None | Some(Installable) | Some(Editable)
        )
}

/// Avvia in secondo piano la lettura dei font installati, così è pronta quando serve.
pub fn warm_up() {
    std::thread::spawn(|| {
        let _ = index();
    });
}

fn cache() -> &'static Mutex<HashMap<(PathBuf, u32), Variant>> {
    static C: OnceLock<Mutex<HashMap<(PathBuf, u32), Variant>>> = OnceLock::new();
    C.get_or_init(Default::default)
}

/// Registra un font installato e restituisce il suo numero.
fn register(f: &Installed) -> Option<Variant> {
    let key = (f.path.clone(), f.face);
    if let Some(v) = cache().lock().unwrap().get(&key) {
        return Some(*v);
    }
    let data: &'static [u8] = Box::leak(std::fs::read(&f.path).ok()?.into_boxed_slice());
    let face = ttf_parser::Face::parse(data, f.face).ok()?;
    let mut reg = registry().lock().unwrap();
    let id = reg.len() as u16;
    reg.push(Entry {
        data,
        face: f.face,
        base_name: f.ps_name.clone(),
        bold: face.is_bold(),
        italic: face.is_italic() || face.is_oblique(),
    });
    drop(reg);
    let v = Variant(id);
    cache().lock().unwrap().insert(key, v);
    Some(v)
}

/// Il font installato con questo nome PostScript e lo stile richiesto (stessa famiglia).
fn system_font(base_name: &str, bold: bool, italic: bool) -> Option<Variant> {
    let all = index();
    if all.is_empty() {
        return None;
    }
    // nomi come `Arial-BoldMT`, `Arial,Bold`, `TimesNewRomanPS-ItalicMT`
    let full = norm(base_name);
    let stem = norm(base_name.split([',', '-']).next().unwrap_or(base_name));
    let origin = all.iter().find(|f| f.ps == full);
    let family = match origin {
        Some(o) => o.family.clone(),
        None => {
            let candidates = [
                stem.as_str(),
                stem.trim_end_matches("mt"),
                stem.trim_end_matches("ps"),
            ];
            let f = all
                .iter()
                .find(|f| candidates.contains(&f.family.as_str()))?;
            f.family.clone()
        }
    };
    let pick = all
        .iter()
        .filter(|f| f.family == family && f.bold == bold && f.italic == italic)
        // di preferenza il nome uguale, poi il più corto (i font "Regular" prima di "Narrow" e simili)
        .min_by_key(|f| (f.ps != full, f.ps.len()))?;
    register(pick)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn i_font_incorporati_hanno_uno_stile_per_numero() {
        assert_eq!(
            Variant::liberation(false, false, false).base_name(),
            "LiberationSans-Regular"
        );
        assert_eq!(
            Variant::liberation(true, true, true).base_name(),
            "LiberationSerif-BoldItalic"
        );
        assert!(Variant::bundled(Bundled::Carlito, true, false).bold());
        assert!(Variant::bundled(Bundled::Caladea, false, true).italic());
    }

    #[test]
    fn calibri_e_cambria_hanno_il_sostituto_libero() {
        let first = |n: &str| Variant::bundled_candidates(n, None, None)[0];
        assert_eq!(
            first("ABCDEF+Calibri-Bold").0,
            Variant::bundled(Bundled::Carlito, true, false)
        );
        assert_eq!(
            first("Cambria-Italic").0,
            Variant::bundled(Bundled::Caladea, false, true)
        );
        let (v, s) = first("ArialNarrow-Bold");
        assert_eq!(v, Variant::liberation(false, true, false));
        assert_eq!(s, NARROW_SCALE);
        assert_eq!(
            first("TimesNewRomanPS-ItalicMT").0,
            Variant::liberation(true, false, true)
        );
    }

    #[test]
    fn lo_stile_richiesto_vince_su_quello_del_nome() {
        let c = Variant::bundled_candidates("Arial-BoldMT", Some(false), Some(true));
        assert_eq!(c[0].0, Variant::liberation(false, false, true));
    }

    #[test]
    fn i_nomi_si_normalizzano() {
        assert_eq!(norm("Arial-BoldMT"), "arialboldmt");
        assert_eq!(norm("Times New Roman"), "timesnewroman");
    }
}
