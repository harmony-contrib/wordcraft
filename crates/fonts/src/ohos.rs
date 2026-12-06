//! Installed font selection for OpenHarmony embedding hosts.

use crate::ui_fallback::OUTLINE_TABLES;
use skrifa::{MetadataProvider, raw::FileRef};
use std::io::Read;

/// Load a host platform's UI font candidates with the same size and glyph checks as desktop fonts.
pub fn system_ui_font_from_files(names: &[&str], needed: &[char], hant: bool) -> Option<SystemUiFont> {
    let needed = needed.get(..MAX_NEEDED).unwrap_or(needed);
    find_ui_font(&crate::system_font_dirs(), names, needed, if hant { Region::Hant } else { Region::Hans })
}

/// An installed font file chosen for the interface.
pub struct SystemUiFont {
    /// The face's family name, e.g. `Microsoft YaHei`.
    pub family: String,
    /// The whole font file.
    pub bytes: Vec<u8>,
    /// The face's index in the file (0 unless it is a collection).
    pub index: u32,
}

/// Files larger than this are skipped (the big system CJK collections are around 20–80 MB).
const MAX_FILE: u64 = 128 << 20;
/// Faces looked at in one collection.
const MAX_FACES: u32 = 64;
/// Characters a face's coverage is measured on.
const MAX_NEEDED: usize = 4096;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Region {
    Hans,
    Hant,
}

impl Region {
    fn rank(self, family: &str) -> u8 {
        match self {
            Region::Hans => u8::from(family.ends_with(" SC") || family.ends_with(" GB") || family.contains("YaHei")),
            Region::Hant => {
                let taiwan =
                    [" TC", " TW"].iter().any(|s| family.ends_with(s)) || ["JhengHei", "CNS", "LiHei", "MingLiU"].iter().any(|s| family.contains(s));
                if taiwan { 2 } else { u8::from(family.ends_with(" HK")) }
            }
        }
    }
}

/// The font file among `names` (tried in order, each in every folder of `dirs`) whose best face
/// maps all of `needed`, or failing that the one mapping the most of them (the earliest on a
/// tie). A file that maps none of them is never chosen.
fn find_ui_font(dirs: &[std::path::PathBuf], names: &[&str], needed: &[char], region: Region) -> Option<SystemUiFont> {
    let mut tried = std::collections::HashSet::new();
    let mut best: Option<((u8, usize), SystemUiFont)> = None;
    for path in names.iter().take(64).flat_map(|n| dirs.iter().map(move |d| d.join(n))) {
        if !tried.insert(path.clone()) {
            continue;
        }
        let Some(size) = std::fs::metadata(&path).ok().filter(std::fs::Metadata::is_file).map(|m| m.len()) else { continue };
        if size > MAX_FILE {
            continue;
        }
        let Ok(file) = std::fs::File::open(&path) else { continue };
        let mut bytes = Vec::new();
        if file.take(MAX_FILE + 1).read_to_end(&mut bytes).is_err() || bytes.len() as u64 > MAX_FILE {
            continue;
        }
        let Some((index, family, covered)) = pick_face(&bytes, needed, region) else { continue };
        let fit = if region == Region::Hant { region.rank(&family) } else { 0 };
        if best.as_ref().is_some_and(|(b, _)| *b >= (fit, covered)) {
            continue;
        }
        log::debug!("interface CJK fallback: {family} ({}), {covered} of {} characters", path.display(), needed.len());
        let done = covered >= needed.len() && (region != Region::Hant || fit == 2);
        best = Some(((fit, covered), SystemUiFont { family, bytes, index }));
        if done {
            break;
        }
    }
    best.map(|(_, f)| f)
}

/// The face of a font file (or collection) to use and how many of `needed` it maps: the one
/// mapping the most, then preferring a Regular style and, for Chinese, a Simplified Chinese
/// family (`… SC`, `… GB`, as in a pan-CJK collection). Faces with none of the
/// [`OUTLINE_TABLES`] are skipped. `None` if the header isn't a font's or no face with outlines
/// maps any of `needed`.
fn pick_face(data: &[u8], needed: &[char], region: Region) -> Option<(u32, String, usize)> {
    let magic = data.get(..4)?;
    if ![&[0, 1, 0, 0][..], b"OTTO", b"ttcf"].contains(&magic) {
        return None;
    }
    let count = match FileRef::new(data).ok()? {
        FileRef::Font(_) => 1,
        FileRef::Collection(c) => c.len().min(MAX_FACES),
    };
    let mut best: Option<((u8, usize, bool, u8), u32, String)> = None;
    for i in 0..count {
        let Ok(f) = skrifa::FontRef::from_index(data, i) else { continue };
        if !OUTLINE_TABLES.iter().any(|t| f.table_data(skrifa::Tag::new(t)).is_some()) {
            continue;
        }
        let charmap = f.charmap();
        let covered = needed.iter().filter(|c| charmap.map(**c).is_some()).count();
        if covered == 0 {
            continue;
        }
        let Some((family, style, _)) = crate::fontdb::face_names(&f) else { continue };
        let rank = region.rank(&family);
        let first = if region == Region::Hant { rank } else { 0 };
        let score = (first, covered, style.eq_ignore_ascii_case("Regular"), rank);
        if best.as_ref().is_none_or(|(s, ..)| score > *s) {
            best = Some((score, i, family));
        }
    }
    best.map(|((_, covered, ..), i, family)| (i, family, covered))
}
