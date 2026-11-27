//! Transition templates (gap 25c, user, 2026-11-08): a join's transitions
//! set up once (the overlap's look, length and settings, the edge looks on
//! either side) and saved under a name, in one library for the program,
//! to put on any join of any edit (`CutOp::Template`).
//!
//! The library is `<config>/transitions/<name>.json`, beside the LUTs'.
//! Omnix makes its folder when it starts (`make_library`), so a fresh
//! install has it without anyone making it by hand; saving makes it again
//! if it was taken away, and reading a missing one finds no templates.

use crate::project::{Cut, Edge};
use crate::transition::Look;
use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// What a join's transitions are: an overlap, an out and an in, each or
/// none.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Template {
    /// None: a plain cut, no overlap.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub overlap: Option<Overlap>,
    /// On the end of the cut before the join.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub edge_out: Option<Edge>,
    /// On the start of the cut after it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub edge_in: Option<Edge>,
    /// A stinger over the join instead of an overlap (gap 25d).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stinger: Option<crate::stinger::Stinger>,
    /// Where its stinger came from and on what terms, as its
    /// LICENSES.md line said when it was cut.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub licence: Option<String>,
}

/// A join's overlap: its look (none: the dissolve), length and the
/// settings moved from the look's own.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Overlap {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub look: Option<Look>,
    pub seconds: f64,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub params: BTreeMap<String, f32>,
}

impl Template {
    /// The join before cut `i` (1 or more) as it stands; a stinger's
    /// sound muted on this join only, not in the template (audit
    /// 2026-11-26: it went onto other joins muted).
    pub fn of_join(cuts: &[Cut], i: usize) -> Template {
        let c = &cuts[i];
        let overlap = (c.crossfade > 0.0).then(|| Overlap { look: c.transition, seconds: c.crossfade, params: c.transition_params.clone() });
        let stinger = c.stinger.clone().map(|s| crate::stinger::Stinger { muted: false, ..s });
        Template { overlap, edge_out: cuts[i - 1].edge_out.clone(), edge_in: c.edge_in.clone(), stinger, licence: None }
    }

    /// The joins (their cuts' places) in `cuts` that hold what it puts on
    /// one: its stinger (the same span of the same file) or its overlap
    /// (the same look, as long). Asked about before it's removed (gap
    /// 130: placed joins keep a copy, the user didn't expect it).
    pub fn used_on(&self, cuts: &[Cut]) -> Vec<usize> {
        (1..cuts.len())
            .filter(|&i| {
                let c = &cuts[i];
                match (&self.stinger, &self.overlap) {
                    // Its stinger, its cut point moved since, or trimmed to
                    // fit (audit 2026-11-27: a trimmed one was «on 0
                    // joins»): the same file, within its span.
                    (Some(s), _) => c.stinger.as_ref().is_some_and(|t| t.file == s.file && t.start >= s.start - 1e-6 && t.end <= s.end + 1e-6),
                    (None, Some(o)) => c.crossfade > 0.0 && near(c.crossfade, o.seconds) && c.transition == o.look,
                    (None, None) => false,
                }
            })
            .collect()
    }

    /// The cuts in `cuts` that are its stinger put in between (the same
    /// span of the same file): with `used_on`, every place it is in the
    /// edit (the user, 2026-11-27: a stinger removed goes from all).
    pub fn inserted_in(&self, cuts: &[Cut]) -> Vec<usize> {
        let Some(s) = &self.stinger else { return Vec::new() };
        (0..cuts.len()).filter(|&i| cuts[i].inserted_stinger && cuts[i].input == s.file && near(cuts[i].start, s.start) && near(cuts[i].end, s.end)).collect()
    }

    /// The join before cut `i` to save: as `of_join`, a stinger's licence
    /// read from beside its file (audit 2026-11-23: only the player's
    /// handler did, `omnix looks --save-template` saved it without).
    pub fn to_save(cuts: &[Cut], i: usize) -> Template {
        let mut t = Template::of_join(cuts, i);
        t.licence = t.stinger.as_ref().and_then(|s| crate::stinger::licence_beside(&s.file));
        t
    }
}

/// The library's folder.
pub fn library() -> Option<PathBuf> {
    Some(crate::fsutil::config_dir()?.join("transitions"))
}

/// Makes the library's folder if it isn't there (at the program's start).
pub fn make_library() -> Result<()> {
    let dir = library().context("no configuration folder (HOME is not set)")?;
    std::fs::create_dir_all(&dir).with_context(|| format!("creating {}", dir.display()))
}

/// Two times the same (a template's and a join's, as saved).
fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-6
}

/// The templates by name, sorted; none if the folder is missing.
pub fn names() -> Vec<String> {
    library().map_or_else(Vec::new, |d| names_in(&d))
}

/// The templates that are a stinger, by name, with it (gap 25d: the
/// Stingers tab puts one on a join or in between).
pub fn stingers() -> Vec<(String, crate::stinger::Stinger)> {
    names().into_iter().filter_map(|n| load(&n).ok()?.stinger.map(|s| (n, s))).collect()
}

pub fn load(name: &str) -> Result<Template> {
    load_in(&library().context("no configuration folder")?, name)
}

/// Saves `t` as `name`, over one of that name.
pub fn save(name: &str, t: &Template) -> Result<()> {
    save_in(&library().context("no configuration folder (HOME is not set)")?, name, t)
}

pub fn remove(name: &str) -> Result<()> {
    let path = path_in(&library().context("no configuration folder")?, name)?;
    std::fs::remove_file(&path).with_context(|| format!("removing {}", path.display()))
}

