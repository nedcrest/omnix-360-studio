//! A folder's `LICENSES.md` (Dailix's outside material, Omnix's stinger
//! templates, gap 100 and 25d): a line per file brought in from
//! elsewhere, «| `file` | from (date) | licence | credit |», each cell
//! «⚠ to check» while unknown. Written by Dailix as files come in, read
//! by both programs.

use std::path::PathBuf;

/// A licence line for `file`: from where (and when), its licence and
/// whom to credit, each «to check» where unknown.
pub fn licence_row(file: &str, from: &str, licence: Option<&str>, by: Option<&str>, date: &str) -> String {
    format!("| `{}` | {} ({date}) | {} | {} |\n", cell(file), cell(from), licence.map_or(CHECK.to_owned(), cell), by.map_or(CHECK.to_owned(), cell))
}

/// A cell left to check.
const CHECK: &str = "⚠ to check";

/// `s` as one table cell: no `|` to split it, no line breaks.
fn cell(s: &str) -> String {
    s.chars().map(|c| if c == '|' { '/' } else if c.is_control() { ' ' } else { c }).collect()
}

/// A file in one of a trip's outside folders, with what its licence line
/// says (none where it says to check, or has no line).
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub file: String,
    /// Where it is (none for a line read on its own, `licence_lines`).
    pub path: Option<PathBuf>,
    pub from: Option<String>,
    pub licence: Option<String>,
    pub credit: Option<String>,
}

impl Entry {
    /// Its licence or whom to credit still unknown.
    pub fn to_check(&self) -> bool {
        self.licence.is_none() || self.credit.is_none()
    }
}

/// The licence lines of a `LICENSES.md`: file, from, licence, credit; a
/// cell starting «⚠» (to check, in any language) is none.
pub fn licence_lines(text: &str) -> Vec<Entry> {
    let known = |c: &str| (!c.is_empty() && !c.starts_with('⚠')).then(|| c.to_owned());
    text.lines()
        .filter_map(|l| {
            let cells: Vec<&str> = l.trim().strip_prefix('|')?.split('|').map(str::trim).collect();
            let file = cells.first()?.strip_prefix('`')?.strip_suffix('`')?;
            Some(Entry { file: file.to_owned(), path: None, from: cells.get(1).and_then(|c| known(c)), licence: cells.get(2).and_then(|c| known(c)), credit: cells.get(3).and_then(|c| known(c)) })
        })
        .collect()
}

/// `text` (a `LICENSES.md`) with `file`'s licence and credit set (none
/// or blank: «⚠ to check» again); every other line kept as it was, the
/// file's own source cell too. None when the file has no line.
pub fn with_terms(text: &str, file: &str, licence: Option<&str>, credit: Option<&str>) -> Option<String> {
    let term = |s: Option<&str>| s.map(str::trim).filter(|s| !s.is_empty()).map_or(CHECK.to_owned(), cell);
    let mut found = false;
    let mut out = String::with_capacity(text.len() + 32);
    for line in text.split_inclusive('\n') {
        let is_it = licence_lines(line).first().is_some_and(|e| e.file == file);
        if !is_it || found {
            out.push_str(line);
            continue;
        }
        found = true;
        let cells: Vec<&str> = line.trim().trim_start_matches('|').trim_end_matches('|').split('|').map(str::trim).collect();
        let rest = cells.get(4..).map(|r| r.iter().map(|c| format!(" {c} |")).collect::<String>()).unwrap_or_default();
        out.push_str(&format!("| {} | {} | {} | {} |{rest}\n", cells[0], cells.get(1).copied().unwrap_or(""), term(licence), term(credit)));
    }
    found.then_some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_licence_line_marks_what_isnt_known() {
        assert_eq!(licence_row("bum.flac", "https://x", Some("CC0"), None, "2030-05-01"), "| `bum.flac` | https://x (2030-05-01) | CC0 | ⚠ to check |\n");
        assert!(licence_row("a|b.png", "dropped in: a|b.png", None, None, "d").starts_with("| `a/b.png` | dropped in: a/b.png"));
        assert!(licence_row("a.png", "https://x\r\ny", Some("CC0\t"), None, "d").starts_with("| `a.png` | https://x  y (d) | CC0  |"));
    }

    #[test]
    fn a_files_terms_are_filled_in_and_nothing_else_moves() {
        let text = "# Stinger packs\n\n| file | source | licence | credit |\n|---|---|---|---|\n| `a.mp4` | https://x (2030-05-01) | ⚠ to check | ⚠ to check |\n| `b.mp4` | https://y (2030-05-02) | ⚠ to check | Some One |\n";
        let set = with_terms(text, "a.mp4", Some("Free with credit"), Some("Some Studio")).unwrap();
        assert_eq!(set.lines().nth(4), Some("| `a.mp4` | https://x (2030-05-01) | Free with credit | Some Studio |"));
        assert_eq!(set.replace(set.lines().nth(4).unwrap(), ""), text.replace(text.lines().nth(4).unwrap(), ""), "the other lines as they were");
        let back = with_terms(&set, "a.mp4", Some("  "), None).unwrap();
        assert_eq!(back, text, "blank: to check again");
        assert!(with_terms(text, "c.mp4", None, None).is_none(), "no line for it");
    }

    #[test]
    fn licence_lines_are_read_back_with_what_is_left_to_check() {
        let text = "# Music\n\n| file | source | licence | credit |\n|------|--------|---------|--------|\n| `song.flac` | https://x (2030-05-01) | CC BY 4.0 | Some One |\n| `old.wav` | https://y | ⚠ уточнити | ⚠ уточнити | 2026-08-01 |\n";
        let lines = licence_lines(text);
        assert_eq!(lines.len(), 2, "the heading rows aren't files");
        assert_eq!((lines[0].licence.as_deref(), lines[0].credit.as_deref(), lines[0].to_check()), (Some("CC BY 4.0"), Some("Some One"), false));
        assert!(lines[1].to_check() && lines[1].from.as_deref() == Some("https://y"));
    }
}
