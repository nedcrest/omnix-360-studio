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

/// The line `text` holds for `file`: the last if there are several (a
/// link fetched again adds one), the name compared as a row writes it
/// (`cell`: a `|` in it becomes `/`). One answer for every reader and
/// for `with_terms` (audit 2026-11-26: the window wrote the first line
/// while the readers took the last).
pub fn line_for(text: &str, file: &str) -> Option<Entry> {
    let name = cell(file);
    licence_lines(text).into_iter().rev().find(|e| e.file == name)
}

/// `text` with `row` added on a line of its own: the heading (`what`) and
/// the table's header first when `text` has none yet. Every row goes in
/// this way (audit 2026-11-26: a row glued onto a last line without a
/// newline, a file without its heading).
pub fn with_row(text: &str, what: &str, row: &str) -> String {
    let mut out = if text.trim().is_empty() { crate::layout::licences_header(what) } else { text.to_owned() };
    if !out.ends_with('\n') {
        out.push('\n');
    }
    out.push_str(row);
    out
}

/// `text` (a `LICENSES.md`) with `file`'s licence and credit set on its
/// line (`line_for`'s; none or blank: «⚠ to check» again); every other
/// line kept as it was, the file's own source cell too. None when the
/// file has no line.
pub fn with_terms(text: &str, file: &str, licence: Option<&str>, credit: Option<&str>) -> Option<String> {
    let term = |s: Option<&str>| s.map(str::trim).filter(|s| !s.is_empty()).map_or(CHECK.to_owned(), cell);
    let name = cell(file);
    let lines: Vec<&str> = text.split_inclusive('\n').collect();
    let k = lines.iter().rposition(|l| licence_lines(l).first().is_some_and(|e| e.file == name))?;
    let line = lines[k];
    let cells: Vec<&str> = line.trim().trim_start_matches('|').trim_end_matches('|').split('|').map(str::trim).collect();
    let rest = cells.get(4..).map(|r| r.iter().map(|c| format!(" {c} |")).collect::<String>()).unwrap_or_default();
    let end = if line.ends_with('\n') { "\n" } else { "" };
    let new = format!("| {} | {} | {} | {} |{rest}{end}", cells[0], cells.get(1).copied().unwrap_or(""), term(licence), term(credit));
    Some(lines.iter().enumerate().map(|(i, l)| if i == k { new.as_str() } else { l }).collect())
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
    fn the_last_line_for_a_file_is_the_one_read_and_set() {
        let text = format!("{}{}", licence_row("a.mp4", "https://x", None, None, "2030-05-01"), licence_row("a.mp4", "https://x", None, None, "2030-06-01"));
        let set = with_terms(&text, "a.mp4", Some("CC0"), Some("Some One")).unwrap();
        let line = line_for(&set, "a.mp4").unwrap();
        assert_eq!((line.licence.as_deref(), line.from.as_deref()), (Some("CC0"), Some("https://x (2030-06-01)")), "the last, as read");
        // A name with «|», written as «/» in its row: still found.
        let piped = licence_row("a|b.mp4", "x", None, None, "d");
        assert!(line_for(&piped, "a|b.mp4").is_some() && with_terms(&piped, "a|b.mp4", Some("CC0"), None).is_some());
    }

    #[test]
    fn a_row_goes_in_on_its_own_line_under_a_heading() {
        let row = licence_row("a.mp4", "x", None, None, "d");
        let fresh = with_row("", "Stinger packs", &row);
        assert!(fresh.starts_with("# Stinger packs\n") && fresh.contains("| file | source |") && fresh.ends_with(&row));
        let glued = with_row("# X\n\n| `b.mp4` | y | CC0 | Z |", "X", &row);
        assert!(glued.ends_with(&format!("|\n{row}")) && line_for(&glued, "a.mp4").is_some() && line_for(&glued, "b.mp4").is_some());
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
