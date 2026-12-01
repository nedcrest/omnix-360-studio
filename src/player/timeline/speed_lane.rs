//! The cuts' speed on the main timeline (gap 31e, Kdenlive's way beside
//! the speed window): a Speed row under the Frame lanes, folding open to
//! a lane where each cut shows its speed curve on the window's scale
//! (`speed::share_of`: ½× and 2× as far from 1×) and its points. A press
//! on a cut's curve puts a point there (`Speed::put_key`, as the window
//! does) and drags it on; a point dragged moves (`Speed::move_key`); a
//! right-click on one takes it away. The same data as the window: one
//! list of speed points per cut, in the footage's time.

use super::*;
use crate::speed::SpeedPoint;

/// The lane's height, open.
pub(super) const SPEED_LANE: f32 = 56.0;
/// A point's dot, half its side; how near a press takes it.
const DOT: f32 = 3.5;
const NEAR: f32 = 6.0;

/// What a press on the open lane meets: cut `cut`'s point `key`, or its
/// curve at clip time `t`, the pointer at `rate`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum SpeedHit {
    Key { cut: usize, key: usize },
    Curve { cut: usize, t: f64, rate: f64 },
}

impl Timeline {
    /// The row's name: folded, how many cuts play at another speed.
    pub(super) fn speed_tag(&self) -> String {
        let n = self.blocks.iter().filter(|c| !c.cut.speed.is_normal()).count();
        if self.folds.speed { format!("▸ Speed ({n})") } else { "▾ Speed".to_owned() }
    }

    /// Whether `p` is on the row's name (a click folds or opens it).
    pub(super) fn speed_on_tag(&self, p: Point) -> bool {
        p.x < HEAD && fold_tag(&self.speed_tag(), self.rows.speed_top + EFFECTS / 2.0).contains(p)
    }

    /// The open lane's top and height.
    fn speed_lane(&self) -> (f32, f32) {
        (self.rows.speed_top + EFFECTS, self.rows.speed)
    }

    /// Where `rate` is drawn on the open lane, and back.
    fn speed_y(&self, rate: f64) -> f32 {
        let (top, h) = self.speed_lane();
        top + 4.0 + (h - 8.0) * (1.0 - crate::speed::share_of(rate) as f32)
    }

    fn speed_rate(&self, y: f32) -> f64 {
        let (top, h) = self.speed_lane();
        crate::speed::rate_of_share(1.0 - ((y - top - 4.0) / (h - 8.0).max(1.0)).clamp(0.0, 1.0) as f64)
    }

    /// Cut `i`'s curve to edit: its points, or one holding 1× at its
    /// start when it has none (as the window opens it).
    pub(super) fn speed_of(&self, i: usize) -> crate::speed::Speed {
        let c = &self.blocks[i].cut;
        c.speed.for_editing(c.start)
    }

    /// What `p` meets on the open lane.
    pub(super) fn speed_hit(&self, p: Point, b: Rectangle) -> Option<SpeedHit> {
        let (top, h) = self.speed_lane();
        if self.folds.speed || p.x < HEAD || p.y < top || p.y > top + h {
            return None;
        }
        let cut = self.block_at(p.x, b)?;
        let c = &self.blocks[cut];
        let near = |k: &crate::speed::SpeedKey| (self.x(c.at(k.t), b) - p.x).abs() <= NEAR && (self.speed_y(k.rate) - p.y).abs() <= NEAR;
        if let Some(key) = c.cut.speed.keys.iter().position(near) {
            return Some(SpeedHit::Key { cut, key });
        }
        let t = c.clip(self.t(p.x, b)).clamp(c.cut.start, c.cut.end);
        Some(SpeedHit::Curve { cut, t, rate: self.speed_rate(p.y) })
    }

