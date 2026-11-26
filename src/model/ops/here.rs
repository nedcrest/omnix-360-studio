//! What a right-click on a cut can put where it was clicked (gap 31d):
//! the menu shows each with its op, so a speed point, a view keyframe, a
//! volume point and an effect keyframe are found where they're wanted,
//! not only by Ctrl and a click or a button. Each keeps what plays as it
//! is until moved: the speed, the view, the level and the look there.

use super::cuts::CutOp;
use super::keys::{Graded, KeyOp};
use super::sound::SoundOp;
use super::{Op, SoundRef};
use crate::project::Project;
use crate::view::{Projection, View};

/// Cut `i`'s items at its clip time `t`: a label and the op each makes.
pub fn at(p: &Project, i: usize, t: f64) -> Vec<(&'static str, Op)> {
    let Some(c) = p.cuts.get(i) else { return Vec::new() };
    let t = t.clamp(c.start, c.end);
    // Its curve as the speed lane edits it, a point that keeps it as it
    // plays (`Speed::key_kept`): kept even at 1× throughout, so it shows
    // to be dragged; not offered inside a smooth ramp it would reshape.
    let mut speed = c.speed.for_editing(c.start);
    let mut items = Vec::new();
    if let Some(k) = speed.key_kept(t) {
        speed.put_key(k.t, k.rate, k.ease);
        items.push(("A speed point here", Op::Cut(CutOp::SpeedCurve { cut: c.id, keys: speed.keys })));
    }
    if let Some(view) = view_at(p, i, t) {
        items.push(("A view keyframe here", Op::Key(KeyOp::View { cut: c.id, t, view, tolerance: 1.0 / 60.0, aims: Vec::new() })));
    }
    items.push(("A volume point here", Op::Sound(SoundOp::PointAt { sound: SoundRef::Cut(c.id), t })));
    items.push(("An effect keyframe here", Op::Key(KeyOp::Effects { on: Graded::Cut(c.id), t, grade: c.grade_at(t), tolerance: 1.0 / 60.0 })));
    items
}

/// The view cut `i` shows at clip time `t` by its keyframes (or those it
/// carries on from), the home view with none; none known while one
/// follows something (where it looks is the tracker's, not the edit's).
fn view_at(p: &Project, i: usize, t: f64) -> Option<View> {
    match crate::project::keyframed(&p.cuts, i, t) {
        None => Some(View::home(Projection::Perspective)),
        Some((k, at)) => k.view_at(at, &|_, _| None),
    }
}

#[cfg(test)]
mod tests {
    use crate::model::edit::Edit;
    use crate::model::ops::Op;
    use crate::model::ops::cuts::{CutOp, Place};

    #[test]
    fn a_cuts_items_here_change_nothing_till_moved() {
        let mut e = Edit::default();
        let a = e.apply(&Op::Cut(CutOp::Add { input: "a.mp4".into(), start: 2.0, end: 10.0, place: Place::End, stabilize: None, lut: None })).unwrap().made.unwrap();
        let before = e.duration();
        let items = super::at(&e, 0, 5.0);
        assert_eq!(items.iter().map(|(l, _)| *l).collect::<Vec<_>>(), ["A speed point here", "A view keyframe here", "A volume point here", "An effect keyframe here"]);
        for (_, op) in items {
            e.apply(&op).unwrap();
        }
        let c = &e.cuts[0];
        assert_eq!((c.id, c.speed.keys.iter().map(|k| (k.t, k.rate)).collect::<Vec<_>>()), (a, vec![(2.0, 1.0), (5.0, 1.0)]), "a point at 1×, to drag");
        assert!((e.duration() - before).abs() < 1e-9, "the speed as it was");
        assert_eq!((c.volume.len(), c.volume[0].t, c.volume[0].volume), (1, 5.0, 0.0), "the level as it was");
        assert_eq!(c.effects.len(), 1, "a key of the look there");
        let keys: Vec<_> = c.keyframes.iter().map(|k| (k.t, k.view)).collect();
        assert_eq!(keys, [(5.0, crate::view::View::home(crate::view::Projection::Perspective))], "the view there");
        // Past its end: at its end.
        for (_, op) in super::at(&e, 0, 99.0) {
            assert!(e.apply(&op).is_ok());
        }
        assert!(super::at(&e, 7, 5.0).is_empty(), "no such cut");
    }
}
