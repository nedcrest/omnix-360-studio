//! Stingers (gap 25d): a short clip with its own sound played over a
//! join (light leaks, film burn, a flash). It belongs to the join, as
//! its look does, and has a cut point: the moment of its own time when
//! it covers the frame, under which the edit switches from one cut to
//! the next. So it plays from `cut_at` before the join to the rest of
//! its length after it. Its picture is blended over the edit (screen,
//! black as clear, or its own alpha); its sound plays with it at its
//! level.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

pub use crate::layers::Blend;

/// A stinger's least length: a frame at 25 fps, so it shows at least one
/// (audit 2026-11-23: a nanosecond one was taken and never seen).
pub const SHORTEST: f64 = 0.04;

/// A stinger on a join: a span of a video file, where in it the edit
/// switches, how it's blended and how loud its sound is.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct Stinger {
    pub file: PathBuf,
    /// Its span in the file, seconds.
    pub start: f64,
    pub end: f64,
    /// The cut point: seconds from `start` at which the edit switches.
    pub cut_at: f64,
    /// Screen when not said: most stinger packs are shot on black.
    #[serde(default = "screen")]
    pub blend: Blend,
    /// Its sound's level, dB (0: as it is).
    #[serde(default)]
    pub level: f64,
    /// Whether its file has sound to play (`omnix stinger save` reads
    /// it); one without has none on the edit.
    #[serde(default = "yes", skip_serializing_if = "is_yes")]
    pub sound: bool,
    /// Its sound kept quiet on this join (the user, 2026-11-23: a
    /// transition's whoosh unwanted on one join, not on all).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub muted: bool,
}

fn yes() -> bool {
    true
}

fn is_yes(v: &bool) -> bool {
    *v
}

fn screen() -> Blend {
    Blend::Screen
}

/// A stinger's sound level's range, dB.
pub const LEVEL: (f64, f64) = (-40.0, 12.0);

impl Stinger {
    pub fn len(&self) -> f64 {
        self.end - self.start
    }

    /// Its edit span over a join at edit time `join`: from `cut_at`
    /// before it to the rest after.
    pub fn span(&self, join: f64) -> (f64, f64) {
        (join - self.cut_at, join - self.cut_at + self.len())
    }

    /// Whether it makes sense in itself, and why not.
    pub fn check(&self) -> Result<(), String> {
        let finite = [self.start, self.end, self.cut_at, self.level].iter().all(|v| v.is_finite());
        if !finite || self.start < 0.0 || self.end <= self.start {
            return Err(format!("a stinger's span {:.2}-{:.2} s isn't one", self.start, self.end));
        }
        if self.len() < SHORTEST {
            return Err(format!("its {:.3} s is shorter than a frame", self.len()));
        }
        if !(0.0..=self.len()).contains(&self.cut_at) {
            return Err(format!("its cut point {:.2} s is outside its {:.2} s", self.cut_at, self.len()));
        }
        if !(LEVEL.0..=LEVEL.1).contains(&self.level) {
            return Err(format!("its level {:.1} dB is outside {}…{} dB", self.level, LEVEL.0, LEVEL.1));
        }
        if !dailix_sheet::footage::is_video(&self.file) || dailix_sheet::footage::is_360(&self.file) {
            return Err(format!("{} isn't an ordinary video", self.file.display()));
        }
        Ok(())
    }
}

/// A stinger where it is on the edit: on the join before cut `cut`, at
/// edit time `join`; `fits` whether it still fits its two cuts (they may
/// have changed since it was put on).
#[derive(Clone, Debug, PartialEq)]
pub struct Placed {
    pub cut: crate::project::Id,
    pub join: f64,
    pub stinger: Stinger,
    pub fits: Result<(), String>,
}

impl Placed {
    /// Its edit span.
    pub fn span(&self) -> (f64, f64) {
        self.stinger.span(self.join)
    }

    /// Whether it shows at edit time `t`.
    pub fn at(&self, t: f64) -> bool {
        let (a, b) = self.span();
        t >= a && t < b
    }

    /// Its file's time at edit time `t`.
    pub fn own_time(&self, t: f64) -> f64 {
        self.stinger.start + t - self.span().0
    }
}

/// The stingers' folder: packs fetched or dropped in by Dailix, shared by
/// every edit (beside the LUTs and the transition templates).
pub fn packs() -> Option<std::path::PathBuf> {
    Some(crate::fsutil::config_dir()?.join("stingers"))
}