    /// A press on the lane: a point put on the curve (the drag moves it
    /// on), or a point held to drag.
    pub(super) fn speed_press(&self, hit: SpeedHit, drag: &mut Drag) -> Option<Message> {
        match hit {
            SpeedHit::Key { cut, key } => {
                *drag = Drag::SpeedKey { cut, key };
                None
            }
            SpeedHit::Curve { cut, t, rate } => {
                // Where it lands, as the op will put it.
                let key = self.speed_of(cut).put_key(t, rate, crate::view::Ease::Smooth);
                *drag = Drag::SpeedKey { cut, key };
                Some(Message::SpeedPoint(cut, SpeedPoint::Put(t, rate)))
            }
        }
    }

    /// Cut `cut`'s point `key` dragged to `p`.
    pub(super) fn speed_drag(&self, cut: usize, key: usize, p: Point, b: Rectangle) -> Option<Message> {
        let c = self.blocks.get(cut)?;
        let t = c.clip(self.t(p.x, b)).clamp(c.cut.start, c.cut.end);
        Some(Message::SpeedPoint(cut, SpeedPoint::Move(key, t, self.speed_rate(p.y))))
    }

    /// The row: folded, each cut's speed named over it («2×», «ramp»); open,
    /// a line at 1×, each cut's curve and its points.
    pub(super) fn draw_speed(&self, frame: &mut Frame, theme: &Theme, b: Rectangle) {
        let palette = theme.extended_palette();
        let ink = palette.background.base.text;
        if self.folds.speed {
            let mid = self.rows.speed_top + EFFECTS / 2.0;
            for c in self.blocks.iter().filter(|c| !c.cut.speed.is_normal()) {
                let Some(label) = c.cut.speed.short() else { continue };
                let x = self.x(c.from, b) + 6.0;
                if x > HEAD && x < b.width {
                    frame.fill_text(Text { content: label, position: Point::new(x, mid), color: ink.scale_alpha(0.7), size: 10.0.into(), align_y: Vertical::Center, ..Default::default() });
                }
            }
            return;
        }
        let (top, h) = self.speed_lane();
        let (l, r) = (self.x(0.0, b).max(HEAD), self.x(self.duration, b).min(b.width));
        frame.fill(&Path::rectangle(Point::new(l, top + 1.0), Size::new((r - l).max(0.0), h - 2.0)), palette.background.weak.color.scale_alpha(0.25));
        let one = self.speed_y(1.0);
        frame.stroke(&Path::line(Point::new(l, one), Point::new(r, one)), Stroke::default().with_width(1.0).with_color(ink.scale_alpha(0.2)));
        for c in &self.blocks {
            self.draw_speed_curve(frame, b, c, ink);
        }
    }

    /// One cut's curve over its stretch, every few pixels (its clip walked
    /// once, `Speed::walk`), and its points.
    fn draw_speed_curve(&self, frame: &mut Frame, b: Rectangle, c: &Block, ink: iced::Color) {
        let (l, r) = (self.x(c.from, b).max(HEAD), self.x(c.from + c.len(), b).min(b.width));
        if r <= l {
            return;
        }
        let colour = if c.cut.speed.is_normal() { ink.scale_alpha(0.35) } else { SPEED_INK };
        let (from, to) = (self.t(l, b), self.t(r, b));
        let per_px = (to - from) / f64::from(r - l);
        let (a, z) = (c.clip(from).clamp(c.cut.start, c.cut.end), c.clip(to).clamp(c.cut.start, c.cut.end));
        let at = c.at(a);
        let points = c.cut.speed.walk(a, z, 3.0 * per_px);
        let line = Path::new(|p| {
            for (k, &(t, secs)) in points.iter().enumerate() {
                let point = Point::new(self.x(at + secs, b), self.speed_y(c.cut.speed.rate_at(t)));
                if k == 0 { p.move_to(point) } else { p.line_to(point) }
            }
        });
        frame.stroke(&line, Stroke::default().with_width(1.5).with_color(colour));
        for k in &c.cut.speed.keys {
            let x = self.x(c.at(k.t), b);
            if (l - DOT..=r + DOT).contains(&x) {
                frame.fill(&Path::circle(Point::new(x, self.speed_y(k.rate)), DOT), SPEED_INK);
            }
        }
    }
}

/// A speed curve's colour (the speed window's accent).
const SPEED_INK: iced::Color = iced::Color::from_rgb(0.55, 0.8, 1.0);
