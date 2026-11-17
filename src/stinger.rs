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

/// How a stinger's picture lies over the edit's.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Blend {
    /// Lightens only: black leaves the picture as it is (light leaks,
    /// flashes, most stinger packs shot on black).
    #[default]
    Screen,
    /// Over the picture, its dark parts clear (by brightness).
    BlackClear,
    /// Over the picture by its own transparency (a file with alpha).
    Alpha,
}

impl Blend {
    pub const ALL: [Blend; 3] = [Blend::Screen, Blend::BlackClear, Blend::Alpha];

    pub fn name(self) -> &'static str {
        match self {
            Blend::Screen => "screen",
            Blend::BlackClear => "black clear",
            Blend::Alpha => "alpha",
        }
    }
}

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
    #[serde(default)]
    pub blend: Blend,
    /// Its sound's level, dB (0: as it is).
    #[serde(default)]
    pub level: f64,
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

#[cfg(test)]
mod tests {
    use super::*;

    fn leak() -> Stinger {
        Stinger { file: "leaks.mp4".into(), start: 10.0, end: 12.0, cut_at: 0.8, blend: Blend::Screen, level: -6.0 }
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
        ];
        for s in bad {
            assert!(s.check().is_err(), "{s:?}");
        }
    }

    #[test]
    fn a_stinger_fits_between_its_two_cuts() {
        assert!(fits(3.0, 3.0, 0.8, 2.0).is_ok());
        assert!(fits(0.5, 3.0, 0.8, 2.0).is_err(), "longer before than the cut before");
        assert!(fits(3.0, 1.0, 0.8, 2.0).is_err(), "longer after than the cut after");
    }
}
