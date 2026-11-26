//! What's selected on the timeline: one thing at a time (`CORE-API.md` step
//! 5). It was five loose `Option`s, each «select this» clearing the others
//! by hand, and some forgot one: a picked overlay left the cut it was over
//! selected too.

use super::edit::Edit;
use super::ops::SoundRef;
use crate::overlay::ItemRef;
use crate::project::{Id, Own, Project, SoundTrack};

/// Named by id (a point by its sound and time), as the ops name things: a
/// move, a delete before it or an undo leaves it on the same thing, where
/// an index had to be remapped by hand after each (core review, item 1).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Selection {
    #[default]
    None,
    Cut(Id),
    /// A clip on a sound track.
    Clip(Id),
    /// The point at time `.1` (its file's) on a sound's own volume line.
    Point(SoundRef, f64),
    /// An overlay or text item, in the lane of its track the player shows.
    Item(Id),
    /// The marker at clip time `.1` on cut `.0`.
    Mark(Id, f64),
    /// The join before a cut, its transition (user, 2026-11-08: a click on
    /// a crossfade's X picks it) or its stinger.
    Join(Id),
    /// A cut's edge look at its start or end (the user, 2026-11-26: a
    /// transition on the lane couldn't be picked and deleted).
    Edge(Id, super::ops::End),
}

impl Selection {
    /// Cut `i` of `p`.
    pub fn cut_at(p: &Project, i: usize) -> Self {
        p.cuts.get(i).map_or(Selection::None, |c| Selection::Cut(c.id))
    }

    /// Clip `i` on track `w` of `p`.
    pub fn clip_at(p: &Project, w: SoundTrack, i: usize) -> Self {
        p.track(w).clips.get(i).map_or(Selection::None, |c| Selection::Clip(c.id))
    }

    /// Point `k` on `own`'s line in `p`.
    pub fn point_at(p: &Project, own: Own, k: usize) -> Self {
        match (SoundRef::of(own, p), p.own_line(own).and_then(|(keys, _)| keys.get(k))) {
            (Some(sound), Some(key)) => Selection::Point(sound, key.t),
            _ => Selection::None,
        }
    }

    /// Item `r` (its track, lane and place in it) of `p`.
    pub fn item_at(p: &Project, r: ItemRef) -> Self {
        p.item(r).map_or(Selection::None, |it| Selection::Item(it.id))
    }

    /// The marker at clip time `t` on cut `i` of `p`.
    pub fn mark_at(p: &Project, i: usize, t: f64) -> Self {
        p.cuts.get(i).map_or(Selection::None, |c| Selection::Mark(c.id, t))
    }

    /// The join before cut `i` of `p` (none before the first).
    pub fn join_at(p: &Project, i: usize) -> Self {
        p.cuts.get(i).filter(|_| i > 0).map_or(Selection::None, |c| Selection::Join(c.id))
    }

    /// The selected join's cut (the one after it) in `p`, while the join
    /// has an overlap, a look or a stinger: taken away, it's gone.
    pub fn join(self, p: &Project) -> Option<usize> {
        let Selection::Join(id) = self else { return None };
        p.cut_index(id).filter(|&i| i > 0 && (p.cuts[i].crossfade > 0.0 || p.cuts[i].transition.is_some() || p.cuts[i].stinger.is_some()))
    }

    /// The edge look of cut `i` of `p` at `end`.
    pub fn edge_at(p: &Project, i: usize, end: super::ops::End) -> Self {
        p.cuts.get(i).map_or(Selection::None, |c| Selection::Edge(c.id, end))
    }

    /// The selected edge look's cut in `p` and its end, while it's there.
    pub fn edge(self, p: &Project) -> Option<(usize, super::ops::End)> {
        let Selection::Edge(id, end) = self else { return None };
        let i = p.cut_index(id)?;
        let c = &p.cuts[i];
        (if end == super::ops::End::In { c.edge_in.is_some() } else { c.edge_out.is_some() }).then_some((i, end))
    }