/// The licence line of `file` in the LICENSES.md beside it, if any.
pub fn licence_beside(file: &std::path::Path) -> Option<String> {
    let text = std::fs::read_to_string(file.parent()?.join(dailix_sheet::layout::LICENSES)).ok()?;
    licence_of(&text, &file.file_name()?.to_string_lossy())
}

/// What the LICENSES.md `text` says of file `name`: its licence, whom to
/// credit and where it came from, as one line; none without a line.
pub fn licence_of(text: &str, name: &str) -> Option<String> {
    let e = dailix_sheet::licences::line_for(text, name)?;
    let or_check = |v: Option<String>| v.unwrap_or_else(|| "⚠ to check".to_owned());
    Some(format!("{} · {} · {}", or_check(e.licence), or_check(e.credit), e.from.unwrap_or_default()))
}

/// Stinger `s` saved as the transition template `name` (the library,
/// `template.rs`), with the licence line of its file from the
/// LICENSES.md beside it; that line, if there is one. Its span must be
/// in its file.
pub fn save(name: &str, s: Stinger) -> anyhow::Result<Option<String>> {
    use anyhow::Context;
    s.check().map_err(anyhow::Error::msg)?;
    let length = crate::ffmpeg::duration(&s.file).with_context(|| format!("reading {}", s.file.display()))?;
    if s.end > length + 0.05 {
        anyhow::bail!("its span ends at {:.2} s, past the file's {length:.2} s", s.end);
    }
    let licence = licence_beside(&s.file);
    let s = Stinger { sound: crate::ffmpeg::has_audio(&s.file).unwrap_or(false), ..s };
    crate::template::save(name, &crate::template::Template { stinger: Some(s), licence: licence.clone(), ..Default::default() })?;
    Ok(licence)
}

/// Whether a stinger with cut point `cut_at` and length `len` fits a join
/// between a cut `before` seconds long on the edit and one `after`: the
/// part before its cut point within the first, the rest within the
/// second (it would otherwise run over the next join or past an end).
pub fn fits(before: f64, after: f64, cut_at: f64, len: f64) -> Result<(), String> {
    if cut_at > before + 1e-6 {
        return Err(format!("its {cut_at:.2} s before the cut point is longer than the cut before ({before:.2} s)"));
    }
    if len - cut_at > after + 1e-6 {
        return Err(format!("its {:.2} s after the cut point is longer than the cut after ({after:.2} s)", len - cut_at));
    }
    Ok(())
}

/// `s` trimmed to fit a join between cuts `before` and `after` seconds
/// long, its cut point kept on the join: what runs past the cut before
/// is taken off its head, past the cut after off its tail (the user,
/// 2026-11-27: moving the cut point instead pulled the stinger off the
/// join, stuck to the start of the cut before). Fits (`fits`) always.
pub fn trimmed(s: &Stinger, before: f64, after: f64) -> Stinger {
    let head = (s.cut_at - before).max(0.0);
    let tail = (s.len() - s.cut_at - after).max(0.0);
    Stinger { start: s.start + head, end: s.end - tail, cut_at: s.cut_at - head, ..s.clone() }
}

