//! Automation lanes (gap 39): under the cuts' Effects row, and under an
//! overlay or text lane's rows. One lane per value that something there
//! moves or the panel asked for (◆), each showing every owner's clips for
//! it — a block over its stretch, its curve, its points with their values
//! — the value's range the lane's height; under them a row for each thing
//! fixed on a whole owner and set in the panel (a style, a LUT, a
//! picture's kind), a named bar. One `Lanes` serves both canvases: its
//! owners are the cuts or the lane's items.

use super::*;
use crate::automation::AutoClip;
use super::super::automation_ui::{AutoMsg, AutoOn, Param};

/// A point's dot, half its side.
const DOT: f32 = 3.5;
/// A point's value tag's height.
const TAG_H: f32 = 12.0;

/// A run of automation lanes on a canvas.
pub(super) struct Lanes<'a> {
    pub t: &'a Timeline,
    pub params: Vec<Param>,
    /// The row they fold under («Effects», «Motion»): its name, its top
    /// and height (where its marks go while folded), and the first lane's
    /// top.
    pub name: &'static str,
    pub row_top: f32,
    pub row_h: f32,
    pub top: f32,
    pub folded: bool,
    pub owners: Vec<Owner<'a>>,
    /// The rows of what's fixed on the owners (`automation_ui::FIXED`),
    /// under the value lanes: a bar each, set in the panel only.
    pub fixed: Vec<&'static str>,
}

/// Whose clips a lane shows: where it starts on the edit, its own start
/// and length (clip or own time), its clips.
pub(super) struct Owner<'a> {
    pub on: AutoOn,
    pub from: f64,
    pub start: f64,
    pub len: f64,
    /// How it reads its own time (a cut's speed; text and pictures 1×).
    pub speed: &'a crate::speed::Speed,
    pub clips: &'a [AutoClip],
    /// What's fixed on it: (row, what), `automation_ui::fixed_of_cut`.
    pub fixed: Vec<(&'static str, String)>,
}

impl Owner<'_> {
    /// Edit time of its own time `t` (the time seam).
    fn edit(&self, t: f64) -> f64 {
        self.from + self.speed.edit_secs(self.start, t)
    }

    /// Its own time at edit time `edit_t`.
    fn own(&self, edit_t: f64) -> f64 {
        self.speed.clip_after(self.start, edit_t - self.from)
    }

    /// Its own time at its end.
    fn end(&self) -> f64 {
        self.speed.clip_after(self.start, self.len)
    }
}

/// What a press on a lane meets (an owner by its place in `owners`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum LaneHit {
    Point { lane: usize, owner: usize, t: f64 },
    Value { lane: usize, owner: usize, t: f64, v: f64 },
    Edge { lane: usize, owner: usize, at: f64, start: bool },
    Clip { lane: usize, owner: usize, at: f64 },
    Empty { lane: usize, owner: usize },
}

impl LaneHit {
    pub(super) fn pointer(self) -> mouse::Interaction {
        use mouse::Interaction as I;
        match self {
            LaneHit::Empty { .. } => I::Crosshair,
            LaneHit::Point { .. } | LaneHit::Clip { .. } => I::Grab,
            LaneHit::Edge { .. } => I::ResizingHorizontally,
            LaneHit::Value { .. } => I::ResizingVertically,
        }
    }
}

/// A drag on a lane: a point (its time now), its value tag (from `y0`,
/// the value `from` then), a clip's edge (a time inside it, the edge's
/// time `to` now: trimmed once let go, its points hidden till then), a clip
/// pressed (moved once dragged a little, else a point added where it was
/// pressed), a clip drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum LaneDrag {
    /// `scale`: its clip's scale when pressed, kept for the whole drag
    /// (refitted to the point as it moved, the point ran away).
    Point { lane: usize, owner: usize, from: f64, scale: (f64, f64) },
    Value { lane: usize, owner: usize, t: f64, y0: f32, from: f64 },
    Edge { lane: usize, owner: usize, at: f64, start: bool, to: f64 },
    Body { lane: usize, owner: usize, at: f64, x0: f32, y0: f32, moved: bool },
    New { lane: usize, owner: usize, x0: f32, x1: f32 },
}