    /// The selected marker's cut (its place in `p`) and clip time.
    pub fn mark(self, p: &Project) -> Option<(usize, f64)> {
        let Selection::Mark(id, t) = self else { return None };
        let i = p.cuts.iter().position(|c| c.id == id)?;
        let m = p.cuts[i].marks.iter().find(|m| (m.t - t).abs() < super::ops::cuts::SAME_MARK)?;
        Some((i, m.t))
    }

    /// The selected clip's id — a cut's, a sound clip's or an item's —
    /// what a group holds (gap 8).
    pub fn clip_id(self) -> Option<Id> {
        match self {
            Selection::Cut(id) | Selection::Clip(id) | Selection::Item(id) => Some(id),
            _ => None,
        }
    }

    /// Where the selected cut is in `p`.
    pub fn cut(self, p: &Project) -> Option<usize> {
        let Selection::Cut(id) = self else { return None };
        p.cut_index(id)
    }

    /// The selected sound clip's track and place in `p`.
    pub fn clip(self, p: &Project) -> Option<(SoundTrack, usize)> {
        let Selection::Clip(id) = self else { return None };
        p.clip_index(id)
    }

    /// The selected point's line and place on it in `p`.
    pub fn point(self, p: &Project) -> Option<(Own, usize)> {
        let Selection::Point(sound, t) = self else { return None };
        let own = sound.own(p)?;
        let k = p.own_line(own)?.0.iter().position(|k| (k.t - t).abs() < crate::project::SAME_POINT)?;
        Some((own, k))
    }

    /// The selected item's track, lane and place.
    pub fn item(self, p: &Project) -> Option<ItemRef> {
        let Selection::Item(id) = self else { return None };
        p.item_index(id)
    }

    /// The sound a volume point would go on: the selected point's line, or
    /// the selected clip's own.
    pub fn sound(self, p: &Project) -> Option<Own> {
        match self {
            Selection::Point(..) => self.point(p).map(|(own, _)| own),
            Selection::Clip(_) => self.clip(p).map(|(w, i)| Own::Clip(w, i)),
            _ => None,
        }
    }

    /// The selection after the project changed under it (an undo, a
    /// delete): kept while what it names is there, else nothing.
    pub fn still_valid(self, p: &Project) -> Self {
        let there = match self {
            Selection::None => false,
            Selection::Cut(_) => self.cut(p).is_some(),
            Selection::Clip(_) => self.clip(p).is_some(),
            Selection::Point(..) => self.point(p).is_some(),
            Selection::Item(_) => self.item(p).is_some(),
            Selection::Mark(..) => self.mark(p).is_some(),
            Selection::Join(_) => self.join(p).is_some(),
            Selection::Edge(..) => self.edge(p).is_some(),
        };
        if there { self } else { Selection::None }
    }
}

/// The selection as places in the project rather than ids: what a view
/// that draws by place (the timeline) reads, found once per drawing.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Picked {
    #[default]
    None,
    Cut(usize),
    Clip(SoundTrack, usize),
    Point(Own, usize),
    Item(ItemRef),
    Mark(usize, f64),
    Join(usize),
    Edge(usize, super::ops::End),
}

impl Selection {
    /// Where what it names is in `p`; nothing if it's gone.
    pub fn picked(self, p: &Project) -> Picked {
        let found = match self {
            Selection::None => None,
            Selection::Cut(_) => self.cut(p).map(Picked::Cut),
            Selection::Clip(_) => self.clip(p).map(|(w, i)| Picked::Clip(w, i)),
            Selection::Point(..) => self.point(p).map(|(o, k)| Picked::Point(o, k)),
            Selection::Item(_) => self.item(p).map(Picked::Item),
            Selection::Mark(..) => self.mark(p).map(|(i, t)| Picked::Mark(i, t)),
            Selection::Join(_) => self.join(p).map(Picked::Join),
            Selection::Edge(..) => self.edge(p).map(|(i, e)| Picked::Edge(i, e)),
        };
        found.unwrap_or_default()
    }
}