/// Where stinger `new` goes on a join between cuts `before` and `after`
/// seconds long, `held` the one there now: as it is when it fits or when
/// asked to run over (`over`); the one there changed — the same span of
/// the same file — keeps a cut point that still fits (a drag stops at the
/// edge), and its blend, level or sound change it no further (audit
/// 2026-11-27: muting one its cuts outgrew moved its cut point); a new
/// one (or another span) past a cut is trimmed there, its cut point on
/// the join; longer than both, refused (the window asks).
pub fn place(before: f64, after: f64, new: &Stinger, held: Option<&Stinger>, over: bool) -> Result<Stinger, String> {
    let fits_both = new.len() <= before + after + 1e-6;
    let same_span = held.is_some_and(|h| h.file == new.file && (h.start - new.start).abs() < 1e-6 && (h.end - new.end).abs() < 1e-6);
    if over || fits(before, after, new.cut_at, new.len()).is_ok() {
        return Ok(new.clone());
    }
    if same_span {
        let dragged = held.is_some_and(|h| (h.cut_at - new.cut_at).abs() > 1e-9);
        let at = if dragged && fits_both { new.cut_at.clamp((new.len() - after).max(0.0), before.min(new.len())) } else { new.cut_at };
        return Ok(Stinger { cut_at: at, ..new.clone() });
    }
    if fits_both {
        return Ok(trimmed(new, before, after));
    }
    Err(fits(before, after, new.cut_at, new.len()).expect_err("it doesn't fit"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stinger_is_placed_by_who_changed_what() {
        let s = Stinger { start: 10.0, end: 14.0, cut_at: 3.0, ..leak() };
        // Its cut before trimmed to 2 s since: muted, its cut point stays.
        let muted = Stinger { muted: true, ..s.clone() };
        assert_eq!(place(2.0, 4.0, &muted, Some(&s), false).unwrap().cut_at, 3.0, "only the sound changed");
        // Its cut point dragged: it stops where it still fits.
        assert_eq!(place(2.0, 4.0, &Stinger { cut_at: 3.5, ..s.clone() }, Some(&s), false).unwrap().cut_at, 2.0);
        // Another, longer than both, onto a join that holds one: refused
        // (the CLI can't get past the window's question so).
        let long = Stinger { start: 0.0, end: 30.0, cut_at: 15.0, ..leak() };
        assert!(place(2.0, 4.0, &long, Some(&s), false).is_err());
        assert!(place(2.0, 4.0, &long, Some(&s), true).is_ok(), "asked to run over");
        // A new one past the cut before: trimmed, its cut point on the join.
        let t = place(1.0, 4.0, &s, None, false).unwrap();
        assert!((t.start - 12.0).abs() < 1e-9 && (t.cut_at - 1.0).abs() < 1e-9);
    }

    #[test]
    fn a_stinger_is_trimmed_to_fit_its_cut_point_kept_on_the_join() {
        let s = Stinger { start: 6.96, end: 8.40, cut_at: 0.72, ..leak() };
        // A 0.45 s cut before: 0.27 s off its head, the cut point still
        // at the same frame of the file (7.68 s).
        let t = trimmed(&s, 0.45, 5.0);
        assert!((t.start - 7.23).abs() < 1e-9 && t.end == 8.40 && (t.cut_at - 0.45).abs() < 1e-9 && (t.start + t.cut_at - 7.68).abs() < 1e-9);
        assert!(fits(0.45, 5.0, t.cut_at, t.len()).is_ok());
        // Both too short: both ends off.
        let t = trimmed(&s, 0.3, 0.4);
        assert!((t.len() - 0.7).abs() < 1e-9 && fits(0.3, 0.4, t.cut_at, t.len()).is_ok());
        assert_eq!(trimmed(&s, 5.0, 5.0), s, "fits: as it was");
    }

    fn leak() -> Stinger {
        Stinger { file: "leaks.mp4".into(), start: 10.0, end: 12.0, cut_at: 0.8, blend: Blend::Screen, level: -6.0, sound: true, muted: false }
    }

    #[test]
    fn a_stinger_plays_from_its_cut_point_before_the_join() {
        assert_eq!(leak().span(30.0), (29.2, 31.2));
        assert!(leak().check().is_ok());
    }

    #[test]
    fn a_stinger_that_isnt_one_is_refused() {
        let bad = [
            Stinger { end: 9.0, ..leak() },
            Stinger { cut_at: 2.5, ..leak() },
            Stinger { level: 30.0, ..leak() },
            Stinger { file: "ride.OSV".into(), ..leak() },
            Stinger { file: "logo.png".into(), ..leak() },
            Stinger { start: f64::NAN, ..leak() },
            // A nanosecond: never a frame shown (audit 2026-11-23).
            Stinger { end: 10.000_000_001, cut_at: 0.0, ..leak() },
        ];
        for s in bad {
            assert!(s.check().is_err(), "{s:?}");
        }
    }

    #[test]
    fn its_files_licence_line_is_read_from_beside_it() {
        let text = "| file | source | licence | credit |\n|---|---|---|---|\n| `leaks.mp4` | https://x (2030-05-01) | CC BY 4.0 | Some One |\n| `burn.mp4` | dropped in: burn.mp4 (2030-05-01) | ⚠ to check | ⚠ to check |\n";
        assert_eq!(licence_of(text, "leaks.mp4").as_deref(), Some("CC BY 4.0 · Some One · https://x (2030-05-01)"));
        assert_eq!(licence_of(text, "burn.mp4").as_deref(), Some("⚠ to check · ⚠ to check · dropped in: burn.mp4 (2030-05-01)"));
        assert_eq!(licence_of(text, "other.mp4"), None);
    }

    #[test]
    fn a_stinger_fits_between_its_two_cuts() {
        assert!(fits(3.0, 3.0, 0.8, 2.0).is_ok());
        assert!(fits(0.5, 3.0, 0.8, 2.0).is_err(), "longer before than the cut before");
        assert!(fits(3.0, 1.0, 0.8, 2.0).is_err(), "longer after than the cut after");
    }
}