impl Lanes<'_> {
    /// Their height together: none while folded.
    pub(super) fn height(&self) -> f32 {
        if self.folded { 0.0 } else { self.rows() as f32 * AUTO }
    }

    /// Its lanes: the values', then the fixed rows.
    fn rows(&self) -> usize {
        self.params.len() + self.fixed.len()
    }

    /// Their row's name: «▾ Effects» open, «▸ Effects (2)» folded with two
    /// lanes under it.
    pub(super) fn tag(&self) -> String {
        match (self.folded, self.rows()) {
            (_, 0) => self.name.to_owned(),
            (true, n) => format!("▸ {} ({n})", self.name),
            (false, _) => format!("▾ {}", self.name),
        }
    }

    pub(super) fn lane(&self, i: usize) -> (f32, f32) {
        (self.top + i as f32 * AUTO, AUTO)
    }

    /// Clip `clip`'s scale on lane `i`, bottom to top: its own points'
    /// span with a margin (gap 108, `fit`; each clip its own, the user,
    /// 2026-11-15), or its value's whole range where the lane is set to
    /// Absolute.
    pub(super) fn range(&self, i: usize, clip: &AutoClip) -> (f64, f64) {
        let param = self.params[i];
        if self.t.absolute.contains(&param) {
            return param.range();
        }
        fit(clip.points.iter().map(|p| p.v), param.range())
    }

    /// The height on lane `i` of clip `clip`'s value `v`, its scale top to
    /// bottom.
    pub(super) fn y(&self, i: usize, clip: &AutoClip, v: f64) -> f32 {
        self.y_on(i, self.range(i, clip), v)
    }

    /// The height on lane `i` of value `v` on scale `(lo, hi)`.
    fn y_on(&self, i: usize, (lo, hi): (f64, f64), v: f64) -> f32 {
        let (top, h) = self.lane(i);
        top + h - 4.0 - ((v - lo) / (hi - lo)).clamp(0.0, 1.0) as f32 * (h - 8.0)
    }

    /// Clip `clip`'s value at height `y` on lane `i`.
    pub(super) fn value(&self, i: usize, clip: &AutoClip, y: f32) -> f64 {
        self.value_on(i, self.range(i, clip), y)
    }

    /// The value at height `y` on lane `i` on scale `(lo, hi)`.
    fn value_on(&self, i: usize, (lo, hi): (f64, f64), y: f32) -> f64 {
        let (top, h) = self.lane(i);
        lo + ((top + h - 4.0 - y) / (h - 8.0)).clamp(0.0, 1.0) as f64 * (hi - lo)
    }

    pub(super) fn x(&self, o: &Owner, t: f64, b: Rectangle) -> f32 {
        self.t.x(o.edit(t), b)
    }

    /// `t` (own time) on `o`'s start or end when within `SNAP` pixels of
    /// it, as the timeline's edges snap (the user, 2026-11-10); free with
    /// snapping off or `free` (Shift).
    pub(super) fn snapped(&self, o: &Owner, t: f64, b: Rectangle, free: bool) -> f64 {
        if free || !self.t.snapping {
            return t;
        }
        let x = self.x(o, t, b);
        let near = |e: f64| (self.x(o, e, b) - x).abs();
        [o.start, o.end()].into_iter().filter(|&e| near(e) < super::SNAP).min_by(|&a, &c| near(a).total_cmp(&near(c))).unwrap_or(t)
    }

    /// Owner `o`'s time at `x`.
    pub(super) fn own_time(&self, o: &Owner, x: f32, b: Rectangle) -> f64 {
        o.own(self.t.t(x, b))
    }

    /// `o`'s clips on lane `i`, with their edges in pixels cut to its stretch.
    fn clips<'b>(&'b self, i: usize, o: &'b Owner, b: Rectangle) -> impl Iterator<Item = (&'b AutoClip, f32, f32)> + 'b {
        let name = self.params[i].name();
        let (start, end) = (o.start, o.end());
        o.clips.iter().filter(move |a| a.param == name && a.to > start && a.from < end).map(move |a| (a, self.x(o, a.from.max(start), b), self.x(o, a.to.min(end), b)))
    }

    /// The open lane at height `y`.
    pub(super) fn lane_at(&self, y: f32) -> Option<usize> {
        if self.folded || y < self.top || y >= self.top + self.height() {
            return None;
        }
        Some(((y - self.top) / AUTO) as usize)
    }

    /// The point's value tag at (`x`, `y`) on lane `i`, kept in the lane.
    pub(super) fn value_tag(&self, i: usize, x: f32, y: f32, v: f64) -> Rectangle {
        let (top, h) = self.lane(i);
        let w = self.params[i].label(v).chars().count() as f32 * 5.6 + 6.0;
        Rectangle::new(Point::new(x + DOT + 2.0, (y - TAG_H / 2.0).clamp(top + 1.0, top + h - TAG_H - 1.0)), Size::new(w, TAG_H))
    }

    /// What a press at `p` meets: a value tag, a point, a clip's edge or
    /// body, or empty lane over an owner. Through a crossfade either cut's
    /// clips are found.
    pub(super) fn hit(&self, p: Point, b: Rectangle) -> Option<LaneHit> {
        // A fixed row is only shown: it's set in the panel.
        let lane = self.lane_at(p.y).filter(|&l| l < self.params.len())?;
        let reach = |o: &Owner| p.x >= self.t.x(o.from, b) - 4.0 && p.x <= self.t.x(o.from + o.len, b) + 4.0;
        for (owner, o) in self.owners.iter().enumerate().rev().filter(|(_, o)| reach(o)) {
            if let Some(hit) = self.clip_hit(lane, owner, o, p, b) {
                return Some(hit);
            }
        }
        let under = self.owners.iter().rposition(|o| p.x >= self.t.x(o.from, b) && p.x <= self.t.x(o.from + o.len, b))?;
        Some(LaneHit::Empty { lane, owner: under })
    }

    fn clip_hit(&self, lane: usize, owner: usize, o: &Owner, p: Point, b: Rectangle) -> Option<LaneHit> {
        for (clip, l, r) in self.clips(lane, o, b) {
            let shown = |q: &&crate::automation::AutoPoint| {
                let x = self.x(o, q.t, b);
                x >= l - 0.5 && x <= r + 0.5
            };
            if let Some(q) = clip.points.iter().filter(shown).find(|q| self.value_tag(lane, self.x(o, q.t, b), self.y(lane, clip, q.v), q.v).contains(p)) {
                return Some(LaneHit::Value { lane, owner, t: q.t, v: q.v });
            }
            if let Some(q) = clip.points.iter().filter(shown).find(|q| (self.x(o, q.t, b) - p.x).abs() <= DOT + 2.0 && (self.y(lane, clip, q.v) - p.y).abs() <= DOT + 2.0) {
                return Some(LaneHit::Point { lane, owner, t: q.t });
            }
            let at = (clip.from + clip.to) / 2.0;
            if (p.x - l).abs() <= 4.0 || (p.x - r).abs() <= 4.0 {
                return Some(LaneHit::Edge { lane, owner, at, start: (p.x - l).abs() <= (p.x - r).abs() });
            }
            if p.x > l && p.x < r {
                return Some(LaneHit::Clip { lane, owner, at: self.own_time(o, p.x, b) });
            }
        }
        None
    }

    /// A left press: the drag it starts, or (Ctrl on a point) the message.
    pub(super) fn press(&self, hit: LaneHit, p: Point, ctrl: bool) -> Result<LaneDrag, Message> {
        Ok(match hit {
            LaneHit::Point { lane, owner, t } if ctrl => return Err(Message::Auto(AutoMsg::PointDelete { on: self.owners[owner].on, param: self.params[lane], t })),
            LaneHit::Point { lane, owner, t } => {
                let clip = self.clip_at(lane, owner, t).ok_or(Message::ScrubDone)?;
                LaneDrag::Point { lane, owner, from: t, scale: self.range(lane, clip) }
            }
            LaneHit::Value { lane, owner, t, v } => LaneDrag::Value { lane, owner, t, y0: p.y, from: v },
            LaneHit::Edge { lane, owner, at, start } => {
                let clip = self.clip_at(lane, owner, at).ok_or(Message::ScrubDone)?;
                LaneDrag::Edge { lane, owner, at, start, to: if start { clip.from } else { clip.to } }
            }
            LaneHit::Clip { lane, owner, at } => LaneDrag::Body { lane, owner, at, x0: p.x, y0: p.y, moved: false },
            LaneHit::Empty { lane, owner } => LaneDrag::New { lane, owner, x0: p.x, x1: p.x },
        })
    }

    /// A right-click: a point's ease turned on, or a clip taken away.
    pub(super) fn right(&self, p: Point, b: Rectangle) -> Option<Message> {
        let of = |lane: usize, owner: usize| (self.owners[owner].on, self.params[lane]);
        match self.hit(p, b)? {
            LaneHit::Point { lane, owner, t } | LaneHit::Value { lane, owner, t, .. } => {
                let (on, param) = of(lane, owner);
                Some(Message::Auto(AutoMsg::Ease { on, param, t }))
            }
            LaneHit::Clip { lane, owner, at: t } | LaneHit::Edge { lane, owner, at: t, .. } => {
                let (on, param) = of(lane, owner);
                Some(Message::Auto(AutoMsg::Delete { on, param, at: t }))
            }
            LaneHit::Empty { .. } => None,
        }
    }

    /// The clip of lane `lane` on owner `owner` covering `at`.
    fn clip_at(&self, lane: usize, owner: usize, at: f64) -> Option<&AutoClip> {
        let name = self.params[lane].name();
        self.owners.get(owner)?.clips.iter().find(|a| a.param == name && a.covers(at))
    }

    /// A drag moved to `p`: the message it sends, its state kept on the
    /// clip as the clip moves. Shift held: a value tag's finer steps; Alt:
    /// free of snapping.
    pub(super) fn drag(&self, drag: &mut LaneDrag, p: Point, b: Rectangle, held: iced::keyboard::Modifiers) -> Option<Message> {
        let (fine, free) = (held.shift(), held.alt());
        match drag {
            LaneDrag::New { owner, x0, x1, .. } => {
                let o = &self.owners[*owner];
                let snap = |x: f32| self.x(o, self.snapped(o, self.own_time(o, x, b), b, free), b);
                (*x0, *x1) = (snap(*x0), snap(p.x));
                None
            }
            // Up is more: a 120th of the range a pixel in 200ths, Shift a
            // tenth of that in 1000ths, as a sound clip's dB tag drags.
            LaneDrag::Value { lane, owner, t, y0, from } => {
                let param = self.params[*lane];
                let (lo, hi) = param.range();
                let (per_px, step) = if fine { ((hi - lo) / 1200.0, (hi - lo) / 1000.0) } else { ((hi - lo) / 120.0, (hi - lo) / 200.0) };
                let v = (*from + ((*y0 - p.y) as f64 * per_px / step).round() * step).clamp(lo, hi);
                Some(Message::Auto(AutoMsg::Point { on: self.owners[*owner].on, param, from: Some(*t), t: *t, v }))
            }
            LaneDrag::Point { lane, owner, from, scale } => {
                let clip = self.clip_at(*lane, *owner, *from)?;
                let o = &self.owners[*owner];
                let t = self.own_time(o, p.x, b).clamp(clip.from, clip.to);
                let message = AutoMsg::Point { on: o.on, param: self.params[*lane], from: Some(*from), t, v: self.value_on(*lane, *scale, p.y) };
                *from = t;
                Some(Message::Auto(message))
            }
            // Only drawn while dragged (the user, 2026-11-10): trimmed in one
            // step when let go, from the clip as it was.
            LaneDrag::Edge { lane, owner, at, start, to } => {
                let clip = self.clip_at(*lane, *owner, *at)?;
                let o = &self.owners[*owner];
                let shortest = crate::model::ops::auto::SHORTEST;
                let t = self.snapped(o, self.own_time(o, p.x, b), b, free);
                if let Some(t) = crate::automation::trim_to(*start, (clip.from, clip.to), (o.start, o.end()), shortest, t) {
                    *to = t;
                }
                None
            }
            LaneDrag::Body { lane, owner, at, x0, moved, .. } => {
                if !*moved && (p.x - *x0).abs() <= 3.0 {
                    return None;
                }
                *moved = true;
                let clip = self.clip_at(*lane, *owner, *at)?;
                let o = &self.owners[*owner];
                let len = clip.to - clip.from;
                let from = clip.from + self.own_time(o, p.x, b) - self.own_time(o, *x0, b);
                // Its start onto an edge, else its end.
                let start = self.snapped(o, from, b, free);
                let from = if start != from { start } else { self.snapped(o, from + len, b, free) - len };
                let from = from.clamp(o.start, (o.end() - len).max(o.start));
                let message = AutoMsg::Move { on: o.on, param: self.params[*lane], at: *at, from };
                *at += from - clip.from;
                // Only by what it moved: held on an edge, the pointer's
                // way past it adds up until it pulls free.
                *x0 += self.x(o, from, b) - self.x(o, clip.from, b);
                Some(Message::Auto(message))
            }
        }
    }

    /// A drag let go: a clip drawn, or a press on a clip that didn't move
    /// adding a point there; the rest close their undo step.
    pub(super) fn release(&self, drag: LaneDrag, b: Rectangle) -> Option<Message> {
        match drag {
            LaneDrag::New { lane, owner, x0, x1 } if (x1 - x0).abs() > 4.0 => {
                let o = &self.owners[owner];
                Some(Message::Auto(AutoMsg::Add { on: o.on, param: self.params[lane], from: self.own_time(o, x0, b), to: self.own_time(o, x1, b) }))
            }
            LaneDrag::New { .. } => None,
            // Let go where it was pressed: nothing trimmed (a click on the
            // edge of a clip hanging past its owner trimmed it, audit A1).
            LaneDrag::Edge { lane, owner, at, start, to } => {
                let clip = self.clip_at(lane, owner, at)?;
                let was = if start { clip.from } else { clip.to };
                ((to - was).abs() > 1e-9).then(|| Message::Auto(AutoMsg::Trim { on: self.owners[owner].on, param: self.params[lane], at, start, t: to }))
            }
            LaneDrag::Body { lane, owner, at, moved: false, y0, .. } => {
                let v = self.value(lane, self.clip_at(lane, owner, at)?, y0);
                Some(Message::Auto(AutoMsg::Point { on: self.owners[owner].on, param: self.params[lane], from: None, t: at, v }))
            }
            _ => Some(Message::ScrubDone),
        }
    }

    /// The lanes: their ground, each owner's clips with their curves and
    /// points, and a rectangle being drawn; folded, marks in the Effects row.
    pub(super) fn draw(&self, frame: &mut Frame, theme: &Theme, b: Rectangle, drag: Option<&LaneDrag>) {
        if self.folded {
            self.draw_folded(frame, b);
            return;
        }
        let ground = theme.extended_palette().background.weak.color.scale_alpha(0.18);
        for i in 0..self.params.len() {
            let (top, h) = self.lane(i);
            frame.fill(&Path::rectangle(Point::new(0.0, top + 1.0), Size::new(b.width, h - 2.0)), ground);
            for (k, o) in self.owners.iter().enumerate() {
                for (clip, l, r) in self.clips(i, o, b) {
                    match drag {
                        Some(&LaneDrag::Edge { lane, owner, at, start, to }) if (lane, owner) == (i, k) && clip.covers(at) => {
                            let x = self.x(o, to, b);
                            self.clip_block(frame, i, if start { (x, r) } else { (l, x) });
                        }
                        // The clip a point is dragged on keeps its scale.
                        Some(&LaneDrag::Point { lane, owner, from, scale }) if (lane, owner) == (i, k) && clip.covers(from) => self.draw_clip(frame, i, o, clip, (l, r), b, scale),
                        _ => self.draw_clip(frame, i, o, clip, (l, r), b, self.range(i, clip)),
                    }
                }
            }
        }
        for (k, row) in self.fixed.iter().enumerate() {
            let i = self.params.len() + k;
            let (top, h) = self.lane(i);
            frame.fill(&Path::rectangle(Point::new(0.0, top + 1.0), Size::new(b.width, h - 2.0)), ground);
            for o in &self.owners {
                if let Some((_, what)) = o.fixed.iter().find(|(r, _)| r == row) {
                    self.fixed_bar(frame, i, (self.x(o, o.start, b), self.x(o, o.end(), b)), what);
                }
            }
        }
        if let Some(&LaneDrag::New { lane, x0, x1, .. }) = drag {
            let (top, h) = self.lane(lane);
            frame.stroke(&Path::rectangle(Point::new(x0.min(x1), top + 2.0), Size::new((x1 - x0).abs(), h - 4.0)), Stroke::default().with_width(1.5).with_color(EFFECT_MARK));
        }
    }

    /// A fixed effect's bar on lane `i`, from `l` to `r`, named: no curve,
    /// no points, set in the panel.
    fn fixed_bar(&self, frame: &mut Frame, i: usize, (l, r): (f32, f32), what: &str) {
        let (top, h) = self.lane(i);
        let bar = Path::rectangle(Point::new(l, top + 4.0), Size::new((r - l).max(1.0), h - 8.0));
        frame.fill(&bar, EFFECT_MARK.scale_alpha(0.3));
        // Named where it has room.
        if r - l < 40.0 {
            return;
        }
        frame.fill_text(Text { content: what.to_owned(), position: Point::new(l + 6.0, top + h / 2.0), color: iced::Color::WHITE, size: 11.0.into(), align_y: Vertical::Center, ..Default::default() });
    }

    /// A clip's block on lane `i`, from `l` to `r`.
    fn clip_block(&self, frame: &mut Frame, i: usize, (l, r): (f32, f32)) {
        let (top, h) = self.lane(i);
        let block = Path::rectangle(Point::new(l, top + 2.0), Size::new((r - l).max(1.0), h - 4.0));
        frame.fill(&block, EFFECT_MARK.scale_alpha(0.18));
        frame.stroke(&block, Stroke::default().with_width(1.0).with_color(EFFECT_MARK.scale_alpha(0.7)));
    }

    /// Clip `clip` on lane `i` on scale `scale` (its own, or the one a drag
    /// on it keeps).
    #[allow(clippy::too_many_arguments)]
    fn draw_clip(&self, frame: &mut Frame, i: usize, o: &Owner, clip: &AutoClip, (l, r): (f32, f32), b: Rectangle, scale: (f64, f64)) {
        self.clip_block(frame, i, (l, r));
        // Its owner's time walked once (`Speed::walk`): solving each pixel
        // back to a ramp's clip time slowed playing to 5 fps (2026-12-01).
        let (from, to) = (self.t.t(l, b), self.t.t(r, b));
        let per_px = (to - from) / f64::from((r - l).max(1.0));
        let a = self.own_time(o, l, b);
        let (at, points) = (o.edit(a), o.speed.walk(a, self.own_time(o, r, b), 3.0 * per_px));
        let curve = Path::new(|p| {
            for (k, &(t, secs)) in points.iter().enumerate() {
                let point = Point::new(self.t.x(at + secs, b), self.y_on(i, scale, clip.value_at(t)));
                if k == 0 { p.move_to(point) } else { p.line_to(point) }
            }
        });
        frame.stroke(&curve, Stroke::default().with_width(1.5).with_color(EFFECT_MARK));
        // A fitted scale says its span, faint at the clip's right, so a
        // curve filling the lane isn't read as the whole range.
        let (lo, hi) = scale;
        if scale != self.params[i].range() && r - l > 90.0 {
            let (top, _) = self.lane(i);
            let span = format!("{}…{}", self.params[i].label(lo), self.params[i].label(hi));
            frame.fill_text(Text { content: span, position: Point::new(r - 4.0, top + 3.0), color: EFFECT_MARK.scale_alpha(0.75), size: 9.0.into(), align_x: iced::advanced::text::Alignment::Right, ..Default::default() });
        }
        for q in &clip.points {
            let x = self.x(o, q.t, b);
            if x >= l - 0.5 && x <= r + 0.5 {
                let y = self.y_on(i, scale, q.v);
                frame.fill(&Path::rectangle(Point::new(x - DOT, y - DOT), Size::new(2.0 * DOT, 2.0 * DOT)), EFFECT_MARK);
                let tag = self.value_tag(i, x, y, q.v);
                frame.fill(&Path::rounded_rectangle(tag.position(), tag.size(), 2.0.into()), iced::Color::from_rgba(0.0, 0.0, 0.0, 0.65));
                frame.fill_text(Text { content: self.params[i].label(q.v), position: Point::new(tag.x + 3.0, tag.y + TAG_H / 2.0), color: iced::Color::WHITE, size: 10.0.into(), align_y: Vertical::Center, ..Default::default() });
            }
        }
    }

    /// Folded, the Effects row marks where clips move a value and where
    /// their points are (the user, 2026-11-10: it was empty).
    fn draw_folded(&self, frame: &mut Frame, b: Rectangle) {
        let mid = self.row_top + self.row_h / 2.0;
        for o in &self.owners {
            if !o.fixed.is_empty() {
                frame.fill(&Path::rectangle(Point::new(self.x(o, o.start, b), mid - 1.0), Size::new((self.x(o, o.end(), b) - self.x(o, o.start, b)).max(1.0), 2.0)), EFFECT_MARK.scale_alpha(0.3));
            }
            for i in 0..self.params.len() {
                for (clip, l, r) in self.clips(i, o, b) {
                    frame.fill(&Path::rectangle(Point::new(l, mid - 1.0), Size::new((r - l).max(1.0), 2.0)), EFFECT_MARK.scale_alpha(0.45));
                    for q in &clip.points {
                        let x = self.x(o, q.t, b);
                        if x >= l - 0.5 && x <= r + 0.5 {
                            frame.fill(&key_mark(x, mid, Ease::Smooth), EFFECT_MARK);
                        }
                    }
                }
            }
        }
    }

    /// The lanes' names in the header column.
    pub(super) fn draw_heads(&self, frame: &mut Frame, theme: &Theme) {
        if self.folded {
            return;
        }
        let ink = theme.extended_palette().background.base.text.scale_alpha(0.6);
        let names = self.params.iter().map(|p| p.title()).chain(self.fixed.iter().copied());
        for (i, name) in names.enumerate() {
            let (top, h) = self.lane(i);
            head_cell(frame, top, h, EFFECT_MARK);
            frame.fill_text(Text { content: name.to_owned(), position: Point::new(PICK + 14.0, top + h / 2.0), color: ink, size: 11.0.into(), align_y: Vertical::Center, ..Default::default() });
        }
    }

    /// The value lane whose head is at `p`, for its scale's menu.
    pub(super) fn head_at(&self, p: Point) -> Option<Param> {
        (p.x < HEAD).then_some(())?;
        self.params.get(self.lane_at(p.y)?).copied()
    }

    /// Whether `p` is on the Effects row's name, folding the lanes (while
    /// there are any).
    pub(super) fn on_tag(&self, p: Point) -> bool {
        self.rows() > 0 && p.x < HEAD && fold_tag(&self.tag(), self.row_top + self.row_h / 2.0).contains(p)
    }
}