impl Picked {
    pub fn cut(self) -> Option<usize> {
        if let Picked::Cut(i) = self { Some(i) } else { None }
    }
    pub fn clip(self) -> Option<(SoundTrack, usize)> {
        if let Picked::Clip(w, i) = self { Some((w, i)) } else { None }
    }
    pub fn point(self) -> Option<(Own, usize)> {
        if let Picked::Point(o, k) = self { Some((o, k)) } else { None }
    }
    pub fn item(self) -> Option<ItemRef> {
        if let Picked::Item(r) = self { Some(r) } else { None }
    }
    pub fn mark(self) -> Option<(usize, f64)> {
        if let Picked::Mark(i, t) = self { Some((i, t)) } else { None }
    }
    pub fn join(self) -> Option<usize> {
        if let Picked::Join(i) = self { Some(i) } else { None }
    }
    pub fn edge(self) -> Option<(usize, super::ops::End)> {
        if let Picked::Edge(i, e) = self { Some((i, e)) } else { None }
    }
}

impl Edit {
    /// Deletes what `s` names, as one undo step, through its op; false if
    /// it isn't there.
    pub fn delete(&mut self, s: Selection) -> bool {
        use super::ops::{Op, clips::ClipOp, cuts::CutOp, items::ItemOp, sound::SoundOp};
        if s.still_valid(self) == Selection::None {
            return false;
        }
        let op = match s {
            Selection::None => return false,
            Selection::Cut(cut) => Op::Cut(CutOp::Delete { cut }),
            Selection::Clip(clip) => Op::Clip(ClipOp::Delete { clip }),
            Selection::Point(sound, t) => Op::Sound(SoundOp::DeletePoint { sound, t }),
            Selection::Item(item) => Op::Item(ItemOp::Delete { item }),
            Selection::Mark(cut, t) => Op::Cut(CutOp::Unmark { cut, t }),
            // Everything on a join — its stinger, its look, its overlap —
            // one undo step.
            Selection::Join(cut) => {
                let Some(c) = self.cut_index(cut).map(|i| &self.cuts[i]) else { return false };
                let mut ops = Vec::new();
                if c.stinger.is_some() {
                    ops.push(Op::Cut(CutOp::Stinger { cut, stinger: None }));
                }
                if c.transition.is_some() {
                    ops.push(Op::Cut(CutOp::Transition { cut, look: None }));
                }
                if c.crossfade > 0.0 {
                    ops.push(Op::Cut(CutOp::Crossfade { cut, seconds: 0.0 }));
                }
                self.begin();
                let done = ops.iter().all(|op| self.apply(op).is_ok());
                self.commit();
                return done;
            }
            Selection::Edge(cut, end) => Op::Cut(CutOp::Edge { cut, end, look: None, seconds: 0.0 }),
        };
        self.apply(&op).is_ok()
    }
}

#[cfg(test)]
mod tests {
    use crate::overlay::Track;
    use super::*;
    use crate::project::{Cut, VolumeKey};
    use std::path::PathBuf;

    fn edit() -> Edit {
        let mut e = Edit::default();
        e.cuts = vec![Cut::new(PathBuf::from("a"), 0.0, 4.0), Cut::new(PathBuf::from("b"), 0.0, 3.0)];
        e.cuts[0].volume = vec![VolumeKey { t: 1.0, volume: -6.0, curve: 0.0 }];
        e.cuts[1].crossfade = 0.5;
        e.track_mut(SoundTrack::Music).append_part(PathBuf::from("song"), 0.0, 0.0, 5.0);
        e.lane_mut(Track::Text, 0).items.push(crate::overlay::Item { id: 0, input: PathBuf::new(), text: Some(Default::default()), at: 0.0, start: 0.0, end: 5.0, motion: Vec::new(), effects: Vec::new(), bars: None, automation: Vec::new(), kind: None, style: None, group: None });
        e.settle_ids();
        e
    }

