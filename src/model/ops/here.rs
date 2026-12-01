//! What a right-click on a cut can put where it was clicked (gap 31d):
//! the menu shows each with its op, so a speed point, a view keyframe, a
//! volume point and an effect keyframe are found where they're wanted,
//! not only by Ctrl and a click or a button. Each keeps what plays as it
//! is until moved: the speed, the view, the level and the look there.
//! On a cut with none yet, a view or effect key comes with one at its
//! start, as a speed point does: a single key is a value for the whole
//! cut, shown nowhere and animating nothing (the user, 2026-12-01: «only
//! the volume and speed points work»). An item's ops are one undo step.

use super::auto::AutoOp;
use super::cuts::CutOp;
use super::keys::{Graded, KeyOp};
use super::sound::SoundOp;
use super::{Op, SoundRef};
use crate::project::Project;
use crate::view::{Projection, View};

/// Where an item's key shows on the timeline: the row it opens, so the
/// key put is seen (the user, 2026-12-01: a frame key went on a folded
/// row).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Row {
    Speed,
    Frame,
    Effects,
    /// On the cut itself (a view key's diamond, a volume point).
    Cut,
}

/// One item of the menu: its label, the row its key shows on, its ops.
pub type Item = (&'static str, Row, Vec<Op>);

/// Cut `i`'s items at its clip time `t`.
pub fn at(p: &Project, i: usize, t: f64) -> Vec<Item> {
    let Some(c) = p.cuts.get(i) else { return Vec::new() };
    let t = t.clamp(c.start, c.end);
    // Its curve as the speed lane edits it, a point that keeps it as it
    // plays (`Speed::key_kept`): kept even at 1× throughout, so it shows
    // to be dragged; not offered inside a smooth ramp it would reshape.
    let mut speed = c.speed.for_editing(c.start);
    let mut items = Vec::new();
    if let Some(k) = speed.key_kept(t) {
        speed.put_key(k.t, k.rate, k.ease);
        items.push(("A speed point here", Row::Speed, vec![Op::Cut(CutOp::SpeedCurve { cut: c.id, keys: speed.keys })]));
    }
    if c.flat {
        // An ordinary clip is framed on the Frame lanes, not by views (a
        // view key there showed nowhere, the user, 2026-12-01).
        items.push(("A frame keyframe here", Row::Frame, frame_points(c, t)));
    } else {
        let view_times = if c.keyframes.is_empty() { from_start(c, t) } else { vec![t] };
        let views: Option<Vec<Op>> = view_times.into_iter().map(|t| view_at(p, i, t).map(|view| Op::Key(KeyOp::View { cut: c.id, t, view, tolerance: 1.0 / 60.0, aims: Vec::new() }))).collect();
        if let Some(views) = views {
            items.push(("A view keyframe here", Row::Cut, views));
        }
    }
    items.push(("A volume point here", Row::Cut, vec![Op::Sound(SoundOp::PointAt { sound: SoundRef::Cut(c.id), t })]));
    let effect_times = if c.effects.is_empty() { from_start(c, t) } else { vec![t] };
    let effects = effect_times.into_iter().map(|t| Op::Key(KeyOp::Effects { on: Graded::Cut(c.id), t, grade: c.grade_at(t), tolerance: 1.0 / 60.0 })).collect();
    items.push(("An effect keyframe here", Row::Effects, effects));
    items
}

/// Flat cut `c`'s frame keyed at `t` as it is there (`AutoOp::FrameKey`,
/// Kdenlive's whole-frame key: a lane made over the free stretch where a
/// lane has clips elsewhere only — audit 2026-12-01: a second copy here
/// left such a lane out), and at its start first when it has no Frame
/// lanes yet, so the key has one to move from.
fn frame_points(c: &crate::project::Cut, t: f64) -> Vec<Op> {
    let laned = c.automation.iter().any(|a| crate::frame::PARAMS.contains(&a.param.as_str()));
    let times = if laned { vec![t] } else { from_start(c, t) };
    let frame = |t: f64| crate::automation::framed(c.frame.unwrap_or_default(), &c.automation, t);
    times.into_iter().map(|t| Op::Auto(AutoOp::FrameKey { cut: c.id, t, frame: frame(t), tolerance: 1.0 / 60.0 })).collect()
}

/// `t`, and cut `c`'s start before it unless `t` is there.
fn from_start(c: &crate::project::Cut, t: f64) -> Vec<f64> {
    if t - c.start > KEY_GAP { vec![c.start, t] } else { vec![t] }
}

/// Nearer the cut's start than this, a key is the start's own.
const KEY_GAP: f64 = 0.05;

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
        assert_eq!(items.iter().map(|(l, row, _)| (*l, *row)).collect::<Vec<_>>(), [("A speed point here", super::Row::Speed), ("A view keyframe here", super::Row::Cut), ("A volume point here", super::Row::Cut), ("An effect keyframe here", super::Row::Effects)]);
        for (_, _, ops) in items {
            for op in ops {
                e.apply(&op).unwrap();
            }
        }
        let c = &e.cuts[0];
        assert_eq!((c.id, c.speed.keys.iter().map(|k| (k.t, k.rate)).collect::<Vec<_>>()), (a, vec![(2.0, 1.0), (5.0, 1.0)]), "a point at 1×, to drag");
        assert!((e.duration() - before).abs() < 1e-9, "the speed as it was");
        assert_eq!((c.volume.len(), c.volume[0].t, c.volume[0].volume), (1, 5.0, 0.0), "the level as it was");
        let home = crate::view::View::home(crate::view::Projection::Perspective);
        assert_eq!(c.effects.iter().map(|k| k.t).collect::<Vec<_>>(), [2.0, 5.0], "a key of the look there, and at the start (one alone is shown nowhere)");
        let keys: Vec<_> = c.keyframes.iter().map(|k| (k.t, k.view)).collect();
        assert_eq!(keys, [(2.0, home), (5.0, home)], "the view there, and at the start");
        // With keys already: only the one asked for.
        let more = super::at(&e, 0, 7.0);
        assert!(more.iter().filter(|(l, _, _)| l.starts_with("A view") || l.starts_with("An effect")).all(|(_, _, ops)| ops.len() == 1));
        // Past its end: at its end.
        for (_, _, ops) in super::at(&e, 0, 99.0) {
            assert!(ops.iter().all(|op| e.apply(op).is_ok()));
        }
        assert!(super::at(&e, 7, 5.0).is_empty(), "no such cut");
        // An ordinary clip: a point on each Frame lane, at the frame there.
        e.cuts[0].flat = true;
        e.cuts[0].frame = Some(crate::frame::Frame { zoom: 150.0, ..Default::default() });
        let items = super::at(&e, 0, 4.0);
        let (label, row, ops) = &items[1];
        assert_eq!((*label, *row), ("A frame keyframe here", super::Row::Frame));
        for op in ops {
            e.apply(op).unwrap();
        }
        let c = &e.cuts[0];
        assert_eq!(c.automation.len(), 4, "a clip on each lane");
        let zoom = c.automation.iter().find(|a| a.param == "frame.zoom").unwrap();
        assert!(zoom.points.iter().any(|q| (q.t - 4.0).abs() < 1e-9 && q.v == 150.0), "at the frame there");
        assert_eq!(crate::automation::framed(c.frame.unwrap(), &c.automation, 4.0).zoom, 150.0, "nothing moves till dragged");
        // A lane with a clip elsewhere only still gets its point.
        let mut e = Edit::default();
        e.apply(&Op::Cut(CutOp::Add { input: "b.mp4".into(), start: 0.0, end: 10.0, place: Place::End, stabilize: None, lut: None })).unwrap();
        e.cuts[0].flat = true;
        let id = e.cuts[0].id;
        e.apply(&Op::Auto(crate::model::ops::auto::AutoOp::Add { on: crate::model::ops::keys::Graded::Cut(id), param: "frame.zoom".into(), from: 6.0, to: 8.0 })).unwrap();
        let (_, _, ops) = super::at(&e, 0, 2.0).into_iter().find(|(l, _, _)| l.starts_with("A frame")).unwrap();
        e.batch(&ops).unwrap();
        let zooms: Vec<_> = e.cuts[0].automation.iter().filter(|a| a.param == "frame.zoom").map(|a| (a.from, a.to)).collect();
        assert_eq!(zooms, [(0.0, 6.0), (6.0, 8.0)], "a zoom lane over the free stretch");
    }
}