/// A lane's scale fitted to its points' `values` (gap 108): their span
/// with a fifth of it either side, at least a twentieth of the value's
/// `full` range, kept inside it; the full range with no points.
pub(super) fn fit(values: impl Iterator<Item = f64>, full: (f64, f64)) -> (f64, f64) {
    let (lo, hi) = values.fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), v| (lo.min(v), hi.max(v)));
    if lo > hi {
        return full;
    }
    let least = (full.1 - full.0) / 20.0;
    let pad = ((hi - lo) / 5.0).max((least - (hi - lo)) / 2.0).max(0.0);
    let (a, b) = ((lo - pad).max(full.0), (hi + pad).min(full.1));
    // Pushed off one end: the room given to the other, the span kept.
    let width = (hi - lo + 2.0 * pad).min(full.1 - full.0);
    if a == full.0 { (a, a + width) } else if b == full.1 { (b - width, b) } else { (a, b) }
}

impl Timeline {
    /// The cuts' Effects row's lanes (false) or their Frame row's (true).
    pub(super) fn cut_group(&self, frame: bool) -> Lanes<'_> {
        if frame { self.frame_lanes() } else { self.cut_lanes() }
    }

    /// The cuts' Frame row (gap 107): a lane for each of the frame's
    /// values, all four once it's open, each showing the cuts' clips for it.
    pub(super) fn frame_lanes(&self) -> Lanes<'_> {
        // Ordinary cuts only: a 360 cut's frame is its view (the audit).
        let owners: Vec<Owner> = self.blocks.iter().enumerate().filter(|(_, c)| c.cut.flat).map(|(i, c)| Owner { on: AutoOn::Cut(i), from: c.from, start: c.cut.start, len: c.len(), speed: &c.cut.speed, clips: &c.cut.automation, fixed: Vec::new() }).collect();
        let params = (0..crate::frame::PARAMS.len()).map(Param::Frame).collect();
        Lanes { t: self, params, name: "Frame", row_top: self.rows.frame_top, row_h: EFFECTS, top: self.rows.frame_auto_top, folded: self.folds.frame, owners, fixed: Vec::new() }
    }

    /// The cuts' automation lanes, under their Effects row.
    pub(super) fn cut_lanes(&self) -> Lanes<'_> {
        let owners: Vec<Owner> = self.blocks.iter().enumerate().map(|(i, c)| Owner { on: AutoOn::Cut(i), from: c.from, start: c.cut.start, len: c.len(), speed: &c.cut.speed, clips: &c.cut.automation, fixed: super::super::automation_ui::fixed_of_cut(&c.cut) }).collect();
        let fixed = super::super::automation_ui::fixed_rows(owners.iter().map(|o| &o.fixed[..]));
        Lanes { t: self, params: self.auto_lanes.clone(), name: "Effects", row_top: self.rows.effects_top, row_h: EFFECTS, top: self.rows.auto_top, folded: self.folds.effects, owners, fixed }
    }
}

#[cfg(test)]
mod tests {
    use super::fit;

    /// Gap 108: zoom points at 100 and 143 % fill their lane, not a
    /// seventh of 100–800; one value alone gets a twentieth of the range
    /// around it; near an end the span is kept, shifted inside.
    #[test]
    fn a_lane_s_scale_fits_its_points() {
        let (lo, hi) = fit([100.0, 143.0, 143.0].into_iter(), (100.0, 800.0));
        assert!(lo == 100.0 && (hi - 160.2).abs() < 1e-9, "{lo} {hi}");
        assert_eq!(fit([400.0].into_iter(), (100.0, 800.0)), (382.5, 417.5));
        assert_eq!(fit([-15.0, -6.0].into_iter(), (-180.0, 180.0)), (-19.5, -1.5));
        assert_eq!(fit(std::iter::empty(), (-5.0, 5.0)), (-5.0, 5.0));
        let (lo, hi) = fit([4.9, 5.0].into_iter(), (-5.0, 5.0));
        assert!(hi == 5.0 && (hi - lo - 0.5).abs() < 1e-9, "{lo} {hi}");
    }
}