    fn every(e: &Edit) -> [Selection; 5] {
        [Selection::cut_at(e, 1), Selection::clip_at(e, SoundTrack::Music, 0), Selection::point_at(e, Own::Cut(0), 0), Selection::item_at(e, (Track::Text, 0, 0)), Selection::join_at(e, 1)]
    }

    #[test]
    fn each_kind_is_found_by_its_place_and_gone_when_it_is() {
        let e = edit();
        let [cut, clip, point, item, join] = every(&e);
        assert_eq!(join.picked(&e), Picked::Join(1));
        assert_eq!(Selection::join_at(&e, 0), Selection::None, "none before the first cut");
        assert_eq!(cut.picked(&e), Picked::Cut(1));
        assert_eq!(clip.picked(&e), Picked::Clip(SoundTrack::Music, 0));
        assert_eq!(point.picked(&e), Picked::Point(Own::Cut(0), 0));
        assert_eq!(item.picked(&e), Picked::Item((Track::Text, 0, 0)));
        assert_eq!(Selection::mark_at(&e, 0, 2.0).picked(&e), Picked::None, "no marker there");
        let mut gone = edit();
        gone.delete(cut);
        assert_eq!(cut.picked(&gone), Picked::None);
    }

    /// The user (2026-11-26): a stinger on the lane couldn't be picked
    /// and deleted (a join counted only an overlap or a look), nor an
    /// edge look at all.
    #[test]
    fn a_stinger_and_an_edge_look_are_picked_and_deleted() {
        use crate::model::ops::End;
        let mut e = edit();
        e.cuts[1].stinger = Some(crate::stinger::Stinger { file: "leaks.mp4".into(), start: 0.0, end: 1.0, cut_at: 0.5, blend: Default::default(), level: 0.0, sound: true, muted: false });
        e.cuts[1].edge_in = Some(crate::project::Edge { look: crate::transition::Look::EdgeBlur, seconds: 0.5, params: Default::default() });
        let (join, edge) = (Selection::join_at(&e, 1), Selection::edge_at(&e, 1, End::In));
        assert_eq!((join.picked(&e), edge.picked(&e)), (Picked::Join(1), Picked::Edge(1, End::In)));
        assert_eq!(Selection::edge_at(&e, 1, End::Out).picked(&e), Picked::None, "no look there");
        assert!(e.delete(join) && e.cuts[1].stinger.is_none());
        assert!(e.delete(edge) && e.cuts[1].edge_in.is_none());
        assert!(e.undo() && e.undo() && e.cuts[1].stinger.is_some() && e.cuts[1].edge_in.is_some(), "a step each");
    }

    #[test]
    fn each_kind_deletes_as_one_undo_step() {
        for k in 0..5 {
            let mut e = edit();
            let s = every(&e)[k];
            assert!(e.delete(s), "{s:?}");
            assert_eq!(s.still_valid(&e), Selection::None, "{s:?} gone");
            assert!(e.undo() && s.still_valid(&e) == s, "{s:?} back after one undo");
        }
    }

    #[test]
    fn what_is_not_there_is_left_alone() {
        let mut e = edit();
        for s in [Selection::None, Selection::Cut(99), Selection::Clip(99), Selection::Point(SoundRef::Cut(2), 0.5), Selection::Item(99)] {
            assert!(!e.delete(s), "{s:?}");
        }
        assert!(!e.undo(), "no undo step taken");
    }

    #[test]
    fn a_selection_stays_on_its_thing_through_edits() {
        let mut e = edit();
        let (second, point) = (Selection::cut_at(&e, 1), Selection::point_at(&e, Own::Cut(0), 0));
        // The cut before deleted: the selected one is now first, still it,
        // and the point (on the cut deleted) is gone.
        e.delete(Selection::cut_at(&e, 0));
        assert_eq!((second.cut(&e), point.still_valid(&e)), (Some(0), Selection::None));
        // Moved, still it.
        e.undo();
        e.move_cut(1, 0);
        assert_eq!(second.cut(&e), Some(0));
        assert_eq!(point.point(&e), Some((Own::Cut(1), 0)), "the point follows its cut");
    }
}