fn names_in(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let path = e.path();
            path.extension().is_some_and(|x| x == "json").then(|| Some(path.file_stem()?.to_string_lossy().into_owned())).flatten()
        })
        .collect();
    names.sort_by_key(|n| n.to_lowercase());
    names
}

fn load_in(dir: &Path, name: &str) -> Result<Template> {
    let path = path_in(dir, name)?;
    let text = std::fs::read_to_string(&path).with_context(|| format!("reading {}", path.display()))?;
    serde_json::from_str(&text).with_context(|| format!("reading {}", path.display()))
}

fn save_in(dir: &Path, name: &str, t: &Template) -> Result<()> {
    let path = path_in(dir, name)?;
    std::fs::create_dir_all(dir).with_context(|| format!("creating {}", dir.display()))?;
    crate::fsutil::replace_file(&path, serde_json::to_string_pretty(t)?.as_bytes())
}

/// A template's file: its name, trimmed, as the file's; one that would
/// leave the folder or hide in it is refused.
fn path_in(dir: &Path, name: &str) -> Result<PathBuf> {
    let name = name.trim();
    if name.is_empty() || name.starts_with('.') || name.contains(['/', '\\']) {
        bail!("{name:?} can't be a template's name");
    }
    Ok(dir.join(format!("{name}.json")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_template_is_saved_listed_read_back_and_named_safely() {
        let dir = std::env::temp_dir().join(format!("omnix-templates-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        assert!(names_in(&dir).is_empty(), "no folder, no templates");
        let t = Template {
            overlap: Some(Overlap { look: Some(Look::WhipPan), seconds: 0.5, params: BTreeMap::from([("streak".to_owned(), 1.5)]) }),
            edge_out: None,
            edge_in: Some(Edge { look: Look::EdgeBlur, seconds: 0.25, params: BTreeMap::new() }),
            ..Default::default()
        };
        save_in(&dir, " Fast whip ", &t).unwrap();
        save_in(&dir, "a calm one", &Template::default()).unwrap();
        assert_eq!(names_in(&dir), ["a calm one", "Fast whip"]);
        assert_eq!(load_in(&dir, "Fast whip").unwrap(), t);
        assert!(["", "../x", "a/b", ".hidden"].iter().all(|n| save_in(&dir, n, &t).is_err()));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_template_finds_the_joins_it_was_put_on() {
        let leak = crate::stinger::Stinger { file: "leaks.mp4".into(), start: 1.0, end: 2.0, cut_at: 0.5, blend: Default::default(), level: 0.0, sound: true, muted: false };
        let mut cuts: Vec<Cut> = (0..4).map(|_| Cut::new("a.mp4".into(), 0.0, 4.0)).collect();
        cuts[1].stinger = Some(crate::stinger::Stinger { cut_at: 0.7, muted: true, ..leak.clone() });
        cuts[3].stinger = Some(crate::stinger::Stinger { end: 2.5, ..leak.clone() });
        let t = Template { stinger: Some(leak), ..Default::default() };
        assert_eq!(t.used_on(&cuts), [1], "the same span, settings moved since; not another span");
        // Put on trimmed to fit: still its.
        let mut trimmed_on = cuts.clone();
        trimmed_on[3].stinger = Some(crate::stinger::trimmed(t.stinger.as_ref().unwrap(), 0.2, 4.0));
        assert_eq!(t.used_on(&trimmed_on), [1, 3]);
        // Put in between too: a cut of that span.
        let mut put = Cut::new("leaks.mp4".into(), 1.0, 2.0);
        put.inserted_stinger = true;
        cuts.push(put);
        cuts.push(Cut::new("leaks.mp4".into(), 1.0, 2.0));
        assert_eq!(t.inserted_in(&cuts), [4], "an ordinary cut of the same span isn't one");
        cuts[2].crossfade = 0.5;
        let fade = Template { overlap: Some(Overlap { look: None, seconds: 0.5, params: BTreeMap::new() }), ..Default::default() };
        assert_eq!(fade.used_on(&cuts), [2]);
    }

    #[test]
    fn a_muted_stingers_template_plays_its_sound() {
        let mut cuts = vec![Cut::new("a.mp4".into(), 0.0, 4.0), Cut::new("b.mp4".into(), 0.0, 4.0)];
        cuts[1].stinger = Some(crate::stinger::Stinger { file: "leaks.mp4".into(), start: 0.0, end: 1.0, cut_at: 0.5, blend: Default::default(), level: -3.0, sound: true, muted: true });
        let s = Template::of_join(&cuts, 1).stinger.unwrap();
        assert!(!s.muted && s.level == -3.0, "muted is the join's, its level the stinger's");
    }

    #[test]
    fn a_join_reads_as_its_template() {
        let mut cuts = vec![Cut::new("a.mp4".into(), 0.0, 4.0), Cut::new("b.mp4".into(), 0.0, 4.0)];
        cuts[1].crossfade = 0.75;
        cuts[1].transition = Some(Look::Flash);
        cuts[0].edge_out = Some(Edge { look: Look::EdgeFade, seconds: 0.5, params: BTreeMap::new() });
        let t = Template::of_join(&cuts, 1);
        assert_eq!((t.overlap.map(|o| (o.look, o.seconds)), t.edge_out.map(|e| e.look), t.edge_in), (Some((Some(Look::Flash), 0.75)), Some(Look::EdgeFade), None));
    }
}
