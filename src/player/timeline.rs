//! The timeline under the view, top to bottom: the markers' flags, the
//! time ruler (click or drag it to seek), the text and overlay lanes, the
//! cuts, the Clip sound lane, the cuts' keyframe rows, a gap naming the
//! sound group, and the sound lanes.
//!
//! The cuts are blocks showing thumbnails of their footage: click one to
//! select it, drag it to move it, drag its edges to trim it. Under them is
//! the Clip sound lane: each cut's waveform (what it plays: its cleaned
//! voice or its clip's sound) with its volume line and its level tag; a
//! right-click opens the cut's sound menu. Then the cuts' keyframe rows:
//! effects and, while framing, View, each keyframe marked by its ease;
//! click one to jump to it, drag one to retime it.
//!
//! The sound lanes, one per `SoundTrack` (Music, SFX, SFX 2, Voice): their
//! clips with waveforms, moved and trimmed like cuts, crossfading with
//! Shift, a volume line each, and a line where the video ends (sound beyond
//! it fades out in the export). Every lane has its name pinned at the left.
//!
//! The text and overlay lanes are canvases of their own (`OverlayLane`):
//! their items as blocks, selected, moved and trimmed like sound clips.
//! Once a lane has items, two rows of their keyframes sit under it:
//! effects, then motion.
//!
//! It shows a window of the edit: the wheel zooms around the pointer, Shift
//! or a sideways wheel pans, and when zoomed in a scrollbar at the bottom
//! shows and moves the window.

use super::{Message, thumbs};
use crate::model::ops::End;
use crate::model::selection::Picked;
use crate::project::{Own, SoundTrack};
use crate::overlay::Track;
use crate::view::Ease;
use iced::alignment::Vertical;
use iced::mouse;
use iced::widget::canvas::{self, Frame, Geometry, Path, Stroke, Text};
use iced::widget::image::Handle;
use iced::{Point, Rectangle, Renderer, Size, Theme};
use std::sync::Arc;

mod auto;
mod speed_lane;
pub use crate::speed::{SpeedPoint, changed as speed_changed};
use speed_lane::SPEED_LANE;

/// Diamond half-size, and how close a click must land to pick a diamond or
/// a cut's edge.
const DIAMOND: f32 = 6.0;
const PICK: f32 = 7.0;
/// The header column at the left of every lane (gap 54): each lane's name,
/// solo and mute, fold, and its own level, fixed while the lanes scroll;
/// time starts after it. Wide enough for «Clip sound» with S and M.
pub const HEAD: f32 = 128.0;
/// How far inside a clip's end a press takes its edge (it was `PICK`, 7);
/// a cut's edge also reaches as far outside, so an edge is a 24 px target
/// (WCAG 2.5.8's least), however thin it is drawn (`TIMELINE-UX.md`).
const EDGE: f32 = 12.0;
/// The cut row's height at scale 1, and the gap between cut blocks.
const CUTS: f32 = 40.0;
/// The clips' own sound under them at scale 1: each cut's waveform and its
/// volume line.
const CLIP_SOUND: f32 = 30.0;
const GAP: f32 = 2.0;
/// Under a track, a row of its effect keyframes and one of its view (a
/// cut's) or motion (an overlay's) keyframes.
const EFFECTS: f32 = 16.0;
/// The keys that get a mark: one key is a value set throughout (a
/// slider's, the whole cut or item), no mark; more animate it (the user,
/// 2026-11-10: a place slider showed a key on an overlay).
fn marked<K>(keys: &[K]) -> &[K] {
    if keys.len() > 1 { keys } else { &[] }
}

/// The transitions lane's height (gap 25f), open and folded.
const TRANS: f32 = 24.0;
const TRANS_FOLDED: f32 = 16.0;
/// An automation lane's height (gap 39).
const AUTO: f32 = 30.0;
const KEYS: f32 = 20.0;
/// The gap between the picture's lanes and the sound's, with the sound
/// group's name in it: the eye finds where one group ends (gap 50d).
const SEEK: f32 = 16.0;
/// The music lane at scale 1.
const MUSIC: f32 = 40.0;
/// The scrollbar's row at the bottom, and the bar's thickness.
const SCROLL: f32 = 8.0;
const SCROLL_BAR: f32 = 5.0;
/// How far the lanes may shrink or grow, as a share of their own height.
pub const SCALES: std::ops::RangeInclusive<f32> = 0.75..=3.0;

/// Where the rows sit, top to bottom: the cuts, the clip sound lane, the
/// keyframe rows, the gap before the sound, a lane per sound track (Music,
/// SFX, SFX 2, Voice) and the scrollbar. Dragging the divider above the
/// transport row scales the lanes that hold pictures and waveforms (cuts,
/// sound, overlays); the rows of marks and the gap keep their height, as
/// their marks do.
#[derive(Clone, Copy, Debug)]
pub struct Rows {
    cuts: f32,
    /// The clip sound lane's height; it starts where the cuts end.
    clip_sound: f32,
    /// The transitions lane: where it starts (under the clip sound) and how
    /// high it is.
    trans_top: f32,
    trans: f32,
    effects_top: f32,
    /// Where the automation lanes under the Effects row start (gap 39).
    auto_top: f32,
    /// The Frame row (gap 107) under them, and where its lanes start.
    frame_top: f32,
    frame_auto_top: f32,
    /// The Speed row (gap 31e) under the Frame lanes, and its lane's
    /// height (0 folded).
    speed_top: f32,
    speed: f32,
    /// The View key row's height: 0 while editing.
    keys: f32,
    keys_top: f32,
    /// Where the gap before the sound lanes starts (it was the seek bar).
    seek_top: f32,
    /// A sound lane's height, and where the first starts; a folded lane
    /// (SFX 2) is `FOLDED` high.
    music: f32,
    sounds_top: f32,
    /// Whether each sound lane is folded (`SoundTrack::ALL`'s order).
    folded: [bool; SOUND_LANES],
    height: f32,
    overlay: f32,
}

impl Rows {
    /// `framing`: the View key row shows (it holds the view's keyframes);
    /// editing, it's left out and the lanes below move up. `lanes`
    /// automation lanes open under the Effects row unless it's folded.
    pub fn new(scale: f32, framing: bool, folds: Folds, lanes: usize) -> Self {
        let scale = scale.clamp(*SCALES.start(), *SCALES.end());
        let (cuts, music) = ((CUTS * scale).round(), (MUSIC * scale).round());
        let clip_sound = (CLIP_SOUND * scale).round();
        let trans_top = cuts + clip_sound;
        let trans = if folds.transitions { TRANS_FOLDED } else { TRANS };
        let effects_top = trans_top + trans;
        let keys = if framing { KEYS } else { 0.0 };
        let auto_top = effects_top + EFFECTS;
        let auto = if folds.effects { 0.0 } else { lanes as f32 * AUTO };
        let (frame_top, frame_auto_top) = (auto_top + auto, auto_top + auto + EFFECTS);
        let frame_auto = if folds.frame { 0.0 } else { crate::frame::PARAMS.len() as f32 * AUTO };
        let speed_top = frame_auto_top + frame_auto;
        let speed = if folds.speed { 0.0 } else { SPEED_LANE };
        let keys_top = speed_top + EFFECTS + speed;
        let seek_top = keys_top + keys;
        let sounds_top = seek_top + SEEK;
        let folded = SoundTrack::ALL.map(|w| w == SoundTrack::Sfx2 && folds.sfx2);
        let lanes: f32 = folded.iter().map(|&f| if f { FOLDED } else { music }).sum();
        let height = sounds_top + lanes + SCROLL;
        Rows { cuts, clip_sound, trans_top, trans, effects_top, auto_top, frame_top, frame_auto_top, speed_top, speed, keys_top, keys, seek_top, music, sounds_top, folded, height, overlay: (OVERLAY * scale).round() }
    }

    /// Where sound lane `i` starts.
    fn sound_top(self, i: usize) -> f32 {
        self.sounds_top + (0..i).map(|j| self.lane_h(j)).sum::<f32>()
    }

    /// Sound lane `i`'s height: thin while folded.
    fn lane_h(self, i: usize) -> f32 {
        if self.folded.get(i).copied().unwrap_or(false) { FOLDED } else { self.music }
    }

    /// The sound lanes' height together.
    fn sounds_h(self) -> f32 {
        (0..SOUND_LANES).map(|i| self.lane_h(i)).sum()
    }

    /// Where sound lane `i`'s volume line runs.
    fn sound_lane(self, i: usize) -> Lane {
        (self.sound_top(i) + 4.0, self.lane_h(i) - 8.0)
    }

    /// The sound lane at height `y`, if any.
    fn sound_at_y(self, y: f32) -> Option<usize> {
        (0..SOUND_LANES).find(|&i| y >= self.sound_top(i) && y < self.sound_top(i) + self.lane_h(i))
    }

    /// Where the cuts' volume lines run: over the clip sound lane.
    fn cut_lane(self) -> Lane {
        (self.cuts + 3.0, self.clip_sound - 6.0)
    }

    /// Whether `y` is on the clip sound lane.
    fn on_clip_sound(self, y: f32) -> bool {
        (self.cuts..self.trans_top).contains(&y)
    }

    /// Whether `y` is on the transitions lane.
    fn on_transitions(self, y: f32) -> bool {
        (self.trans_top..self.effects_top).contains(&y)
    }
}

/// The sound lanes, one per `SoundTrack`.
const SOUND_LANES: usize = SoundTrack::ALL.len();
/// The lanes' heights at scale 1, which a drag of the divider shares out:
/// the cuts, the sound lanes and the two overlay lanes (text and pictures).
pub const SCALABLE: f32 = CUTS + CLIP_SOUND + SOUND_LANES as f32 * MUSIC + 2.0 * OVERLAY;
/// A press on a cut that moves less than this is a click, not a drag.
const DRAG_FROM: f32 = 4.0;
/// An edge dragged this close to a cut boundary, the playhead or another
/// sound's edge snaps to it; Shift lets it go free, so the reach can be
/// generous (user, 2026-11-03: 8 px was fiddly).
const SNAP: f32 = 12.0;
/// The line where a drag snapped: bright, apart from the playhead's colour.
const SNAP_LINE: iced::Color = iced::Color::from_rgb(1.0, 0.85, 0.25);
/// The volume line's range, dB, top to bottom of its lane (the bottom is
/// silence), and a volume point's radius.
const VOLUME_TOP: f64 = 6.0;
const VOLUME_BOTTOM: f64 = crate::project::OFF_DB;
const POINT: f32 = 4.0;
/// A volume line is drawn through its level every this many pixels, so a
/// bent stretch reads as the curve it is.
const LINE_STEP: f32 = 3.0;

/// Two presses on a level tag this close are a double-click.
const DOUBLE_CLICK: std::time::Duration = std::time::Duration::from_millis(400);
/// A level dragged this close to 0 dB is 0 dB.
const SNAP_DB: f64 = 1.0;
pub(super) const EFFECT_MARK: iced::Color = iced::Color::from_rgb(0.78, 0.55, 1.0);
/// Where a volume line runs: its top and height. A sound track's over its
/// lane, a cut's over the clip sound lane under it.
type Lane = (f32, f32);
/// How far down from a sound clip's top its fade handles take the mouse.
const FADE_BAND: f32 = 16.0;
/// How far either side of a fade's knob a press takes it (pack 1: it was
/// `PICK`, 7).
const FADE_REACH: f32 = 10.0;
/// A fade's knob stays this far inside its clip while the fade is shorter:
/// at a join the two clips' knobs used to sit on one spot, one over the
/// other (the user, 2026-11-02).
const FADE_INSET: f32 = 8.0;
/// The sound effects' clips (the second lane's a shade deeper); the
/// music's are the theme's green. From the colour-blind-safe Okabe-Ito
/// set, and every lane is named as well.
const SFX_COLOUR: iced::Color = iced::Color::from_rgb(0.80, 0.47, 0.65);
const SFX2_COLOUR: iced::Color = iced::Color::from_rgb(0.66, 0.36, 0.56);
const VOICE_COLOUR: iced::Color = iced::Color::from_rgb(0.34, 0.71, 0.91);
/// Waveform bars a gain pushes past full scale: the export's limiter
/// holds them, but loud enough to look at.
const OVER_COLOUR: iced::Color = iced::Color::from_rgb(1.0, 0.55, 0.2);
const SOUND_LINE: iced::Color = iced::Color::from_rgb(0.35, 0.85, 1.0);
/// A song's beats (gap 13): purple lines in the lane's lower half, leaving
/// the upper for the strong beats the user will place by hand.
const BEAT_COLOUR: iced::Color = iced::Color::from_rgb(0.72, 0.45, 0.95);

/// An overlay lane's height at scale 1, above the cuts.
const OVERLAY: f32 = 30.0;
const OVERLAY_COLOUR: iced::Color = iced::Color::from_rgb(0.95, 0.55, 0.3);
const TEXT_COLOUR: iced::Color = iced::Color::from_rgb(0.3, 0.8, 0.75);

/// An overlay item as its lane shows it: the item itself, its name and
/// its small picture.
pub struct OverlayBlock {
    pub item: crate::overlay::Item,
    pub label: String,
    pub thumb: Option<Thumb>,
    /// A video's frames by its own time (gap 4), drawn along it as a
    /// cut's are; empty for a picture or text.
    pub frames: Vec<(f64, Handle)>,
}

impl OverlayBlock {
    fn len(&self) -> f64 {
        self.item.end - self.item.start
    }
}

/// A text's or picture's small picture for its block, and its width to
/// its height, so it's drawn in its own shape.
#[derive(Clone)]
pub struct Thumb {
    pub image: Handle,
    pub aspect: f32,
}

/// One cut as the timeline shows it: the cut itself (its in point, sound,
/// fades, markers, effects, all as the project has them), where it starts
/// on the edit, and what the player has read or worked out for it.
pub struct Block {
    pub cut: crate::project::Cut,
    /// Its names, longest first; the first that fits is shown.
    pub labels: Vec<String>,
    /// Where it starts on the timeline.
    pub from: f64,
    /// Its clip's length (infinite if not known): its handles say whether
    /// there is footage beyond each edge.
    pub most: f64,
    /// Its keyframes within the cut: index into the cut's keyframes, clip
    /// time, how it moves on to the next (drawn as its shape), and whether
    /// it follows the stick.
    pub keys: Vec<(usize, f64, Ease, bool)>,
    /// Thumbnails of its clip by clip time, in order (see `thumbs`).
    pub thumbs: Vec<(f64, Handle)>,
    /// The waveform of the sound it plays (its cleaned voice, else its
    /// clip's), by clip time, once read; none for a silent clip.
    pub wave: Option<Arc<crate::waveform::Waveform>>,
    /// The same through the leveler, if the cut is evened out (and read).
    pub even_wave: Option<Arc<crate::waveform::Waveform>>,
    /// Its own sound level as a short tag ("0 dB", "−12 · even", "muted"),
    /// the knob a drag turns.
    pub level: String,
}

impl Block {
    /// How long it lasts on the edit (the time seam: `TIME-SEAM.md`).
    fn len(&self) -> f64 {
        self.cut.edit_len()
    }

    /// Edit time of its clip time `t`.
    fn at(&self, t: f64) -> f64 {
        self.from + self.cut.edit_at(t)
    }

    /// Its clip time at edit time `edit_t`.
    fn clip(&self, edit_t: f64) -> f64 {
        self.cut.clip_at(edit_t - self.from)
    }

    /// Whether its clip time `t` is within what it shows.
    fn shows(&self, t: f64) -> bool {
        t >= self.cut.start && t <= self.cut.end
    }

    /// The thumbnail nearest clip time `t`.
    fn thumb_at(&self, t: f64) -> Option<&Handle> {
        let i = self.thumbs.partition_point(|(at, _)| *at < t);
        let before = i.checked_sub(1).map(|j| &self.thumbs[j]);
        match (before, self.thumbs.get(i)) {
            (Some(a), Some(b)) => Some(if t - a.0 < b.0 - t { &a.1 } else { &b.1 }),
            (a, b) => a.or(b).map(|x| &x.1),
        }
    }

    /// Where its sound runs, which a J- or L-cut moves off its picture's
    /// edges: (edit time, clip time, length). Its sound's waveform, fades
    /// and volume line all live there.
    fn sound_span(&self) -> (f64, f64, f64) {
        let c = &self.cut;
        if c.speed.is_normal() {
            return (self.from - c.sound_before, c.start - c.sound_before, self.len() + c.sound_before + c.sound_after);
        }
        // At speed its sound stops short only (no J or L): clip time read
        // through its speed.
        let (a, b) = c.sound_span();
        (self.at(a), a, c.speed.edit_secs(a, b))
    }
}

/// Where an own volume line lies (a cut's or a sound clip's): its lane,
/// the edit time its sound starts at and that start's own time, its
/// length on the edit, its points (own time), and the speed its own time
/// runs at (a sound clip's is normal).
struct OwnPlace<'a> {
    lane: Lane,
    from: f64,
    start: f64,
    len: f64,
    keys: &'a [crate::project::VolumeKey],
    speed: &'a crate::speed::Speed,
}

impl OwnPlace<'_> {
    /// Edit time of its own time `t`.
    fn edit(&self, t: f64) -> f64 {
        self.from + self.speed.edit_secs(self.start, t)
    }

    /// Its own time at edit time `t`.
    fn own(&self, t: f64) -> f64 {
        self.speed.clip_after(self.start, t - self.from)
    }

    /// Its own time where it ends.
    fn end(&self) -> f64 {
        self.speed.clip_after(self.start, self.len)
    }
}

/// A sound track as its lane shows it: its clips and its volume points
/// (edit time, dB on top of the track's level).
pub struct SoundLane {
    pub which: SoundTrack,
    /// The track itself: its level, its line, its clips as they sound
    /// (`mixdown::clip_gain`).
    pub track: crate::project::Music,
    pub blocks: Vec<MusicBlock>,
}

/// A clip on a sound lane (a song, a sound effect) as it shows: the clip
/// itself and what the player has read for it.
pub struct MusicBlock {
    pub clip: crate::project::MusicClip,
    pub label: String,
    /// The file's length (infinite until its waveform is read).
    pub most: f64,
    /// The song's waveform, once read.
    pub wave: Option<Arc<crate::waveform::Waveform>>,
    /// Its waveform through the leveler, if it's evened out (and read).
    pub even_wave: Option<Arc<crate::waveform::Waveform>>,
    /// The song's beats, once read, if its clip shows them (gap 13).
    pub hits: Option<Arc<Vec<crate::beats::Beat>>>,
    /// Its own level as a tag, the knob a drag turns (`Block::level`).
    pub level: String,
}

impl MusicBlock {
    /// Its beats at `threshold` or stronger, as edit times within it.
    fn beat_times(&self, threshold: f64) -> impl Iterator<Item = f64> + '_ {
        let clip = &self.clip;
        self.hits.iter().flat_map(move |beats| crate::beats::at_least(beats, threshold)).filter(move |b| b.t >= clip.start && b.t <= clip.end).map(move |b| clip.at + b.t - clip.start)
    }

    fn len(&self) -> f64 {
        self.clip.end - self.clip.start
    }
}

/// What a lane's head shows of its `Lane`: its name and whether it's
/// hidden.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LaneHead {
    pub name: Option<String>,
    pub hidden: bool,
    pub sync: bool,
}

impl From<&crate::overlay::Lane> for LaneHead {
    fn from(lane: &crate::overlay::Lane) -> LaneHead {
        LaneHead { name: lane.name.clone(), hidden: lane.hidden, sync: lane.sync }
    }
}

pub struct Timeline {
    pub blocks: Vec<Block>,
    /// The sound lanes, in `SoundTrack::ALL`'s order.
    pub sounds: Vec<SoundLane>,
    /// What's selected, by place (one thing at a time).
    pub picked: Picked,
    /// Where the video ends; `duration` runs on to the music's end if later.
    pub video: f64,
    /// The clips' sound level in the mix (the Audio panel's «Clip sound»).
    pub clips_db: f64,
    pub duration: f64,
    /// The stretch of edit time shown: from `start`, `span` seconds.
    pub start: f64,
    pub span: f64,
    /// Playhead, in edit time.
    pub position: f64,
    /// The keyframe at the playhead (cut, keyframe), drawn highlighted.
    pub current: Option<(usize, usize)>,
    /// The overlay track's lanes and the text track's (gap 70), 0 the
    /// lowest, at least one each.
    pub overlays: Vec<Vec<OverlayBlock>>,
    pub texts: Vec<Vec<OverlayBlock>>,
    /// Moves on when Esc cancels a drag, so the canvases drop theirs.
    pub drag_epoch: u64,
    /// The playhead's last key step, said by it for a moment (gap 55).
    pub step_note: Option<&'static str>,
    /// The rows' heights, from the divider's scale.
    pub rows: Rows,
    /// Which sound lanes are soloed or muted, for listening.
    pub listen: super::listen::Listen,
    /// The mix check's findings (from, to, one to fix), on the ruler.
    pub check_marks: Vec<(f64, f64, bool)>,
    /// The time ruler's height (`RULER_LARGE` or `RULER_COMPACT`).
    pub ruler: f32,
    /// Which foldable lanes are folded to a thin row.
    pub folds: Folds,
    /// Whether drags snap: N turns it off, Shift held lets one go free.
    pub snapping: bool,
    /// Where the drag under way has snapped, edit time: a line there
    /// through every lane.
    pub snap_line: Option<f64>,
    /// Automation lanes shown on their value's whole range (gap 108);
    /// in the others each clip fits its points.
    pub absolute: Vec<super::automation_ui::Param>,
    /// The automation lanes under the Effects row, by `grade::NAMES` index
    /// (gap 39).
    pub auto_lanes: Vec<super::automation_ui::Param>,
    /// The overlay and text lanes' own automation lanes, lane by lane.
    pub overlay_auto: Vec<Vec<super::automation_ui::Param>>,
    pub text_auto: Vec<Vec<super::automation_ui::Param>>,
    /// The keys held (Shift, Ctrl), for canvases that don't follow them.
    pub held: iced::keyboard::Modifiers,
    /// The lane new things go on, of the overlay track and of the text's.
    pub active_lanes: [usize; 2],
    /// Each lane's head (gap 97), of the overlay track and of the text's,
    /// lane by lane.
    pub lane_heads: [Vec<LaneHead>; 2],
    /// The project's groups' colours (gap 8), and the clips selected
    /// beside the first (Shift+clicked, or its group's).
    pub groups: Vec<(crate::project::Id, iced::Color)>,
    /// The playing clip's frame rate: the playhead and cuts land on its
    /// frames (gap 13: a beat between frames is snapped to the nearest).
    pub fps: f64,
    pub also: Vec<crate::project::Id>,
    /// The frame key picked on the folded Frame row (gap 107): cut index,
    /// clip time.
    pub frame_key: Option<(usize, f64)>,
    /// The range marked on the ruler (gap 92), edit time.
    pub range: Option<(f64, f64)>,
    /// A picture carried from the bin (gap 91).
    pub carrying: Option<std::path::PathBuf>,
}

/// A lane head's buttons (gap 70, 97).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Sign {
    /// A lane on top (the top lane's).
    Add,
    /// What runs past the film's end trimmed to it (gap 101).
    Trim,
    /// The lane taken away (an empty one of several).
    Remove,
    /// The lane hidden from the picture, or shown.
    Eye,
}

/// What a snap target belongs to, so a drag never snaps to its own edges
/// (or to what moves with it).
#[derive(Clone, Copy, Debug, PartialEq)]
enum Of {
    Edit,
    Playhead,
    /// A cut's picture edge, its sound's edge, its markers.
    Cut(usize),
    CutSound(usize),
    Mark(usize),
    Sound(usize, usize),
    Item(Track, usize, usize),
}

/// The line where a drag has snapped, top to bottom of a canvas `h` high.
fn draw_snap_line(frame: &mut Frame, t: &Timeline, b: Rectangle, h: f32) {
    let Some(at) = t.snap_line else { return };
    let x = t.x(at, b);
    frame.fill(&Path::rectangle(Point::new(x - 1.0, 0.0), Size::new(2.0, h)), SNAP_LINE);
}

/// A message from a drag that may have snapped, with where (`Message::Snapped`).
fn snapped(at: Option<(f64, f64)>, message: impl FnOnce(f64) -> Message) -> Message {
    Message::Snapped(at.map(|(_, to)| to), Box::new(message(at.map_or(0.0, |(by, _)| by))))
}

#[derive(Default)]
pub enum Drag {
    #[default]
    None,
    Playhead,
    /// Shift and a drag on the lanes' empty stretch: the play range marked
    /// from `from` (gap 92; it was on the ruler).
    Range { from: f64 },
    Key { cut: usize, key: usize },
    /// Trimming a cut's in (`start`) or out point. The scale is kept from
    /// the press: the timeline rescales as the edit's length changes.
    Trim { cut: usize, start: bool, x0: f32, from: f64, per_px: f64 },
    /// Moving a cut; `to` is where it would go.
    Move { cut: usize, id: crate::project::Id, x0: f32, moved: bool, to: usize },
    /// A frame key on the folded Frame row dragged (gap 107): its cut,
    /// where it was and is now (clip time).
    FrameKey { cut: usize, from: f64, to: f64, x0: f32, per_px: f64, moved: bool },
    /// Dragging the scrollbar, which was at `start` when pressed at `x0`.
    Scroll { x0: f32, start: f64 },
    /// Moving clip `clip` of sound lane `lane`, which started at `at` when
    /// pressed at `x0`.
    MusicMove { lane: usize, clip: usize, id: crate::project::Id, x0: f32, at: f64, per_px: f64, moved: bool },
    /// Trimming its in (`start`) or out edge, at file time `from` when
    /// pressed.
    MusicTrim { lane: usize, clip: usize, start: bool, x0: f32, from: f64, per_px: f64 },
    /// Shift-dragging cut `cut`'s start edge: its crossfade, `from` seconds
    /// when pressed at `x0`; dragging left lengthens it.
    Crossfade { cut: usize, x0: f32, from: f64, per_px: f64 },
    /// Dragging a fade handle, on a sound clip or a cut's sound (`own`), at
    /// its start (`in_edge`) or end; the fade was `from` seconds when
    /// pressed at `x0`.
    Fade { own: Own, in_edge: bool, x0: f32, from: f64, per_px: f64 },
    /// A point on a cut's or a sound clip's own volume line.
    Point { own: Own, key: usize },
    /// The stretch of `own`'s line after point `key` pressed at `x0`,
    /// `y0` (own time `t`, level `db` there): dragged, it bends (gap
    /// 33h); let go unmoved, a point is added there.
    Bend { own: Own, key: usize, x0: f32, y0: f32, t: f64, db: f64, moved: bool },
    /// A level tag dragged up or down from `y0`, the level `from` then.
    Level { own: Own, y0: f32, from: f64 },
    /// Dragging cut `cut`'s effect keyframe `key` to another time.
    Effect { cut: usize, key: usize },
    /// Dragging cut `cut`'s sound's start (`start`) or end on the clip
    /// sound lane, at clip time `from` when pressed: a J- or L-cut.
    SoundEdge { cut: usize, start: bool, x0: f32, from: f64, per_px: f64 },
    /// Drawing a transition on its lane from `x0` to `x1` (gap 25f).
    Zone { x0: f32, x1: f32 },
    /// Dragging the inner edge of cut `cut`'s edge look on `end`: `from`
    /// seconds when pressed at `x0`.
    EdgeLength { cut: usize, end: End, x0: f32, from: f64, per_px: f64 },
    /// On an automation lane (gap 39).
    Auto(bool, auto::LaneDrag),
    /// Cut `cut`'s speed point `key` on the Speed lane (gap 31e).
    SpeedKey { cut: usize, key: usize },
}

#[derive(Default)]
pub struct State {
    drag: Drag,
    /// The sound lanes and the clip sound lane, drawn once and kept until
    /// what they show changes (`sound_key`): their waveforms took 40 ms a
    /// frame in a window and 79 ms fullscreen, on every frame while playing
    /// or dragging the playhead (`GPU-PLAYER.md`).
    sounds: canvas::Cache,
    sounds_key: std::cell::Cell<u64>,
    /// `Timeline::drag_epoch` when the drag began: moved on (Esc), the drag
    /// is dropped.
    epoch: u64,
    /// The last press on a level tag, for a double-click.
    tag_click: Option<(std::time::Instant, Own)>,
    /// Shift held: the wheel pans instead of zooming, and music may
    /// overlap. Ctrl held: a click on the music lane adds a volume point.
    shift: bool,
    ctrl: bool,
}

impl Timeline {
    fn width(b: Rectangle) -> f32 {
        (b.width - HEAD - 2.0 * PICK).max(1.0)
    }

    /// Edit time to x, with room either side for diamonds at the ends.
    /// Times outside the window land outside the widget.
    fn x(&self, t: f64, b: Rectangle) -> f32 {
        HEAD + PICK + ((t - self.start) / self.span.max(1e-9)) as f32 * Self::width(b)
    }

    fn t(&self, x: f32, b: Rectangle) -> f64 {
        (self.start + ((x - HEAD - PICK) / Self::width(b)) as f64 * self.span).clamp(0.0, self.duration)
    }

    fn zoomed(&self) -> bool {
        self.span < self.duration - 1e-6
    }

    /// The scrollbar's thumb, left and right x.
    fn scroll_thumb(&self, b: Rectangle) -> (f32, f32) {
        let w = Self::width(b) as f64 / self.duration.max(1e-9);
        (HEAD + PICK + (self.start * w) as f32, HEAD + PICK + ((self.start + self.span) * w) as f32)
    }

    fn block_at(&self, x: f32, b: Rectangle) -> Option<usize> {
        // Later first: in a crossfade the incoming cut lies over the one before.
        self.blocks.iter().rposition(|c| x >= self.x(c.from, b) && x <= self.x(c.from + c.len(), b))
    }

    /// The nearest diamond within reach of `x`: (cut, keyframe).
    fn key_at(&self, x: f32, b: Rectangle) -> Option<(usize, usize)> {
        let mut best = None;
        for (ci, c) in self.blocks.iter().enumerate() {
            for &(ki, t, _, _) in &c.keys {
                let d = (self.x(c.at(t), b) - x).abs();
                if d <= PICK && best.is_none_or(|(bd, _)| d < bd) {
                    best = Some((d, (ci, ki)));
                }
            }
        }
        best.map(|(_, k)| k)
    }

    /// Whether `x` is on cut `i`'s in edge (`Some(true)`) or out edge.
    fn edge_at(&self, i: usize, x: f32, b: Rectangle) -> Option<bool> {
        let c = &self.blocks[i];
        edge_of(self.x(c.from, b), self.x(c.from + c.len(), b), x)
    }

    /// The effect keyframe mark under `p` (they sit in a row under the
    /// cuts): (cut, keyframe, clip time).
    fn effect_at(&self, p: Point, b: Rectangle) -> Option<(usize, usize, f64)> {
        if !(self.rows.effects_top..self.rows.auto_top).contains(&p.y) {
            return None;
        }
        self.blocks.iter().enumerate().rev().find_map(|(i, c)| {
            marked(&c.cut.effects).iter().map(|k| k.t).enumerate().find(|&(_, t)| c.shows(t) && (self.x(c.at(t), b) - p.x).abs() <= PICK).map(|(k, t)| (i, k, t))
        })
    }

    /// The join whose crossfade's X is under `x`: the cut after it.
    fn join_at(&self, x: f32, b: Rectangle) -> Option<usize> {
        self.blocks.iter().enumerate().skip(1).find(|(_, c)| c.cut.crossfade > 0.0 && x >= self.x(c.from, b) && x <= self.x(c.from + c.cut.crossfade, b)).map(|(i, _)| i)
    }

    /// The cut edge under `x`: (cut, whether it's the in edge). Later cuts
    /// first: a crossfading cut's in edge lies over the cut before it.
    fn edge_hit(&self, x: f32, b: Rectangle) -> Option<(usize, bool)> {
        (0..self.blocks.len()).rev().find_map(|i| {
            let (l, r) = self.block_x(&self.blocks[i], b);
            (x >= l - EDGE && x <= r + EDGE).then(|| self.edge_at(i, x, b)).flatten().map(|e| (i, e))
        })
    }

    /// What a drag has done so far, for a readout by the pointer (pack 1):
    /// how far the edge or clip went and its length or place now, from the
    /// edit as it is, so a trim stopped by the file's end or a neighbour
    /// says where it stopped.
    fn readout(&self, drag: &Drag) -> Option<String> {
        let edge = |start: f64, end: f64, at_in: bool| if at_in { start } else { end };
        match *drag {
            Drag::Trim { cut, start, from, .. } => self.blocks.get(cut).map(|c| format!("{} · {}", signed(c.cut.speed.edit_secs(from, edge(c.cut.start, c.cut.end, start))), seconds(c.len()))),
            // How far the sound runs past its picture's edge (or short of it).
            Drag::SoundEdge { cut, start, .. } => self.blocks.get(cut).map(|c| {
                // Edit seconds, as the drag shows them (at speed, clip
                // seconds read through it).
                let (a, b) = c.cut.sound_span();
                let past = if start { c.cut.speed.edit_secs(a, c.cut.start) } else { c.cut.speed.edit_secs(c.cut.end, b) };
                if past >= 0.0 { format!("sound {} past the picture", seconds(past)) } else { format!("sound {} short", seconds(-past)) }
            }),
            Drag::MusicTrim { lane, clip, start, from, .. } => self.sounds.get(lane)?.blocks.get(clip).map(|m| format!("{} · {}", signed(edge(m.clip.start, m.len(), start) - from), seconds(m.len()))),
            Drag::MusicMove { lane, clip, at, .. } => self.sounds.get(lane)?.blocks.get(clip).map(|m| format!("{} · at {}", signed(m.clip.at - at), dailix_sheet::clock(m.clip.at, 1))),
            // At 0 it says which way: dragged into its own cut (as a sound's
            // fade in is) it stays 0, which looked like nothing working.
            Drag::Crossfade { cut, .. } => self.blocks.get(cut).map(|c| if c.cut.crossfade > 0.0 { format!("crossfade {}", seconds(c.cut.crossfade)) } else { "← onto the cut before".to_owned() }),
            Drag::Fade { own, in_edge, .. } => {
                let (fade_in, fade_out) = match own {
                    Own::Cut(i) => self.blocks.get(i).map(|c| (c.cut.sound_fade_in, c.cut.sound_fade_out))?,
                    Own::Clip(w, i) => self.sounds.iter().find(|l| l.which == w)?.blocks.get(i).map(|m| (m.clip.fade_in, m.clip.fade_out))?,
                };
                Some(format!("fade {}", seconds(if in_edge { fade_in } else { fade_out })))
            }
            _ => None,
        }
    }

    /// The markers' row's height: none without markers, a strip folded.
    pub fn flags_height(&self) -> f32 {
        if !self.blocks.iter().any(|c| c.cut.marks.iter().any(|m| c.shows(m.t))) {
            0.0
        } else if self.folds.marks {
            FLAGS_FOLDED
        } else {
            FLAGS_OPEN
        }
    }

    /// The markers in view, in edit order: their cut, clip time, x, note.
    fn flags(&self, b: Rectangle) -> Vec<(usize, f64, f32, &str)> {
        let mut flags: Vec<_> = self
            .blocks
            .iter()
            .enumerate()
            .flat_map(|(i, c)| c.cut.marks.iter().filter(move |m| c.shows(m.t)).map(move |m| (i, m.t, c.at(m.t), m.note.as_str())))
            .map(|(i, t, at, note)| (i, t, self.x(at, b), note))
            .filter(|f| f.2 >= 0.0 && f.2 <= b.width)
            .collect();
        flags.sort_by(|a, b| a.2.total_cmp(&b.2));
        flags
    }

    /// The marker under `x` (its cut and clip time), for pressing, the
    /// right button and the pointer alike; one scrolled under the header
    /// column isn't there.
    fn flag_at(&self, b: Rectangle, x: f32) -> Option<(usize, f64)> {
        self.flags(b).into_iter().filter(|f| f.2 >= HEAD).find(|f| (f.2 - x).abs() <= MARK_REACH).map(|(cut, t, ..)| (cut, t))
    }

    /// The selected cut's edge under `x`: only it has handles, so a press
    /// elsewhere on a cut moves or selects it.
    fn selected_edge(&self, x: f32, b: Rectangle) -> Option<(usize, bool)> {
        self.edge_hit(x, b).filter(|&(i, _)| Some(i) == self.picked.cut()).or_else(|| {
            // At a join the later cut's edge comes first: the selected one
            // may be the cut before.
            let i = self.picked.cut().filter(|&i| i < self.blocks.len())?;
            let (l, r) = self.block_x(&self.blocks[i], b);
            (x >= l - EDGE && x <= r + EDGE).then(|| self.edge_at(i, x, b)).flatten().map(|e| (i, e))
        })
    }

    fn music_at(&self, lane: usize, x: f32, b: Rectangle) -> Option<usize> {
        self.sounds[lane].blocks.iter().position(|m| x >= self.x(m.clip.at, b) && x <= self.x(m.clip.at + m.len(), b))
    }

    /// Whether `x` is on clip `i`'s in edge (`Some(true)`) or out edge.
    fn music_edge_at(&self, lane: usize, i: usize, x: f32, b: Rectangle) -> Option<bool> {
        let m = &self.sounds[lane].blocks[i];
        edge_of(self.x(m.clip.at, b), self.x(m.clip.at + m.len(), b), x)
    }

    /// A volume line's dB to y on `lane` (its top and height) and back.
    fn volume_y(lane: Lane, db: f64) -> f32 {
        lane.0 + ((VOLUME_TOP - db.clamp(VOLUME_BOTTOM, VOLUME_TOP)) / (VOLUME_TOP - VOLUME_BOTTOM)) as f32 * lane.1
    }

    /// y on `lane` to dB, snapping to 0 within `SNAP_DB`. In dB, not
    /// pixels: on the 24 px clip sound lane 3 px were ±5.7 dB, and −3 dB
    /// couldn't be set at all (found by the tests, 2026-11-01).
    fn volume_db(lane: Lane, y: f32) -> f64 {
        let db = (VOLUME_TOP - ((y - lane.0) / lane.1) as f64 * (VOLUME_TOP - VOLUME_BOTTOM)).clamp(VOLUME_BOTTOM, VOLUME_TOP);
        if db.abs() < SNAP_DB { 0.0 } else { db }
    }

    /// A fade handle under `p` on sound lane `lane`: (clip, at its start).
    /// The handles sit along the clip's top, where its fades end.
    fn fade_at(&self, lane: usize, p: Point, b: Rectangle) -> Option<(usize, bool)> {
        if self.rows.folded[lane] {
            return None;
        }
        let top = self.rows.sound_top(lane) + 2.0;
        if p.y > top + FADE_BAND {
            return None;
        }
        let per_px = self.span / Self::width(b) as f64;
        self.sounds[lane].blocks.iter().enumerate().find_map(|(i, m)| {
            let (l, r) = (self.x(m.clip.at, b), self.x(m.clip.at + m.len(), b));
            let fi = fade_knob_x((l, r), l + (m.clip.fade_in / per_px) as f32, true);
            let fo = fade_knob_x((l, r), r - (m.clip.fade_out / per_px) as f32, false);
            if (p.x - fi).abs() <= FADE_REACH && p.x >= l - 1.0 && p.x <= r + 1.0 {
                Some((i, true))
            } else if (p.x - fo).abs() <= FADE_REACH && p.x >= l - 1.0 && p.x <= r + 1.0 {
                Some((i, false))
            } else {
                None
            }
        })
    }

    /// The cut sound fade handle under `p` on the clip sound lane: the cut,
    /// and whether it's the fade in. Only along the lane's top, so the
    /// volume line and points below stay reachable.
    fn cut_fade_at(&self, p: Point, b: Rectangle) -> Option<(usize, bool)> {
        if p.y > self.rows.cuts + 1.0 + FADE_BAND {
            return None;
        }
        let per_px = self.span / Self::width(b) as f64;
        self.blocks.iter().enumerate().filter(|(_, c)| c.wave.is_some()).find_map(|(i, c)| {
            let (l, r) = self.sound_x(c, b);
            let fi = fade_knob_x((l, r), l + (c.cut.sound_fade_in / per_px) as f32, true);
            let fo = fade_knob_x((l, r), r - (c.cut.sound_fade_out / per_px) as f32, false);
            let inside = p.x >= l - 1.0 && p.x <= r + 1.0;
            if inside && (p.x - fi).abs() <= FADE_REACH {
                Some((i, true))
            } else if inside && (p.x - fo).abs() <= FADE_REACH {
                Some((i, false))
            } else {
                None
            }
        })
    }

    /// Where `own` is drawn: its lane, where it starts on the edit, its in
    /// point in its file, its length and its points.
    fn own_place(&self, own: Own) -> Option<OwnPlace<'_>> {
        match own {
            Own::Cut(i) => self.blocks.get(i).map(|c| {
                let (from, start, len) = c.sound_span();
                OwnPlace { lane: self.rows.cut_lane(), from, start, len, keys: &c.cut.volume, speed: &c.cut.speed }
            }),
            Own::Clip(which, i) => {
                let li = self.sounds.iter().position(|l| l.which == which)?;
                self.sounds[li].blocks.get(i).map(|m| OwnPlace { lane: self.rows.sound_lane(li), from: m.clip.at, start: m.clip.start, len: m.len(), keys: &m.clip.volume, speed: &crate::speed::NORMAL })
            }
        }
    }

    /// The own lines under `p`'s row: the cuts' on the clip sound lane, a
    /// sound lane's clips' on it.
    fn owns_at_y(&self, y: f32) -> Vec<Own> {
        if self.rows.on_clip_sound(y) {
            (0..self.blocks.len()).map(Own::Cut).collect()
        } else if let Some(li) = self.rows.sound_at_y(y).filter(|&li| !self.rows.folded[li]) {
            let which = self.sounds[li].which;
            (0..self.sounds[li].blocks.len()).map(|i| Own::Clip(which, i)).collect()
        } else {
            Vec::new()
        }
    }

    /// The own line under `p`, where it's drawn (its block has points): a
    /// click there adds a point, as a rubber band.
    fn on_sound_line(&self, p: Point, b: Rectangle) -> Option<Own> {
        let t = self.t(p.x, b);
        self.owns_at_y(p.y).into_iter().find(|&own| {
            let Some(o) = self.own_place(own) else { return false };
            !o.keys.is_empty() && t >= o.from && t <= o.from + o.len && (Self::volume_y(o.lane, crate::project::volume_at(o.keys, o.own(t))) - p.y).abs() <= PICK
        })
    }

    /// An own line's point under `p`, if any.
    fn sound_at(&self, p: Point, b: Rectangle) -> Option<(Own, usize)> {
        self.owns_at_y(p.y).into_iter().find_map(|own| {
            let o = self.own_place(own)?;
            let k = o.keys.iter().position(|k| k.t >= o.start && k.t <= o.end() && (self.x(o.edit(k.t), b) - p.x).abs() <= PICK && (Self::volume_y(o.lane, k.volume) - p.y).abs() <= PICK)?;
            Some((own, k))
        })
    }

    /// A press on `own`'s line at `p`. Between two points: Alt makes the
    /// stretch straight; else it's held (`Drag::Bend`: dragged it bends,
    /// a click adds a point). Before the first point or after the last,
    /// a point added there and dragged on.
    fn press_line(&self, drag: &mut Drag, own: Own, p: Point, b: Rectangle) -> Option<Message> {
        let o = self.own_place(own)?;
        let (t, db) = self.own_point(own, p, b)?;
        let i = o.keys.partition_point(|k| k.t <= t);
        if i == 0 || i >= o.keys.len() {
            return self.add_point(drag, own, p, b);
        }
        if self.held.alt() {
            return Some(Message::LineBend(own, i - 1, 0.0, true));
        }
        *drag = Drag::Bend { own, key: i - 1, x0: p.x, y0: p.y, t, db, moved: false };
        None
    }

    /// The curve that bends `own`'s stretch after point `key` through `p`.
    fn bend_to(&self, own: Own, key: usize, p: Point, b: Rectangle) -> Option<f64> {
        let o = self.own_place(own)?;
        let (from, to) = (o.keys.get(key)?, o.keys.get(key + 1)?);
        let (t, db) = self.own_point(own, p, b)?;
        Some(crate::project::curve_through(from.volume, to.volume, (t - from.t) / (to.t - from.t).max(1e-9), db))
    }

    /// Adds a point to `own`'s line at `p` and drags it on from there.
    fn add_point(&self, drag: &mut Drag, own: Own, p: Point, b: Rectangle) -> Option<Message> {
        let (t, db) = self.own_point(own, p, b)?;
        let keys = self.own_place(own)?.keys;
        *drag = Drag::Point { own, key: keys.partition_point(|k| k.t <= t) };
        Some(Message::PointAdd(own, t, db))
    }

    /// A new point on `own` at `p`: its file time and level.
    fn own_point(&self, own: Own, p: Point, b: Rectangle) -> Option<(f64, f64)> {
        let o = self.own_place(own)?;
        Some((o.own(self.t(p.x, b)), Self::volume_db(o.lane, p.y)))
    }

    /// The colour of the line under cut `i` when it's one of a clip's
    /// pieces («This was one clip»): one per clip; none if it's whole.
    fn piece_colour(&self, i: usize) -> Option<iced::Color> {
        const LINES: [[u8; 3]; 5] = [[255, 255, 255], [120, 200, 255], [255, 170, 120], [170, 255, 150], [230, 150, 255]];
        let origin = self.blocks.get(i)?.cut.origin?;
        let others = self.blocks.iter().filter(|b| b.cut.origin == Some(origin)).count();
        let [r, g, b] = LINES[origin as usize % LINES.len()];
        (others > 1).then(|| iced::Color::from_rgb8(r, g, b).scale_alpha(0.85))
    }

    /// What `p` meets on the Effects, Frame and Speed rows: a frame key on
    /// the folded Frame row, else a lane's.
    fn lane_hit(&self, p: Point, b: Rectangle) -> Option<Hit> {
        if let Some((cut, t)) = self.frame_key_at(p, b) {
            return Some(Hit::FrameKey(cut, t));
        }
        [false, true].into_iter().find_map(|frame| self.cut_group(frame).hit(p, b).map(|h| Hit::Auto(frame, h))).or_else(|| self.speed_hit(p, b).map(Hit::Speed))
    }

    /// The frame keys on the folded Frame row (gap 107): (cut, clip time)
    /// of each time a Frame lane has a point, once.
    fn frame_keys(&self) -> Vec<(usize, f64)> {
        let mut keys = Vec::new();
        // An ordinary cut's, within its in and out (a trim leaves points past them).
        for (i, c) in self.blocks.iter().enumerate().filter(|(_, c)| c.cut.flat) {
            let mut ts: Vec<f64> = c.cut.automation.iter().filter(|a| crate::frame::PARAMS.contains(&a.param.as_str())).flat_map(|a| a.points.iter().map(|q| q.t)).filter(|&t| c.shows(t)).collect();
            ts.sort_by(f64::total_cmp);
            ts.dedup_by(|a, b| (*a - *b).abs() < 1e-6);
            keys.extend(ts.into_iter().map(|t| (i, t)));
        }
        keys
    }

    /// The frame key under `p` on the folded Frame row, if any.
    fn frame_key_at(&self, p: Point, b: Rectangle) -> Option<(usize, f64)> {
        let row = self.rows.frame_top..self.rows.frame_top + EFFECTS;
        if !self.folds.frame || !row.contains(&p.y) {
            return None;
        }
        let x = |&(i, t): &(usize, f64)| self.x(self.blocks[i].at(t), b);
        self.frame_keys().into_iter().filter(|k| (x(k) - p.x).abs() <= PICK).min_by(|a, b| (x(a) - p.x).abs().total_cmp(&(x(b) - p.x).abs()))
    }

    /// A cut dragged to `x`: where it would drop.
    fn drag_cut(&self, drag: &mut Drag, x: f32, bounds: Rectangle) -> Option<canvas::Action<Message>> {
        if let Drag::Move { x0, moved, to, .. } = drag {
            *moved |= (x - *x0).abs() > DRAG_FROM;
            *to = self.drop_at(x, bounds);
        }
        Some(canvas::Action::request_redraw().and_capture())
    }

    /// A frame key dragged to `x`: its new time, within its cut.
    fn drag_frame_key(&self, drag: &mut Drag, x: f32) -> Option<canvas::Action<Message>> {
        if let Drag::FrameKey { cut, from, to, x0, per_px, moved } = drag {
            *moved |= (x - *x0).abs() > DRAG_FROM;
            let c = &self.blocks[*cut].cut;
            *to = (*from + (x - *x0) as f64 * *per_px).clamp(c.start, c.end);
        }
        Some(canvas::Action::request_redraw().and_capture())
    }

    /// The picked frame key ringed, and one being dragged at its new time.
    fn draw_frame_key(&self, frame: &mut Frame, theme: &Theme, b: Rectangle, drag: &Drag) {
        if !self.folds.frame {
            return;
        }
        let ink = theme.extended_palette().primary.strong.color;
        let mid = self.rows.frame_top + EFFECTS / 2.0;
        let at = |i: usize, t: f64| self.blocks.get(i).map(|c| self.x(c.at(t), b));
        let shown = match *drag {
            Drag::FrameKey { cut, to, moved: true, .. } => Some((cut, to)),
            _ => self.frame_key,
        };
        if let Some(x) = shown.and_then(|(i, t)| at(i, t)) {
            frame.stroke(&Path::circle(Point::new(x, mid), 6.0), Stroke::default().with_width(1.5).with_color(ink));
        }
    }

    /// Over the cuts: their frames (selected, grouped), labels, effect
    /// keys, edge looks and crossfades.
    fn draw_cut_marks(&self, frame: &mut Frame, theme: &Theme, bounds: Rectangle) {
        for (i, c) in self.blocks.iter().enumerate() {
            let (l, r) = self.block_x(c, bounds);
            belonging(frame, self, theme, (l, r), (0.0, self.rows.cuts), (c.cut.id, c.cut.group));
            // Pieces of one clip: a thin line under each, the clip's colour.
            if let Some(colour) = self.piece_colour(i) {
                frame.fill(&Path::rectangle(Point::new(l + 2.0, self.rows.cuts - 3.0), Size::new((r - l - 4.0).max(1.0), 2.0)), colour);
            }
            if Some(i) == self.picked.cut() {
                selected_block(frame, theme, (l, r), (0.0, self.rows.cuts), (c.cut.start > 1e-3, c.cut.end < c.most - 1e-3));
            }
            // The longest label that fits (about 7 px a character).
            if let Some(label) = c.labels.iter().find(|s| r - l > s.chars().count() as f32 * 7.0 + 24.0) {
                name_tag(frame, (l + 9.0, self.rows.cuts - 19.0), 15.0, label, 12.0, 5.9);
            }
        }
        // Effect keyframes: small squares along the bottom of their cut.
        for c in &self.blocks {
            for t in marked(&c.cut.effects).iter().map(|k| k.t).filter(|&t| c.shows(t)) {
                effect_mark(frame, self.x(c.at(t), bounds), self.rows.effects_top + EFFECTS / 2.0);
            }
        }
        // Edge looks: an orange wedge, deepest at the cut's edge.
        for c in &self.blocks {
            let end = c.from + c.len();
            if let Some(e) = &c.cut.edge_in {
                edge_wedge(frame, self.x(c.from, bounds), self.x(c.from + e.seconds.min(c.len()), bounds), self.rows.cuts);
            }
            if let Some(e) = &c.cut.edge_out {
                edge_wedge(frame, self.x(end, bounds), self.x(end - e.seconds.min(c.len()), bounds), self.rows.cuts);
            }
        }
        // Crossfades: an X over each overlap, as on the music lane.
        for (i, c) in self.blocks.iter().enumerate().filter(|(_, c)| c.cut.crossfade > 0.0) {
            let (l, r) = (self.x(c.from, bounds), self.x(c.from + c.cut.crossfade, bounds));
            crossfade(frame, (l, r), (0.0, self.rows.cuts), true);
            // The join picked: framed as a picked block is.
            if self.picked.join() == Some(i) {
                selection_frame(frame, &block_path((l, r), 0.0, self.rows.cuts), theme);
            }
        }
    }

    /// The playhead dragged to `x`, snapping to what's in reach (Alt held
    /// lets it go free): the lanes' and the ruler's drag alike.
    fn playhead_to(&self, x: f32, bounds: Rectangle) -> Message {
        let t = self.t(x, bounds);
        snapped(self.snap(&[t], self.span / Timeline::width(bounds) as f64, |of| of == Of::Playhead), |by| Message::Scrub(t + by))
    }

    /// Edit time `t` on the frame nearest it of the cut there, as the
    /// player puts the playhead (`Playback::snap`: a clip's frames at its
    /// clip time); past the cuts, on the edit's own frames.
    pub(crate) fn on_frame(&self, t: f64) -> f64 {
        let fps = self.fps.max(1.0);
        match self.blocks.iter().find(|c| t >= c.from && t < c.from + c.len()) {
            // The clip's own frames, through the seam.
            Some(c) => c.at((c.clip(t) * fps).round() / fps),
            None => (t * fps).round() / fps,
        }
    }

    /// Where things snap, edit times, and whose they are: the edit's ends,
    /// the playhead, the pictures' joins, cuts' sounds split from their
    /// pictures, markers, sound clips, the beats of a track that snaps to
    /// them (its clip's: a song dragged doesn't snap to its own), overlays
    /// and text.
    fn snap_targets(&self) -> Vec<(f64, Of)> {
        let mut at = vec![(0.0, Of::Edit), (self.duration, Of::Edit), (self.position, Of::Playhead)];
        for (i, c) in self.blocks.iter().enumerate() {
            at.extend([(c.from, Of::Cut(i)), (c.from + c.len(), Of::Cut(i))]);
            if c.cut.sound_before != 0.0 || c.cut.sound_after != 0.0 {
                // Where its sound's edges are drawn (through its speed).
                let (from, _, len) = c.sound_span();
                at.extend([(from, Of::CutSound(i)), (from + len, Of::CutSound(i))]);
            }
            at.extend(c.cut.marks.iter().filter(|m| c.shows(m.t)).map(|m| (c.at(m.t), Of::Mark(i))));
        }
        for (li, l) in self.sounds.iter().enumerate() {
            at.extend(l.blocks.iter().enumerate().flat_map(|(i, m)| [(m.clip.at, Of::Sound(li, i)), (m.clip.at + m.len(), Of::Sound(li, i))]));
            let beats: Vec<(f64, Of)> = l.blocks.iter().enumerate().filter_map(|(i, m)| Some((i, m, m.clip.beats.filter(|b| b.snap)?))).flat_map(|(i, m, b)| m.beat_times(b.threshold).map(move |t| (t, Of::Sound(li, i)))).collect();
            // On the frame nearest each: where a playhead or a cut can be.
            at.extend(beats.into_iter().map(|(t, of)| (self.on_frame(t), of)));
        }
        for track in Track::ALL {
            for (l, items) in self.track_blocks(track).iter().enumerate() {
                at.extend(items.iter().enumerate().flat_map(|(i, o)| [(o.item.at, Of::Item(track, l, i)), (o.item.at + o.len(), Of::Item(track, l, i))]));
            }
        }
        at
    }

    /// The nearest snap within `SNAP` pixels for any of `edges` (edit
    /// times), skipping targets `own` says move with the drag: how far to
    /// shift, and where it lands. None while snapping is off or Shift held.
    fn snap(&self, edges: &[f64], per_px: f64, own: impl Fn(Of) -> bool) -> Option<(f64, f64)> {
        if !self.snapping {
            return None;
        }
        let reach = SNAP as f64 * per_px;
        self.snap_targets()
            .into_iter()
            .filter(|&(_, of)| !own(of))
            .flat_map(|(t, _)| edges.iter().map(move |e| (t - e, t)))
            .filter(|(d, _)| d.abs() < reach)
            .min_by(|a, b| a.0.abs().total_cmp(&b.0.abs()))
    }

    /// Where a moved cut would land: before the first cut whose middle is
    /// right of `x`.
    fn drop_at(&self, x: f32, b: Rectangle) -> usize {
        self.blocks.iter().filter(|c| self.x(c.from + c.len() / 2.0, b) < x).count()
    }

    /// What's under `p`, in the order a press tries things; `ctrl` and
    /// `shift` as held.
    fn hit(&self, p: Point, b: Rectangle, ctrl: bool, shift: bool) -> Hit {
        if p.y >= self.rows.height - SCROLL {
            return if self.zoomed() { Hit::Scroll } else { Hit::Nothing };
        }
        if let Some((lane, solo)) = self.listen_button_at(p) {
            return Hit::Listen(lane, solo);
        }
        if let Some((lane, fold)) = self.fold_at(p) {
            return Hit::Fold(lane, fold);
        }
        if p.x < HEAD {
            return if self.head_menu(p).is_some() { Hit::Head } else { Hit::Nothing };
        }
        if self.rows.on_transitions(p.y) {
            return self.zone_hit(p.x, b);
        }
        if let Some(h) = self.lane_hit(p, b) {
            return h;
        }
        if let Some((cut, key, t)) = self.effect_at(p, b) {
            return Hit::Effect { cut, key, t };
        }
        let clip_sound = self.rows.on_clip_sound(p.y);
        if clip_sound {
            if let Some((cut, in_edge)) = self.cut_fade_at(p, b) {
                return Hit::CutFade { cut, in_edge };
            }
            if let Some((cut, start)) = self.sound_edge_at(p.x, b) {
                return Hit::SoundEdge { cut, start };
            }
        }
        let point = self.sound_at(p, b);
        // Ctrl on a point takes it away, on any lane.
        if let Some((own, key)) = point
            && (ctrl || clip_sound)
        {
            return Hit::Point { own, key, delete: ctrl };
        }
        if point.is_none()
            && let Some(own) = self.level_tag_hit(p, b)
        {
            return Hit::LevelTag(own);
        }
        if clip_sound {
            // A new point on the cut's line once it shows, or anywhere on
            // the cut with Ctrl; elsewhere a click selects the cut.
            let cut = self.block_at(p.x, b);
            return match self.on_sound_line(p, b).or_else(|| cut.filter(|_| ctrl).map(Own::Cut)) {
                Some(own) => Hit::NewPoint(own),
                None => cut.map_or(Hit::Nothing, Hit::CutSound),
            };
        }
        if p.y < self.rows.cuts {
            return match self.selected_edge(p.x, b) {
                Some((cut, start)) => Hit::CutEdge { cut, start, crossfade: start && shift && cut > 0 },
                None => self.join_at(p.x, b).map(Hit::Join).or_else(|| self.block_at(p.x, b).map(Hit::Cut)).unwrap_or(Hit::Nothing),
            };
        }
        if let Some(lane) = self.rows.sound_at_y(p.y) {
            let which = self.sounds[lane].which;
            if let Some((clip, in_edge)) = self.fade_at(lane, p, b) {
                return Hit::ClipFade { lane, clip, in_edge };
            }
            if let Some((own, key)) = point {
                return Hit::Point { own, key, delete: false };
            }
            if let Some(own) = self.on_sound_line(p, b) {
                return Hit::NewPoint(own);
            }
            let Some(clip) = self.music_at(lane, p.x, b) else { return Hit::Nothing };
            if ctrl {
                return Hit::NewPoint(Own::Clip(which, clip));
            }
            let edge = self.music_edge_at(lane, clip, p.x, b).filter(|_| self.picked.clip() == Some((which, clip)));
            return Hit::Clip { lane, clip, edge };
        }
        if (self.rows.keys_top..self.rows.seek_top).contains(&p.y)
            && let Some((cut, key)) = self.key_at(p.x, b)
        {
            return Hit::Key { cut, key };
        }
        Hit::Playhead
    }
}

/// What's under the pointer on the main lanes. A press acts on it and the
/// pointer's shape says what that press will do: both read this one
/// answer (`Timeline::hit`), so they can't disagree.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Hit {
    /// Nothing a press does anything with.
    Nothing,
    /// The scrollbar, while zoomed in.
    Scroll,
    /// A lane's solo (`true`) or mute button.
    Listen(usize, bool),
    /// A folding lane's tag: folds it (`true`) or opens it.
    Fold(FoldLane, bool),
    /// A lane's header: its menu.
    Head,
    /// A cut's effect keyframe mark, at clip time `t`.
    Effect { cut: usize, key: usize, t: f64 },
    /// A fade knob on a cut's sound.
    CutFade { cut: usize, in_edge: bool },
    /// The selected cut's sound edge (a J- or L-cut).
    SoundEdge { cut: usize, start: bool },
    /// A point on a volume line; `delete` with Ctrl.
    Point { own: Own, key: usize, delete: bool },
    /// A clip's level tag.
    LevelTag(Own),
    /// A new point on `own`'s volume line.
    NewPoint(Own),
    /// A cut on the clip sound lane: selects it.
    CutSound(usize),
    /// The selected cut's edge: a trim, or with Shift on its in edge a
    /// crossfade.
    CutEdge { cut: usize, start: bool, crossfade: bool },
    /// A cut: moves it.
    Cut(usize),
    /// A crossfade's X, the join before cut `.0`: selects it, opening the
    /// Transitions panel on it.
    Join(usize),
    /// A fade knob on a sound clip.
    ClipFade { lane: usize, clip: usize, in_edge: bool },
    /// A sound clip: at the selected clip's edge (`Some(start)`), a trim;
    /// else a move.
    Clip { lane: usize, clip: usize, edge: Option<bool> },
    /// A view keyframe.
    Key { cut: usize, key: usize },
    /// Anywhere else under the cuts: the playhead goes there.
    Playhead,
    /// On the transitions lane (gap 25f): a zone (its join, the cut after
    /// it; `side` none the overlap, else that edge), its length's edge, or
    /// empty lane to draw a new one on.
    Zone { join: usize, side: Option<End> },
    ZoneEdge { cut: usize, side: Option<End> },
    ZoneDraw,
    /// On an automation lane (gap 39).
    /// On an automation lane: the Frame row's (true) or the Effects row's.
    Auto(bool, auto::LaneHit),
    /// The open Speed lane (gap 31e).
    Speed(speed_lane::SpeedHit),
    /// A frame key on the folded Frame row: cut, clip time (gap 107).
    FrameKey(usize, f64),
}

impl Hit {
    /// The pointer's shape over it.
    fn pointer(self) -> mouse::Interaction {
        use mouse::Interaction as I;
        match self {
            Hit::Nothing => I::default(),
            Hit::Listen(..) | Hit::Fold(..) | Hit::Head | Hit::CutSound(_) | Hit::Playhead | Hit::Join(_) | Hit::Zone { .. } => I::Pointer,
            Hit::ZoneDraw => I::Crosshair,
            Hit::Auto(_, h) => h.pointer(),
            Hit::FrameKey(..) | Hit::Speed(speed_lane::SpeedHit::Key { .. }) => I::Grab,
            Hit::Speed(_) => I::Crosshair,
            Hit::Scroll | Hit::Effect { .. } | Hit::Point { .. } | Hit::Cut(_) | Hit::Clip { edge: None, .. } | Hit::Key { .. } => I::Grab,
            Hit::CutFade { .. } | Hit::SoundEdge { .. } | Hit::CutEdge { .. } | Hit::ClipFade { .. } | Hit::Clip { edge: Some(_), .. } | Hit::ZoneEdge { .. } => I::ResizingHorizontally,
            Hit::LevelTag(_) => I::ResizingVertically,
            Hit::NewPoint(_) => I::Crosshair,
        }
    }
}

impl Timeline {
    /// `track`'s lanes' blocks, 0 the lowest.
    fn track_blocks(&self, track: Track) -> &[Vec<OverlayBlock>] {
        match track {
            Track::Overlay => &self.overlays,
            Track::Text => &self.texts,
        }
    }

    /// `track`'s lanes' automation lanes, lane by lane.
    fn track_auto(&self, track: Track) -> &[Vec<super::automation_ui::Param>] {
        match track {
            Track::Overlay => &self.overlay_auto,
            Track::Text => &self.text_auto,
        }
    }

    /// The two layers: block backgrounds with their thumbnails, and over them
    /// everything else, which also takes the mouse. Within one layer iced
    /// draws images over shapes, so the labels and handles need their own.
    pub fn view<'a>(self) -> iced::Element<'a, Message> {
        let t = Arc::new(self);
        use iced::widget::canvas;
        let layers = iced::widget::stack![
            canvas(Pictures(t.clone())).width(iced::Length::Fill).height(t.rows.height),
            canvas(Marks(t.clone())).width(iced::Length::Fill).height(t.rows.height),
        ];
        // Zoomed in, what is outside the window is drawn outside the widget;
        // canvases don't clip, so the container does.
        let lane = |track, l| {
            let lane = OverlayLane(t.clone(), track, l);
            let height = lane.height();
            iced::widget::container(canvas(lane).width(iced::Length::Fill).height(height)).clip(true).into()
        };
        // A track's lanes, the top one first (what's above is drawn over);
        // folded, the top one alone, a thin row of every lane's items.
        let group = |track: Track| -> Vec<iced::Element<'a, Message>> {
            let n = t.track_blocks(track).len();
            let folded = OverlayLane(t.clone(), track, n - 1).folded();
            (0..n).rev().take(if folded { 1 } else { n }).map(|l| lane(track, l)).collect()
        };
        let ruler = canvas(Ruler(t.clone())).width(iced::Length::Fill).height(t.ruler);
        let flags = canvas(Flags(t.clone())).width(iced::Length::Fill).height(t.flags_height());
        let mut rows: Vec<iced::Element<'a, Message>> = vec![iced::widget::container(flags).clip(true).into(), iced::widget::container(ruler).clip(true).into()];
        rows.extend(group(Track::Text));
        rows.extend(group(Track::Overlay));
        rows.push(iced::widget::container(layers).clip(true).into());
        iced::widget::column(rows).into()
    }

    /// The sound lanes: each one's clips with their waveforms and handles,
    /// and where the video ends, what runs past it dimmed (it fades out
    /// there).
    fn draw_sounds(&self, frame: &mut Frame, theme: &Theme, b: Rectangle) {
        for lane in 0..self.sounds.len() {
            self.draw_sound_lane(frame, theme, b, lane);
        }
    }

    fn draw_sound_lane(&self, frame: &mut Frame, theme: &Theme, b: Rectangle, li: usize) {
        let palette = theme.extended_palette();
        let SoundLane { which, blocks, track } = &self.sounds[li];
        let colour = lane_colour(crate::mixcheck::Lane::Track(*which), theme);
        let (top, h) = (self.rows.sound_top(li) + 2.0, self.rows.lane_h(li) - 4.0);
        if self.rows.folded[li] {
            // Folded: where its clips are, thin, its name to open it.
            let mid = self.rows.sound_top(li) + self.rows.lane_h(li) / 2.0;
            folded_strips(frame, self, b, mid, blocks.iter().map(|m| (m.clip.at, m.len())), colour);
            return;
        }
        lane_ground(frame, self, b, (top, h), self.duration, 4.0, palette.background.weak.color.scale_alpha(0.5));
        for (i, m) in blocks.iter().enumerate() {
            let (l, r) = (self.x(m.clip.at, b) + GAP / 2.0, self.x(m.clip.at + m.len(), b) - GAP / 2.0);
            if r < 0.0 || l > b.width {
                continue;
            }
            let selected = Some((*which, i)) == self.picked.clip();
            coloured_block(frame, (l, r), (top, h), colour, selected);
            // The waveform as it's heard: the track's level and line, the
            // clip's own, its fades and crossfades (`mixdown::clip_gain`).
            if let Some(w) = &m.wave {
                let heard = |t: f64| crate::mixdown::clip_gain(track, i, m.clip.at + t - m.clip.start, self.video) as f32;
                let wave = Wave { left: l, right: r, top, height: h, start: m.clip.start, len: m.len(), speed: &crate::speed::NORMAL };
                wave.draw(frame, b, w, m.even_wave.as_ref().unwrap_or(w), heard, palette.background.base.text.scale_alpha(0.7));
            }
            if let Some(shown) = m.clip.beats {
                for t in m.beat_times(shown.threshold) {
                    let x = self.x(t, b);
                    frame.fill(&Path::rectangle(Point::new(x - 0.75, top + h / 2.0), Size::new(1.5, h / 2.0)), BEAT_COLOUR);
                    // Snapping, where a cut on it lands: the frame nearest,
                    // a notch atop the line when that's a pixel or more away.
                    let f = self.x(self.on_frame(t), b);
                    if shown.snap && (f - x).abs() >= 1.0 {
                        frame.fill(&Path::rectangle(Point::new(f.min(x), top + h / 2.0 - 3.0), Size::new((f - x).abs().max(1.0), 3.0)), BEAT_COLOUR);
                        frame.fill(&Path::rectangle(Point::new(f - 1.0, top + h / 2.0 - 7.0), Size::new(2.0, 7.0)), BEAT_COLOUR);
                    }
                }
            }
            draw_fades(frame, (l, r), top, h, m.len(), (m.clip.fade_in, m.clip.fade_out));
            belonging(frame, self, theme, (l, r), (top, h), (m.clip.id, m.clip.group));
            if selected {
                selected_block(frame, theme, (l, r), (top, h), (m.clip.start > 1e-3, m.clip.start + m.len() < m.most - 1e-3));
            }
            // At the bottom: the volume line runs along the top.
            if r - l > m.label.chars().count() as f32 * 6.0 + 28.0 {
                name_tag(frame, (l + 9.0, top + h - 18.0), 16.0, &m.label, 11.0, 5.5);
            }
        }
        // Overlaps are crossfades.
        for (i, a) in blocks.iter().enumerate() {
            for c in &blocks[i + 1..] {
                let (t0, t1) = (a.clip.at.max(c.clip.at), (a.clip.at + a.len()).min(c.clip.at + c.len()));
                if t1 - t0 > 1e-6 {
                    crossfade(frame, (self.x(t0, b), self.x(t1, b)), (top, h), true);
                }
            }
        }
        // Past the video's end the sound fades out in the export: dim it,
        // and mark the end.
        // A clip reaching it: the mark red (gap 101).
        let reaches = at_film_end(self.video, blocks.iter().map(|m| m.clip.at + m.len()));
        if self.duration > self.video + 1e-6 {
            let x = self.x(self.video, b);
            let to = self.x(self.duration, b);
            frame.fill(&Path::rectangle(Point::new(x, top), Size::new((to - x).max(0.0), h)), iced::Color::from_rgba(0.0, 0.0, 0.0, 0.55));
        }
        if self.duration > self.video + 1e-6 || reaches {
            let ink = if reaches { palette.danger.base.color } else { palette.background.base.text.scale_alpha(0.8) };
            frame.fill(&Path::rectangle(Point::new(self.x(self.video, b) - 1.0, self.rows.sound_top(li)), Size::new(2.0, self.rows.lane_h(li))), ink);
        }
        // Each clip's own line, inside it.
        for i in 0..blocks.len() {
            if let Some(o) = self.own_place(Own::Clip(*which, i)) {
                self.draw_own_line(frame, b, Own::Clip(*which, i), &o);
            }
        }
        for (i, m) in blocks.iter().enumerate() {
            draw_tag(frame, self.level_tag_at(Own::Clip(*which, i), b), &m.level);
        }
    }

    /// An own volume line (a cut's or a sound clip's) inside its block
    /// (`o`), once it has points; points outside it aren't drawn (their
    /// indices still count).
    fn draw_own_line(&self, frame: &mut Frame, b: Rectangle, own: Own, o: &OwnPlace) {
        let (lane, start, end, keys) = (o.lane, o.start, o.end(), o.keys);
        if keys.is_empty() {
            return;
        }
        let x = |t: f64| self.x(o.edit(t), b);
        let at = |t: f64| crate::project::volume_at(keys, t);
        let points: Vec<_> = keys.iter().map(|k| if k.t >= start && k.t <= end { (x(k.t), k.volume) } else { (f32::NAN, k.volume) }).collect();
        let selected = self.picked.point().filter(|p| p.0 == own).map(|p| p.1);
        let (l, r) = (x(start) + GAP / 2.0, x(end) - GAP / 2.0);
        // Its own times along it: every few pixels (a bent stretch drawn as
        // it sounds, gap 33h) and at each point (its corners sharp).
        let mut times: Vec<f64> = (0..).map(|n| l + n as f32 * LINE_STEP).take_while(|&px| px < r).map(|px| o.own(self.t(px, b)).clamp(start, end)).collect();
        times.extend(keys.iter().map(|k| k.t).filter(|t| (start..=end).contains(t)));
        times.push(end);
        times.sort_by(f64::total_cmp);
        let line: Vec<(f32, f64)> = times.iter().map(|&t| (x(t).clamp(l, r), at(t))).collect();
        draw_line(frame, b, lane, SOUND_LINE, &line, &points, selected);
    }

    /// The clip sound lane: under each cut, the waveform of what it plays,
    /// and the lane's name.
    fn draw_clip_sound(&self, frame: &mut Frame, theme: &Theme, b: Rectangle) {
        let palette = theme.extended_palette();
        let (top, h) = (self.rows.cuts + 1.0, self.rows.clip_sound - 2.0);
        lane_ground(frame, self, b, (top, h), self.video, 3.0, palette.background.weak.color.scale_alpha(0.35));
        for (i, c) in self.blocks.iter().enumerate() {
            let (l, r) = self.sound_x(c, b);
            if r < 0.0 || l > b.width {
                continue;
            }
            let block = Path::rounded_rectangle(Point::new(l, top), Size::new((r - l).max(1.0), h), 3.0.into());
            frame.fill(&block, SOUND_LINE.scale_alpha(if Some(i) == self.picked.cut() { 0.35 } else { 0.18 }));
            // A sound split from its picture (J, L or short) gets a frame of
            // its own: it no longer ends where the picture does.
            if c.cut.sound_before != 0.0 || c.cut.sound_after != 0.0 {
                frame.stroke(&block, Stroke::default().with_width(1.5).with_color(SOUND_LINE.scale_alpha(0.9)));
            }
            let Some(w) = &c.wave else { continue };
            // As it's heard: evened out (once that's read), its level and
            // points, the clips' level; what the file holds faint behind.
            let (_, from, len) = c.sound_span();
            // Its fades are edit seconds from its sound's edges.
            let ramp = |t: f64| {
                let into = c.cut.speed.edit_secs(from, t);
                crate::project::fade_ramp(into, len - into, c.cut.sound_fade_in, c.cut.sound_fade_out)
            };
            let heard = |t: f64| crate::mixdown::cut_gain(self.clips_db, c.cut.sound_db(), crate::project::volume_at(&c.cut.volume, t), ramp(t)) as f32;
            let wave = Wave { left: l, right: r, top, height: h, start: from, len, speed: &c.cut.speed };
            wave.draw(frame, b, w, c.even_wave.as_ref().unwrap_or(w), heard, palette.background.base.text.scale_alpha(0.6));
        }
        // Its sound's fades, a handle at each top corner as on sound clips.
        for c in &self.blocks {
            let (l, r) = self.sound_x(c, b);
            if r < 0.0 || l > b.width || c.wave.is_none() {
                continue;
            }
            draw_fades(frame, (l, r), top, h, c.sound_span().2, (c.cut.sound_fade_in, c.cut.sound_fade_out));
        }
        // The selected cut's sound edges, to drag apart from its picture:
        // yellow where its clip has more sound, red at the file's end.
        if let Some(c) = self.picked.cut().and_then(|i| self.blocks.get(i)) {
            let more = (c.cut.start - c.cut.sound_before > 0.01, c.cut.end + c.cut.sound_after < c.most - 0.01);
            trim_handles(frame, self.sound_x(c, b), top, h, more);
        }
        // Each cut's level, where there's room: a tag at its left, so a
        // lowered or muted cut shows in words, not colour alone; dragged up
        // or down, the knob for its level.
        for (i, c) in self.blocks.iter().enumerate() {
            draw_tag(frame, self.level_tag_at(Own::Cut(i), b), &c.level);
        }
        // Through a crossfade the two cuts' sounds overlap, as their
        // pictures do.
        for c in self.blocks.iter().filter(|c| c.cut.crossfade > 0.0) {
            crossfade(frame, (self.x(c.from, b), self.x(c.from + c.cut.crossfade, b)), (top, h), false);
        }
        self.draw_sound(frame, b);

    }

    /// Each cut's sound line on the clip sound lane, for cuts with points:
    /// the points within the cut, and the line from its in to its out point.
    fn draw_sound(&self, frame: &mut Frame, b: Rectangle) {
        for ci in 0..self.blocks.len() {
            if let Some(o) = self.own_place(Own::Cut(ci)) {
                self.draw_own_line(frame, b, Own::Cut(ci), &o);
            }
        }
    }

    /// Where `own`'s level tag sits, if its block has room for it: at its
    /// left, past the lane's name, in the middle of its lane.
    fn level_tag_at(&self, own: Own, b: Rectangle) -> Option<Rectangle> {
        let (label, from, len, top, h) = match own {
            Own::Cut(i) => {
                let c = self.blocks.get(i)?;
                (&c.level, c.from, c.len(), self.rows.cuts + 1.0, self.rows.clip_sound - 2.0)
            }
            Own::Clip(which, i) => {
                let li = self.sounds.iter().position(|l| l.which == which).filter(|&li| !self.rows.folded[li])?;
                let m = self.sounds[li].blocks.get(i)?;
                (&m.level, m.clip.at, m.len(), self.rows.sound_top(li) + 2.0, self.rows.lane_h(li) - 4.0)
            }
        };
        let (l, r) = (self.x(from, b) + GAP / 2.0, self.x(from + len, b) - GAP / 2.0);
        let w = label.chars().count() as f32 * 6.0 + 8.0;
        if r - l < w + 12.0 || r < 0.0 || l > b.width {
            return None;
        }
        // Inside its clip, past the header column.
        let x = l.max(HEAD + PICK + 4.0).min(r - w - 4.0);
        Some(Rectangle::new(Point::new(x, top + h / 2.0 - 7.0), Size::new(w, 14.0)))
    }

    /// Sound lane `li`'s name tag: with its fold arrow for SFX 2 («▸ SFX 2
    /// (3)» folded, «▾ SFX 2» open), plain for the others; «· sync» while
    /// its sync lock is on (gap 99).
    fn sound_tag(&self, li: usize) -> String {
        let lane = &self.sounds[li];
        let name = match lane.which {
            SoundTrack::Sfx2 if self.rows.folded[li] => format!("▸ {} ({})", lane.which.name(), lane.blocks.len()),
            SoundTrack::Sfx2 => format!("▾ {}", lane.which.name()),
            w => w.name().to_owned(),
        };
        if lane.track.sync { format!("{name} · sync") } else { name }
    }

    /// The header column over the cut, clip sound, keyframe and sound
    /// lanes: each lane's name, solo and mute, and its level when not 0 dB.
    fn draw_heads(&self, frame: &mut Frame, theme: &Theme) {
        draw_head_ground(frame, theme, self.rows.height);
        let ink = theme.extended_palette().background.base.text.scale_alpha(0.45);
        let video = theme.extended_palette().primary.base.color;
        head_cell(frame, 0.0, self.rows.cuts, video);
        head_cell(frame, self.rows.cuts, self.rows.clip_sound, SOUND_LINE);
        head_cell(frame, self.rows.trans_top, self.rows.trans, TRANSITION);
        head_cell(frame, self.rows.effects_top, self.rows.seek_top - self.rows.effects_top, iced::Color::TRANSPARENT);
        for li in 0..self.sounds.len() {
            head_cell(frame, self.rows.sound_top(li), self.rows.lane_h(li), lane_colour(crate::mixcheck::Lane::Track(self.sounds[li].which), theme));
        }
        lane_tag(frame, "Video", video, self.rows.cuts / 2.0);
        lane_tag(frame, &self.trans_tag(), TRANSITION, self.rows.trans_top + self.rows.trans / 2.0);
        let (top, h) = (self.rows.cuts + 1.0, self.rows.clip_sound - 2.0);
        lane_tag(frame, "Clip sound", SOUND_LINE, tag_mid(top, h));
        draw_listen(frame, "Clip sound", tag_mid(top, h), &self.listen, super::listen::CLIP_SOUND);
        head_level(frame, top, h, self.clips_db);
        let (lanes, framing) = (self.cut_lanes(), self.frame_lanes());
        head_rows(frame, theme, (self.rows.effects_top, &lanes.tag()), (self.rows.keys > 0.0).then_some((self.rows.keys_top, "View")));
        head_rows(frame, theme, (self.rows.frame_top, &framing.tag()), None);
        head_rows(frame, theme, (self.rows.speed_top, &self.speed_tag()), None);
        lanes.draw_heads(frame, theme);
        framing.draw_heads(frame, theme);
        frame.fill_text(Text { content: "SOUND".into(), position: Point::new(PICK + 4.0, self.rows.seek_top + SEEK / 2.0), color: ink, size: 9.5.into(), align_y: Vertical::Center, ..Default::default() });
        for (li, lane) in self.sounds.iter().enumerate() {
            let colour = lane_colour(crate::mixcheck::Lane::Track(lane.which), theme);
            let (top, h) = (self.rows.sound_top(li) + 2.0, self.rows.lane_h(li) - 4.0);
            let mid = if self.rows.folded[li] { self.rows.sound_top(li) + self.rows.lane_h(li) / 2.0 } else { tag_mid(top, h) };
            lane_tag(frame, &self.sound_tag(li), colour, mid);
            draw_listen(frame, &self.sound_tag(li), mid, &self.listen, super::listen::lane_of(lane.which));
            if !self.rows.folded[li] {
                head_level(frame, top, h, lane.track.volume);
            }
        }
    }

    /// The menu a lane's header opens: an automation lane's scale (gap
    /// 108); a sound lane's own level and what acts on the whole lane.
    fn head_menu(&self, p: Point) -> Option<super::sound_ui::Menu> {
        use super::sound_ui::Menu;
        if let Some(param) = self.cut_lanes().head_at(p).or_else(|| self.frame_lanes().head_at(p)) {
            Some(Menu::Scale(param))
        } else if self.rows.on_clip_sound(p.y) {
            Some(Menu::ClipSound)
        } else {
            self.rows.sound_at_y(p.y).map(|li| Menu::Track(self.sounds[li].which))
        }
    }

    /// Everything the sound lanes and the clip sound lane are drawn from
    /// (`draw_sounds`, `draw_clip_sound`), hashed: while it holds, their
    /// kept drawing is right. The playhead isn't in it, so playing and
    /// dragging the playhead never redraw them.
    fn sound_key(&self, b: Rectangle, theme: &Theme) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        let f = |h: &mut std::collections::hash_map::DefaultHasher, v: f64| v.to_bits().hash(h);
        for v in [self.start, self.span, self.clips_db, self.duration, self.video, b.width as f64, b.height as f64] {
            f(&mut h, v);
        }
        let ptr = |w: &Option<Arc<crate::waveform::Waveform>>| w.as_ref().map_or(0, |w| Arc::as_ptr(w) as usize);
        for c in &self.blocks {
            for v in [c.from, c.len(), c.cut.start, c.most, c.cut.sound_before, c.cut.sound_after, c.cut.sound_fade_in, c.cut.sound_fade_out, c.cut.sound_db(), c.cut.gain, c.cut.crossfade] {
                f(&mut h, v);
            }
            // Every field of a point: its bend redraws the line too (gap 33h).
            for k in &c.cut.volume {
                f(&mut h, k.t);
                f(&mut h, k.volume);
                f(&mut h, k.curve);
            }
            // Its speed draws its sound at other edit times (the seam).
            for k in &c.cut.speed.keys {
                f(&mut h, k.t);
                f(&mut h, k.rate);
            }
            (ptr(&c.wave), ptr(&c.even_wave)).hash(&mut h);
            c.level.hash(&mut h);
        }
        for l in &self.sounds {
            format!("{:?}{:?}", l.which, l.track).hash(&mut h);
            for m in &l.blocks {
                for v in [m.clip.at, m.clip.start, m.len(), m.most, m.clip.fade_in, m.clip.fade_out] {
                    v.to_bits().hash(&mut h);
                }
                for k in &m.clip.volume {
                    (k.t.to_bits(), k.volume.to_bits(), k.curve.to_bits()).hash(&mut h);
                }
                (ptr(&m.wave), ptr(&m.even_wave), m.hits.as_ref().map_or(0, |b| Arc::as_ptr(b) as usize), format!("{:?}", m.clip.beats), &m.label, &m.level).hash(&mut h);
            }
        }
        // The sound lanes show a selected cut, clip or point; not an item.
        format!("{:?}{:?}{:?}{:?}{:?}{:?}{:?}", self.rows, self.picked.cut(), self.picked.clip(), self.picked.point(), theme.extended_palette().background.base.color, self.groups, self.also).hash(&mut h);
        h.finish()
    }

    /// The middle of sound lane `li`'s name in the header (`tag_mid`).
    fn sound_mid(&self, li: usize) -> f32 {
        if self.rows.folded[li] { self.rows.sound_top(li) + self.rows.lane_h(li) / 2.0 } else { tag_mid(self.rows.sound_top(li) + 2.0, self.rows.lane_h(li) - 4.0) }
    }

    /// The fold toggle under `p`: a folded lane anywhere (but its solo and
    /// mute), an open one on its name tag.
    fn fold_at(&self, p: Point) -> Option<(FoldLane, bool)> {
        // The Effects row's name folds its automation lanes, while it has any.
        if self.cut_lanes().on_tag(p) {
            return Some((FoldLane::Effects, !self.folds.effects));
        }
        if self.frame_lanes().on_tag(p) {
            return Some((FoldLane::Frame, !self.folds.frame));
        }
        if self.speed_on_tag(p) {
            return Some((FoldLane::Speed, !self.folds.speed));
        }
        // The transitions lane: folded, anywhere opens it; open, its name.
        if self.rows.on_transitions(p.y) {
            let folded = self.folds.transitions;
            let mid = self.rows.trans_top + self.rows.trans / 2.0;
            return (folded || (p.x < HEAD && fold_tag(&self.trans_tag(), mid).contains(p))).then_some((FoldLane::Transitions, !folded));
        }
        let li = self.rows.sound_at_y(p.y)?;
        if self.sounds[li].which != SoundTrack::Sfx2 {
            return None;
        }
        let folded = self.rows.folded[li];
        (folded || fold_tag(&self.sound_tag(li), self.sound_mid(li)).contains(p)).then_some((FoldLane::Sfx2, !folded))
    }

    /// A sound lane's solo (`true`) or mute button under `p`: the lane
    /// (`listen::lane_of`) and which.
    fn listen_button_at(&self, p: Point) -> Option<(usize, bool)> {
        let (name, mid, lane) = if self.rows.on_clip_sound(p.y) {
            ("Clip sound".to_owned(), tag_mid(self.rows.cuts + 1.0, self.rows.clip_sound - 2.0), super::listen::CLIP_SOUND)
        } else {
            let li = self.rows.sound_at_y(p.y)?;
            let which = self.sounds[li].which;
            (self.sound_tag(li), self.sound_mid(li), super::listen::lane_of(which))
        };
        let [solo, mute] = listen_buttons(&name, mid);
        if solo.expand(1.0).contains(p) {
            Some((lane, true))
        } else {
            mute.expand(1.0).contains(p).then_some((lane, false))
        }
    }

    /// The level tag under `p`: whose it is.
    fn level_tag_hit(&self, p: Point, b: Rectangle) -> Option<Own> {
        let tag = |own: Own| self.level_tag_at(own, b).is_some_and(|r| r.expand(2.0).contains(p)).then_some(own);
        if self.rows.on_clip_sound(p.y) {
            (0..self.blocks.len()).find_map(|i| tag(Own::Cut(i)))
        } else {
            let li = self.rows.sound_at_y(p.y)?;
            let which = self.sounds[li].which;
            (0..self.sounds[li].blocks.len()).find_map(|i| tag(Own::Clip(which, i)))
        }
    }

    /// A press on `own`'s level tag: a second within `DOUBLE_CLICK` puts it
    /// back to its normal level; else a drag of the level starts.
    fn tag_press(&self, drag: &mut Drag, last: &mut Option<(std::time::Instant, Own)>, own: Own, p: Point) -> Option<Message> {
        let now = std::time::Instant::now();
        if last.take().is_some_and(|(at, o)| o == own && now - at < DOUBLE_CLICK) {
            return Some(Message::Sound(super::sound_ui::SoundMsg::Restore(own)));
        }
        *last = Some((now, own));
        *drag = Drag::Level { own, y0: p.y, from: self.level_of(own)? };
        Some(match own {
            Own::Cut(i) => Message::Select(i),
            Own::Clip(which, i) => Message::SelectMusic(which, i),
        })
    }

    /// The level `own` has now, dB.
    fn level_of(&self, own: Own) -> Option<f64> {
        match own {
            Own::Cut(i) => self.blocks.get(i).map(|c| c.cut.gain),
            Own::Clip(which, i) => self.sounds.iter().find(|l| l.which == which)?.track.clips.get(i).map(|c| c.gain),
        }
    }

    /// A cut block's left and right edges.
    fn block_x(&self, c: &Block, b: Rectangle) -> (f32, f32) {
        (self.x(c.from, b) + GAP / 2.0, self.x(c.from + c.len(), b) - GAP / 2.0)
    }

    /// Where a cut's sound is drawn on the clip sound lane: its picture's
    /// stretch, wider or narrower by what runs past it or stops short.
    fn sound_x(&self, c: &Block, b: Rectangle) -> (f32, f32) {
        let (from, _, len) = c.sound_span();
        (self.x(from, b) + GAP / 2.0, self.x(from + len, b) - GAP / 2.0)
    }

    /// The selected cut's sound edge under `x` on the clip sound lane: in
    /// (`true`) or out.
    fn sound_edge_at(&self, x: f32, b: Rectangle) -> Option<(usize, bool)> {
        let i = self.picked.cut().filter(|&i| i < self.blocks.len())?;
        let (l, r) = self.sound_x(&self.blocks[i], b);
        if x < l - EDGE || x > r + EDGE {
            return None;
        }
        edge_of(l, r, x).map(|start| (i, start))
    }
}

/// An overlay track's lane (the text's on top, then the pictures'), over
/// the cuts: a canvas of its own, so the rows under it keep their places.
/// A lane of a text or overlay track (gap 70): the timeline, the track,
/// the lane (0 the lowest).
struct OverlayLane(Arc<Timeline>, Track, usize);

#[derive(Default)]
enum OverlayDrag {
    #[default]
    None,
    /// An item moved along, and up or down onto lane `lane` of its track
    /// (gap 97), landing there when let go at the pointer's time `aim`.
    Move { item: usize, x0: f32, at: f64, per_px: f64, lane: usize, aim: f64, moved: bool },
    /// An edge, at own time `from` when pressed.
    Trim { item: usize, start: bool, x0: f32, from: f64, per_px: f64 },
    /// A video slipped (Alt held, gap 4): its own time starting at `from`
    /// when pressed.
    Slip { item: usize, x0: f32, from: f64, per_px: f64 },
    /// A keyframe mark: item `item`'s effect keyframe `key` (`effects`) or
    /// motion keyframe, to another time.
    Key { item: usize, effects: bool, key: usize },
    /// On its automation lanes (its Motion row's if `true`).
    Auto(bool, auto::LaneDrag),
}

/// What's under the pointer on an overlay lane, read by a press and by
/// the pointer's shape alike (`OverlayLane::hit`).
#[derive(Debug, Clone, Copy, PartialEq)]
enum OverlayHit {
    Nothing,
    /// The lane's name, or the folded lane: folds or opens it.
    Fold,
    /// A button in the lane's head (`Sign`).
    Sign(Sign),
    /// A keyframe mark (see `OverlayLane::key_at`), at edit time `at`.
    Key { item: usize, effects: bool, key: usize, at: f64 },
    /// The keyframe rows away from a mark: the playhead goes there.
    Seek,
    /// The selected item's edge: a trim.
    Edge { item: usize, start: bool },
    /// An item: selects and moves it.
    Item(usize),
    /// The lane away from its items: nothing selected.
    Empty,
    /// Its automation lanes (gap 39), its Motion row's if `true`, and that
    /// row's name folding them.
    Auto(bool, auto::LaneHit),
    LanesFold(bool),
}

impl OverlayHit {
    /// The pointer's shape over it.
    fn pointer(self) -> mouse::Interaction {
        use mouse::Interaction as I;
        match self {
            OverlayHit::Nothing | OverlayHit::Empty => I::default(),
            OverlayHit::Fold | OverlayHit::Sign(_) | OverlayHit::Seek | OverlayHit::LanesFold(_) => I::Pointer,
            OverlayHit::Auto(_, h) => h.pointer(),
            OverlayHit::Key { .. } | OverlayHit::Item(_) => I::Grab,
            OverlayHit::Edge { .. } => I::ResizingHorizontally,
        }
    }
}

impl OverlayLane {
    fn blocks(&self) -> &[OverlayBlock] {
        self.0.track_blocks(self.1).get(self.2).map_or(&[], Vec::as_slice)
    }

    /// The item `i` on this lane, as the edit knows it.
    fn r(&self, i: usize) -> crate::overlay::ItemRef {
        (self.1, self.2, i)
    }

    /// How many lanes its track has (one at least: `App::shown_lanes`), and
    /// whether this is the top one (it carries the track's name, fold and
    /// «+»).
    fn count(&self) -> usize {
        self.0.track_blocks(self.1).len()
    }
    fn top(&self) -> bool {
        self.2 + 1 == self.count()
    }

    /// The lane of its track at height `y` (from this lane's top; above it
    /// negative): the lanes above are drawn over it, the lowest last.
    fn lane_at_y(&self, y: f32) -> usize {
        let height = |l: usize| OverlayLane(self.0.clone(), self.1, l).height();
        let mut l = self.2;
        if y < 0.0 {
            // How far above this lane's top the one reached starts.
            let mut above = 0.0;
            while l + 1 < self.count() && y < -above {
                l += 1;
                above += height(l);
            }
        } else {
            let mut bottom = height(l);
            while l > 0 && y >= bottom {
                l -= 1;
                bottom += height(l);
            }
        }
        l
    }

    /// Its name and whether it's hidden (gap 97).
    fn head(&self) -> LaneHead {
        self.0.lane_heads[self.1.index()].get(self.2).cloned().unwrap_or_default()
    }

    /// The buttons in its head, right to left, and where they sit: the
    /// top lane's «+», an empty lane's «×» (of several), the eye.
    fn signs(&self) -> Vec<(Sign, Rectangle)> {
        let mut signs = Vec::new();
        if self.top() {
            signs.push(Sign::Add);
        }
        if self.count() > 1 && self.blocks().is_empty() {
            signs.push(Sign::Remove);
        }
        signs.push(Sign::Eye);
        if !self.past_end().is_empty() {
            signs.push(Sign::Trim);
        }
        signs.into_iter().enumerate().map(|(k, s)| (s, Rectangle::new(Point::new(HEAD - 20.0 - 18.0 * k as f32, 4.0), Size::new(16.0, 16.0)))).collect()
    }

    /// A left press at `p` on the lane: what it does, and the drag it
    /// starts.
    fn press(&self, drag: &mut OverlayDrag, p: Point, bounds: Rectangle) -> Option<canvas::Action<Message>> {
        let t = &self.0;
        let per_px = t.span / Timeline::width(bounds) as f64;
        let message = match self.hit(p, bounds) {
            OverlayHit::Nothing => return None,
            OverlayHit::Fold => Message::Fold(self.fold_lane(), !self.folded()),
            OverlayHit::Sign(Sign::Add) => Message::LaneAdd(self.1),
            OverlayHit::Sign(Sign::Remove) => Message::LaneRemove(self.1, self.2),
            OverlayHit::Sign(Sign::Eye) => Message::LaneHide(self.1, self.2, !self.head().hidden),
            OverlayHit::Sign(Sign::Trim) => Message::TrimToEnd(self.past_end()),
            OverlayHit::LanesFold(motion) => Message::Fold(self.fold_of(motion), !self.lanes(motion).folded),
            OverlayHit::Auto(motion, h) => match self.lanes(motion).press(h, p, t.held.command()) {
                Ok(d) => {
                    *drag = OverlayDrag::Auto(motion, d);
                    return Some(canvas::Action::request_redraw().and_capture());
                }
                Err(message) => message,
            },
            OverlayHit::Key { item, effects, key, at } => {
                // A jump there, and a drag retimes it.
                *drag = OverlayDrag::Key { item, effects, key };
                Message::OverlayJump(at)
            }
            OverlayHit::Seek => Message::OverlayJump(t.t(p.x, bounds)),
            OverlayHit::Empty => Message::LaneActive(self.1, self.2),
            OverlayHit::Edge { item, start } => {
                let o = &self.blocks()[item];
                *drag = OverlayDrag::Trim { item, start, x0: p.x, from: if start { o.item.start } else { o.item.start + o.len() }, per_px };
                Message::OverlaySelect(Some(self.r(item)))
            }
            OverlayHit::Item(item) if t.held.alt() && self.blocks()[item].item.is_video() => {
                *drag = OverlayDrag::Slip { item, x0: p.x, from: self.blocks()[item].item.start, per_px };
                Message::OverlaySelect(Some(self.r(item)))
            }
            OverlayHit::Item(item) => {
                let at = self.blocks()[item].item.at;
                *drag = OverlayDrag::Move { item, x0: p.x, at, per_px, lane: self.2, aim: at, moved: false };
                Message::OverlaySelect(Some(self.r(item)))
            }
        };
        Some(canvas::Action::publish(message).and_capture())
    }

    /// The lane's signs on its head: the track's «+» on its top lane, «×»
    /// on an empty one of several, the eye, and a red «✂» when something
    /// on it runs past the film's end.
    fn draw_signs(&self, frame: &mut Frame, theme: &Theme) {
        let palette = theme.extended_palette();
        let ink = palette.background.base.text.scale_alpha(0.75);
        let hidden = self.head().hidden;
        for (s, r) in self.signs() {
            let glyph = match s {
                Sign::Add => "+",
                Sign::Remove => "×",
                Sign::Trim => "✂",
                Sign::Eye if hidden => "○",
                Sign::Eye => "◉",
            };
            frame.fill(&Path::rounded_rectangle(r.position(), r.size(), 3.0.into()), palette.background.strong.color.scale_alpha(0.6));
            let ink = if s == Sign::Trim { palette.danger.base.color } else { ink };
            frame.fill_text(Text { content: glyph.to_owned(), position: r.center(), color: ink, size: 13.0.into(), align_x: iced::advanced::text::Alignment::Center, align_y: Vertical::Center, ..Default::default() });
        }
    }

    /// This lane's items past the film's end, by id (gap 101).
    fn past_end(&self) -> Vec<crate::project::Id> {
        let end = self.0.video;
        self.blocks().iter().filter(|o| end > 0.0 && o.item.at + o.len() > end + 1e-3).map(|o| o.item.id).collect()
    }

    fn item_at(&self, x: f32, b: Rectangle) -> Option<usize> {
        self.blocks().iter().position(|o| x >= self.0.x(o.item.at, b) && x <= self.0.x(o.item.at + o.len(), b))
    }

    fn edge_at(&self, i: usize, x: f32, b: Rectangle) -> Option<bool> {
        let o = &self.blocks()[i];
        edge_of(self.0.x(o.item.at, b), self.0.x(o.item.at + o.len(), b), x)
    }

    fn folded(&self) -> bool {
        match self.1 {
            Track::Text => self.0.folds.text,
            Track::Overlay => self.0.folds.overlay,
        }
    }

    fn fold_lane(&self) -> FoldLane {
        match self.1 {
            Track::Text => FoldLane::Text,
            Track::Overlay => FoldLane::Overlay,
        }
    }

    /// The lane, and its keyframe rows once it has items; folded, a thin row.
    fn height(&self) -> f32 {
        if self.folded() {
            FOLDED
        } else if self.blocks().is_empty() {
            self.0.rows.overlay
        } else {
            self.motion_top() + KEYS + self.lanes(true).height()
        }
    }

    /// A right-click: on an automation lane a point's ease or a clip gone,
    /// on its head its scale (gap 108); on the lane's name its menu (to
    /// name it, gap 97, or lock it, 99b); on an overlay picture what file
    /// it is (text has none).
    fn right_press(&self, cursor: mouse::Cursor, bounds: Rectangle) -> Option<canvas::Action<Message>> {
        let p = cursor.position_in(bounds)?;
        let menu = |menu| Some(canvas::Action::publish(Message::Sound(super::sound_ui::SoundMsg::Menu(Some((menu, cursor.position()?))))).and_capture());
        if let Some(lanes) = [false, true].into_iter().map(|m| self.lanes(m)).find(|l| l.lane_at(p.y).is_some()) {
            if p.x >= HEAD {
                return Some(canvas::Action::publish(lanes.right(p, bounds)?).and_capture());
            }
            return lanes.head_at(p).and_then(|param| menu(super::sound_ui::Menu::Scale(param)));
        }
        if p.x < HEAD && p.y < self.0.rows.overlay && !self.folded() && !self.signs().iter().any(|(_, r)| r.contains(p)) {
            return menu(super::sound_ui::Menu::Lane(self.1, self.2));
        }
        let item = self.item_at(p.x, bounds).filter(|_| self.1 == Track::Overlay && p.y < self.0.rows.overlay)?;
        Some(canvas::Action::publish(Message::Info(super::info::Of::Overlay(self.r(item)))).and_capture())
    }

    /// Its own automation lanes: its effects' under its Effects row, its
    /// place's (across, down, size, rotation) under its Motion row.
    fn lanes(&self, motion: bool) -> auto::Lanes<'_> {
        use super::automation_ui::{AutoOn, Param};
        let t = &self.0;
        let folded = match (self.1, motion) {
            (Track::Overlay, false) => t.folds.overlay_effects,
            (Track::Overlay, true) => t.folds.overlay_motion,
            (Track::Text, false) => t.folds.text_effects,
            (Track::Text, true) => t.folds.text_motion,
        };
        let all = t.track_auto(self.1).get(self.2).map_or(&[][..], Vec::as_slice);
        let params = all.iter().copied().filter(|p| matches!(p, Param::Place(_)) == motion).collect();
        let fixed_of = |it: &crate::overlay::Item| if motion { Vec::new() } else { super::automation_ui::fixed_of_item(it) };
        let owners: Vec<auto::Owner> = self.blocks().iter().map(|o| auto::Owner { on: AutoOn::Item(o.item.id), from: o.item.at, start: o.item.start, len: o.len(), speed: &crate::speed::NORMAL, clips: &o.item.automation, fixed: fixed_of(&o.item) }).collect();
        let fixed = super::automation_ui::fixed_rows(owners.iter().map(|o| &o.fixed[..]));
        let (name, row_top, row_h) = if motion { ("Motion", self.motion_top(), KEYS) } else { ("Effects", t.rows.overlay, EFFECTS) };
        auto::Lanes { t, params, name, row_top, row_h, top: row_top + row_h, folded, owners, fixed }
    }

    /// Where its Motion row starts: under its Effects row and lanes.
    fn motion_top(&self) -> f32 {
        self.0.rows.overlay + EFFECTS + self.lanes(false).height()
    }

    /// The row whose lanes a fold tag or a lane hit is in.
    fn fold_of(&self, motion: bool) -> FoldLane {
        match (self.1, motion) {
            (Track::Overlay, false) => FoldLane::OverlayEffects,
            (Track::Overlay, true) => FoldLane::OverlayMotion,
            (Track::Text, false) => FoldLane::TextEffects,
            (Track::Text, true) => FoldLane::TextMotion,
        }
    }

    /// What's under `p`, in the order a press tries things.
    fn hit(&self, p: Point, b: Rectangle) -> OverlayHit {
        // Folded, anywhere opens it; open, its name folds it.
        let (name, _) = self.name();
        if self.folded() || (self.top() && fold_tag(&self.tag_name(name), (self.0.rows.overlay - 4.0) / 2.0 + 2.0).contains(p)) {
            return OverlayHit::Fold;
        }
        if let Some((sign, _)) = self.signs().into_iter().find(|(_, r)| r.contains(p)) {
            return OverlayHit::Sign(sign);
        }
        // Its Effects and Motion rows' names, in the header column too.
        for motion in [false, true] {
            if !self.blocks().is_empty() && self.lanes(motion).on_tag(p) {
                return OverlayHit::LanesFold(motion);
            }
        }
        // The rest of the header column: nothing there.
        if p.x < HEAD {
            return OverlayHit::Nothing;
        }
        for motion in [false, true] {
            if let Some(h) = self.lanes(motion).hit(p, b) {
                return OverlayHit::Auto(motion, h);
            }
        }
        if let Some((item, effects, key, at)) = self.key_at(p, b) {
            return OverlayHit::Key { item, effects, key, at };
        }
        let rows = |y: f32| (self.0.rows.overlay..self.0.rows.overlay + EFFECTS).contains(&y) || (self.motion_top()..self.motion_top() + KEYS).contains(&y);
        if rows(p.y) {
            return OverlayHit::Seek;
        }
        if p.y >= self.0.rows.overlay {
            return OverlayHit::Nothing;
        }
        match self.item_at(p.x, b) {
            None => OverlayHit::Empty,
            Some(item) => match self.edge_at(item, p.x, b).filter(|_| self.0.picked.item() == Some(self.r(item))) {
                Some(start) => OverlayHit::Edge { item, start },
                None => OverlayHit::Item(item),
            },
        }
    }

    /// The keyframe mark under `p` in its row: the item, whether it's in
    /// the effects row, the keyframe and its edit time.
    fn key_at(&self, p: Point, b: Rectangle) -> Option<(usize, bool, usize, f64)> {
        let effects = (self.0.rows.overlay..self.0.rows.overlay + EFFECTS).contains(&p.y);
        if !effects && !(self.motion_top()..self.motion_top() + KEYS).contains(&p.y) {
            return None;
        }
        self.blocks().iter().enumerate().find_map(|(item, o)| {
            let times: Vec<f64> = if effects { marked(&o.item.effects).iter().map(|k| k.t).collect() } else { marked(&o.item.motion).iter().map(|k| k.t).collect() };
            times
                .into_iter()
                .enumerate()
                .filter(|&(_, t)| t >= o.item.start && t <= o.item.start + o.len())
                .map(|(key, t)| (key, o.item.at + t - o.item.start))
                .find(|&(_, t)| (self.0.x(t, b) - p.x).abs() <= PICK)
                .map(|(key, t)| (item, effects, key, t))
        })
    }
}

impl OverlayLane {
    /// Its name and colour.
    fn name(&self) -> (&'static str, iced::Color) {
        match self.1 {
            Track::Overlay => (self.1.name(), OVERLAY_COLOUR),
            Track::Text => (self.1.name(), TEXT_COLOUR),
        }
    }

    /// Its tag's words: «▸ Text (2)» folded (every lane's items), «▾ Text»
    /// open on the top lane, numbered when there are several («▾ Text 2»,
    /// «Text 1» under it).
    fn tag_name(&self, name: &str) -> String {
        let all = self.0.track_blocks(self.1).iter().map(Vec::len).sum::<usize>();
        // The user's name for it, else its track's (numbered of several).
        let label = match (self.head().name.as_deref(), self.count()) {
            (Some(own), _) => own.to_owned(),
            (None, 1) => name.to_owned(),
            (None, _) => format!("{name} {}", self.2 + 1),
        };
        match (self.folded(), self.top()) {
            (true, _) => format!("▸ {name} ({all})"),
            (false, true) => format!("▾ {label}{}", self.sync_mark()),
            (false, false) => format!("{label}{}", self.sync_mark()),
        }
    }

    /// «· sync» after the name while its sync lock is on (gap 99b), as a
    /// sound lane's.
    fn sync_mark(&self) -> &'static str {
        if self.head().sync { " · sync" } else { "" }
    }
}

/// The wheel anywhere on the timeline (its lanes, ruler, markers): the
/// app zooms, or with Shift pans (`TimelineWheel`). Shift is the app's to
/// know: a lane learned it from its own events and missed it when Shift
/// was pressed elsewhere, and the ruler and markers had no wheel at all
/// (user, 2026-11-05).
fn wheel(delta: &mouse::ScrollDelta, t: &Timeline, cursor: mouse::Cursor, bounds: Rectangle) -> Option<canvas::Action<Message>> {
    let p = cursor.position_in(bounds)?;
    let (dx, dy) = match *delta {
        mouse::ScrollDelta::Lines { x, y } => (x, y),
        mouse::ScrollDelta::Pixels { x, y } => (x / 40.0, y / 40.0),
    };
    if dx == 0.0 && dy == 0.0 {
        return None;
    }
    Some(canvas::Action::publish(Message::TimelineWheel(dx, dy, t.t(p.x, bounds))).and_capture())
}

impl OverlayLane {
    /// Its items as blocks: framed when selected (and by their group's
    /// colour), each with its picture and name where there's room.
    fn draw_items(&self, frame: &mut Frame, theme: &Theme, bounds: Rectangle, (top, h): (f32, f32), colour: iced::Color) {
        let t = &self.0;
    for (i, o) in self.blocks().iter().enumerate() {
        let (l, r) = (t.x(o.item.at, bounds) + GAP / 2.0, t.x(o.item.at + o.len(), bounds) - GAP / 2.0);
        if r < 0.0 || l > bounds.width {
            continue;
        }
        let selected = Some(self.r(i)) == t.picked.item();
        // A hidden lane's items faint: they aren't in the picture.
        let colour = if self.head().hidden { colour.scale_alpha(0.35) } else { colour };
        coloured_block(frame, (l, r), (top, h), colour, selected);
        video_frames(frame, o, (l, r), (top, h), bounds);
        belonging(frame, t, theme, (l, r), (top, h), (o.item.id, o.item.group));
        if selected {
            // A picture or text has no end of its own: footage both ways
            // but before its start.
            selected_block(frame, theme, (l, r), (top, h), (o.item.start > 1e-3, true));
        }
        // The picture, as tall as the lane at most and as wide as the
        // block allows (user, 2026-11-07: shown at any size), then its
        // name where there's room.
        let mut text_x = l + 9.0;
        if let Some(thumb) = &o.thumb {
            let w = ((h - 4.0) * thumb.aspect).min(r - l - 16.0);
            if w >= 12.0 {
                let th = w / thumb.aspect;
                frame.draw_image(Rectangle::new(Point::new(l + 8.0, top + (h - th) / 2.0), Size::new(w, th)), canvas::Image::new(thumb.image.clone()));
                text_x += w + 2.0;
            }
        }
        // A video's name on a dark tag over its frames, as a cut's (black
        // text didn't read on them).
        if !o.frames.is_empty() {
            let label = format!("{} · {}", o.label, seconds(o.len()));
            if r - l > label.chars().count() as f32 * 5.5 + 20.0 && h >= 16.0 {
                name_tag(frame, (l + 6.0, top + (h - 15.0) / 2.0), 15.0, &label, 11.0, 5.5);
            }
        } else if r - text_x > o.label.chars().count() as f32 * 6.0 + 12.0 {
            frame.fill_text(Text {
                content: o.label.clone(),
                position: Point::new(text_x, top + h / 2.0),
                color: iced::Color::BLACK,
                size: 11.0.into(),
                align_y: Vertical::Center,
                ..Default::default()
            });
        }
    }
    }
}

impl canvas::Program<Message> for OverlayLane {
    /// Its drag, and the drag epoch it began in (see `State::epoch`).
    type State = (OverlayDrag, u64);

    fn update(&self, state: &mut (OverlayDrag, u64), event: &iced::Event, bounds: Rectangle, cursor: mouse::Cursor) -> Option<canvas::Action<Message>> {
        use iced::Event::Mouse;
        let t = &self.0;
        if state.1 != t.drag_epoch {
            *state = (OverlayDrag::None, t.drag_epoch);
        }
        let drag = &mut state.0;
        match event {
            Mouse(mouse::Event::WheelScrolled { delta }) => wheel(delta, t, cursor, bounds),
            // A picture from the bin let go here, or a file from a file
            // manager dropped here: onto this lane at the pointer (gap 91).
            Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) if self.1 == Track::Overlay && t.carrying.is_some() => {
                let p = cursor.position_in(bounds).filter(|p| p.x >= HEAD)?;
                Some(canvas::Action::publish(Message::DropPicture(t.carrying.clone()?, self.2, t.t(p.x, bounds).max(0.0))).and_capture())
            }
            iced::Event::Window(iced::window::Event::FileDropped(path)) if self.1 == Track::Overlay && super::bin::kind_of(path) == Some(super::bin::Kind::Picture) => {
                let p = cursor.position_in(bounds).filter(|p| p.x >= HEAD)?;
                Some(canvas::Action::publish(Message::DropPicture(path.clone(), self.2, t.t(p.x, bounds).max(0.0))).and_capture())
            }
            Mouse(mouse::Event::ButtonPressed(mouse::Button::Right)) => self.right_press(cursor, bounds),
            Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => self.press(drag, cursor.position_in(bounds)?, bounds),
            Mouse(mouse::Event::CursorMoved { position }) => {
                let x = position.x - bounds.x;
                if let OverlayDrag::Move { lane, .. } = drag {
                    *lane = self.lane_at_y(position.y - bounds.y);
                }
                let message = match drag {
                    OverlayDrag::None => return None,
                    OverlayDrag::Move { item, x0, at, per_px, lane, aim, moved } => {
                        *moved |= (x - *x0).abs() > DRAG_FROM;
                        let (track, item) = (self.1, *item);
                        let at = *at + (x - *x0) as f64 * *per_px;
                        // Over another lane it stays put on its own, where
                        // the neighbours there would stop it (audit A4): it
                        // goes where the pointer is when let go.
                        *aim = at.max(0.0);
                        if *lane != self.2 {
                            return Some(canvas::Action::request_redraw().and_capture());
                        }
                        let len = self.blocks()[item].len();
                        snapped(t.snap(&[at, at + len], *per_px, |of| of == Of::Item(track, self.2, item)), |by| Message::OverlayMove(self.r(item), at + by))
                    }
                    OverlayDrag::Trim { item, start, x0, from, per_px } => {
                        let (track, item, start) = (self.1, *item, *start);
                        let own_t = *from + (x - *x0) as f64 * *per_px;
                        let o = &self.blocks()[item];
                        snapped(t.snap(&[o.item.at - o.item.start + own_t], *per_px, |of| of == Of::Item(track, self.2, item)), |by| Message::OverlayTrim(self.r(item), start, own_t + by))
                    }
                    OverlayDrag::Slip { item, x0, from, per_px } => Message::OverlaySlip(self.r(*item), slipped(*from, x - *x0, *per_px)),
                    OverlayDrag::Key { item, effects, key } => {
                        let o = &self.blocks()[*item];
                        let at = self.0.t(x, bounds).clamp(o.item.at, o.item.at + o.len());
                        Message::OverlayKeyMove(self.r(*item), *effects, *key, o.item.local(at))
                    }
                    OverlayDrag::Auto(motion, d) => {
                        let message = self.lanes(*motion).drag(d, Point::new(x, position.y - bounds.y), bounds, t.held);
                        return Some(message.map_or_else(canvas::Action::request_redraw, canvas::Action::publish).and_capture());
                    }
                };
                Some(canvas::Action::publish(message).and_capture())
            }
            Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => match std::mem::take(drag) {
                OverlayDrag::None => None,
                OverlayDrag::Auto(motion, d) => Some(self.lanes(motion).release(d, bounds).map_or_else(canvas::Action::request_redraw, canvas::Action::publish).and_capture()),
                // Let go over another lane: it lands there, where it fits.
                OverlayDrag::Move { item, lane, aim, .. } if lane != self.2 => Some(canvas::Action::publish(Message::OverlayToLane(self.r(item), aim, lane)).and_capture()),
                // A click, no drag: of the clips selected, it alone stays.
                OverlayDrag::Move { item, moved: false, .. } => Some(canvas::Action::publish(Message::SelectOne(self.blocks().get(item)?.item.id)).and_capture()),
                _ => Some(canvas::Action::publish(Message::ScrubDone).and_capture()),
            },
            _ => None,
        }
    }

    fn draw(&self, (drag, _): &(OverlayDrag, u64), renderer: &Renderer, theme: &Theme, bounds: Rectangle, cursor: mouse::Cursor) -> Vec<Geometry> {
        let t = &self.0;
        let palette = theme.extended_palette();
        let mut frame = Frame::new(renderer, bounds.size());
        let (name, colour) = self.name();
        if self.folded() {
            // Folded: where its items are, thin, and its name to open it.
            let mid = FOLDED / 2.0;
            folded_strips(&mut frame, t, bounds, mid, t.track_blocks(self.1).iter().flatten().map(|o| (o.item.at, o.len())), colour);
            let at = t.x(t.position, bounds);
            frame.fill(&Path::rectangle(Point::new(at - 1.0, 0.0), Size::new(2.0, FOLDED)), palette.primary.strong.color);
            draw_head_ground(&mut frame, theme, FOLDED);
            head_cell(&mut frame, 0.0, FOLDED, colour);
            lane_tag(&mut frame, &self.tag_name(name), colour, mid);
            return vec![frame.into_geometry()];
        }
        let (top, h) = (2.0, self.0.rows.overlay - 4.0);
        lane_ground(&mut frame, t, bounds, (top, h), t.duration, 4.0, palette.background.weak.color.scale_alpha(0.5));
        self.draw_items(&mut frame, theme, bounds, (top, h), colour);
        if at_film_end(t.video, self.blocks().iter().map(|o| o.item.at + o.len())) {
            frame.fill(&Path::rectangle(Point::new(t.x(t.video, bounds) - 1.0, top), Size::new(2.0, h)), palette.danger.base.color);
        }
        if !self.blocks().is_empty() {
            draw_rows(&mut frame, theme, t, bounds, self.0.rows.overlay, Some(self.motion_top()));
            for motion in [false, true] {
                self.lanes(motion).draw(&mut frame, theme, bounds, match drag {
                    OverlayDrag::Auto(m, d) if *m == motion => Some(d),
                    _ => None,
                });
            }
            let inside = |o: &OverlayBlock, k: f64| k >= o.item.start && k <= o.item.start + o.len();
            for o in self.blocks() {
                for k in marked(&o.item.effects).iter().map(|k| k.t).filter(|&k| inside(o, k)) {
                    effect_mark(&mut frame, t.x(o.item.at + k - o.item.start, bounds), self.0.rows.overlay + EFFECTS / 2.0);
                }
                for (k, ease) in marked(&o.item.motion).iter().map(|k| (k.t, k.ease)).filter(|&(k, _)| inside(o, k)) {
                    let mark = key_mark(t.x(o.item.at + k - o.item.start, bounds), self.motion_top() + KEYS / 2.0, ease);
                    frame.fill(&mark, colour);
                    frame.stroke(&mark, Stroke::default().with_width(1.5).with_color(palette.background.base.color));
                }
            }
        }
        let at = t.x(t.position, bounds);
        frame.fill(&Path::rectangle(Point::new(at - 1.0, 0.0), Size::new(2.0, self.height())), palette.primary.strong.color);
        draw_head_ground(&mut frame, theme, self.height());
        head_cell(&mut frame, 0.0, self.height(), colour);
        lane_tag(&mut frame, &self.tag_name(name), colour, top + h / 2.0);
        // The lane new things go on, of several: a bar at its head's edge.
        if self.count() > 1 && super::overlay_ui::active_lane(&self.0.active_lanes, self.1, self.count()) == self.2 {
            frame.fill(&Path::rectangle(Point::new(0.0, 0.0), Size::new(3.0, self.height())), colour);
        }
        self.draw_signs(&mut frame, theme);
        if !self.blocks().is_empty() {
            let (effects, motion) = (self.lanes(false), self.lanes(true));
            head_rows(&mut frame, theme, (self.0.rows.overlay, &effects.tag()), Some((self.motion_top(), &motion.tag())));
            effects.draw_heads(&mut frame, theme);
            motion.draw_heads(&mut frame, theme);
        }
        // What the drag has done so far, by the pointer.
        let said = match *drag {
            OverlayDrag::Trim { item, start, from, .. } => self.blocks().get(item).map(|o| {
                let edge = if start { o.item.start } else { o.item.start + o.len() };
                format!("{} · {}", signed(edge - from), seconds(o.len()))
            }),
            OverlayDrag::Move { lane, .. } if lane != self.2 => Some(format!("→ {}", OverlayLane(self.0.clone(), self.1, lane).tag_name(self.name().0).trim_start_matches("▾ "))),
            OverlayDrag::Move { item, at, .. } => self.blocks().get(item).map(|o| format!("{} · at {}", signed(o.item.at - at), dailix_sheet::clock(o.item.at, 1))),
            OverlayDrag::Slip { item, from, .. } => self.blocks().get(item).map(|o| format!("{} · shows {}–{}", signed(o.item.start - from), dailix_sheet::clock(o.item.start, 1), dailix_sheet::clock(o.item.end, 1))),
            _ => None,
        };
        // Over another lane the pointer is outside this one: said at the
        // lane's edge it left by.
        let p = cursor.position().map(|p| Point::new(p.x - bounds.x, (p.y - bounds.y).clamp(8.0, bounds.height - 8.0)));
        if let (Some(p), Some(said)) = (p, said) {
            readout(&mut frame, bounds, p, &said);
        }
        draw_snap_line(&mut frame, t, bounds, bounds.height);
        vec![frame.into_geometry()]
    }

    fn mouse_interaction(&self, (drag, _): &(OverlayDrag, u64), bounds: Rectangle, cursor: mouse::Cursor) -> mouse::Interaction {
        match drag {
            OverlayDrag::Trim { .. } => mouse::Interaction::ResizingHorizontally,
            OverlayDrag::Move { .. } | OverlayDrag::Key { .. } | OverlayDrag::Auto(..) | OverlayDrag::Slip { .. } => mouse::Interaction::Grabbing,
            OverlayDrag::None => cursor.position_in(bounds).map_or_else(mouse::Interaction::default, |p| self.hit(p, bounds).pointer()),
        }
    }
}

struct Pictures(Arc<Timeline>);

impl canvas::Program<Message> for Pictures {
    type State = ();

    fn draw(&self, _: &(), renderer: &Renderer, theme: &Theme, bounds: Rectangle, _: mouse::Cursor) -> Vec<Geometry> {
        let palette = theme.extended_palette();
        let mut frame = Frame::new(renderer, bounds.size());
        for (i, c) in self.0.blocks.iter().enumerate() {
            let (l, r) = self.0.block_x(c, bounds);
            let block = Path::rounded_rectangle(Point::new(l, 0.0), Size::new((r - l).max(1.0), self.0.rows.cuts), 4.0.into());
            frame.fill(&block, if Some(i) == self.0.picked.cut() { palette.primary.weak.color } else { palette.background.strong.color });
            // Thumbnails side by side, each showing the moment at its middle.
            let (th, inset) = (self.0.rows.cuts - 4.0, 2.0);
            let tw = th * thumbs::SIZE.0 as f32 / thumbs::SIZE.1 as f32;
            if c.thumbs.is_empty() || r - l <= 2.0 * inset {
                continue;
            }
            // Within the widget too: iced clips a canvas's shapes to it but
            // not its images, and zoomed in the tiles at the ends ran on into
            // the window's margins.
            let (cl, cr) = ((l + inset).max(0.0), (r - inset).min(bounds.width));
            if cr <= cl {
                continue;
            }
            let clip = Rectangle::new(Point::new(cl, inset), Size::new(cr - cl, th));
            let per_px = c.len() / (r - l) as f64;
            frame.with_clip(clip, |f| {
                // From the first tile in sight: zoomed in, a block can be
                // far wider than the widget.
                let mut x = l + inset + ((-(l + inset)) / tw).floor().max(0.0) * tw;
                while x < clip.x + clip.width {
                    let t = c.clip(c.from + (x + tw / 2.0 - l) as f64 * per_px);
                    if let Some(h) = c.thumb_at(t) {
                        f.draw_image(Rectangle::new(Point::new(x, inset), Size::new(tw, th)), canvas::Image::new(h.clone()));
                    }
                    x += tw;
                }
            });
        }
        vec![frame.into_geometry()]
    }
}

/// Where a slipped video's own time starts, dragged `by_px` from `from`:
/// dragged right, the footage moves right with the pointer, so what shows
/// starts earlier (as in other editors); never before its file's start.
fn slipped(from: f64, by_px: f32, per_px: f64) -> f64 {
    (from - by_px as f64 * per_px).max(0.0)
}

/// A video overlay's frames along its block (gap 4), each tile showing
/// the moment at its middle, as a cut's; within the widget (iced doesn't
/// clip a canvas's images).
fn video_frames(frame: &mut Frame, o: &OverlayBlock, (l, r): (f32, f32), (top, h): (f32, f32), bounds: Rectangle) {
    let inset = 2.0;
    let th = h - 2.0 * inset;
    let tw = th * thumbs::SIZE.0 as f32 / thumbs::SIZE.1 as f32;
    let (cl, cr) = ((l + inset).max(0.0), (r - inset).min(bounds.width));
    if o.frames.is_empty() || cr <= cl || th < 4.0 {
        return;
    }
    let per_px = o.len() / (r - l) as f64;
    let near = |t: f64| {
        let i = o.frames.partition_point(|(at, _)| *at < t);
        let before = i.checked_sub(1).map(|j| &o.frames[j]);
        match (before, o.frames.get(i)) {
            (Some(a), Some(b)) => Some(if t - a.0 < b.0 - t { &a.1 } else { &b.1 }),
            (a, b) => a.or(b).map(|x| &x.1),
        }
    };
    frame.with_clip(Rectangle::new(Point::new(cl, top + inset), Size::new(cr - cl, th)), |f| {
        let mut x = l + inset + ((-(l + inset)) / tw).floor().max(0.0) * tw;
        while x < cr {
            if let Some(handle) = near(o.item.start + (x + tw / 2.0 - l) as f64 * per_px) {
                f.draw_image(Rectangle::new(Point::new(x, top + inset), Size::new(tw, th)), canvas::Image::new(handle.clone()));
            }
            x += tw;
        }
    });
}

/// A lane's name, pinned at the timeline's left edge over whatever is there,
/// on a dark tag with a dot of the lane's colour: the name says what the
/// lane is, the colour only helps (never colour alone).
fn lane_tag(frame: &mut Frame, name: &str, colour: iced::Color, mid: f32) {
    let (x, h) = (PICK + 2.0, 15.0);
    let w = name.chars().count() as f32 * 6.0 + 22.0;
    frame.fill(&Path::rounded_rectangle(Point::new(x, mid - h / 2.0), Size::new(w, h), 3.0.into()), iced::Color::from_rgba(0.0, 0.0, 0.0, 0.7));
    frame.fill(&Path::circle(Point::new(x + 8.0, mid), 3.5), colour);
    frame.fill_text(Text {
        content: name.to_owned(),
        position: Point::new(x + 15.0, mid),
        color: iced::Color::WHITE,
        size: 10.5.into(),
        align_y: Vertical::Center,
        ..Default::default()
    });
}

/// A signed change of time: «+0:01.2», «−0:00.4».
fn signed(d: f64) -> String {
    format!("{}{}", if d < -0.05 { '−' } else { '+' }, dailix_sheet::clock(d.abs(), 1))
}

/// A length: «4.3 s», or «1:02.5» from a minute.
fn seconds(s: f64) -> String {
    if s < 60.0 { format!("{s:.1} s") } else { dailix_sheet::clock(s, 1) }
}

/// `said` on a dark tag beside the pointer `p`, kept inside `b`: what a
/// drag has done so far (pack 1).
fn readout(frame: &mut Frame, b: Rectangle, p: Point, said: &str) {
    let w = said.chars().count() as f32 * 6.6 + 12.0;
    let x = (p.x + 14.0).min(b.width - w - 2.0).max(2.0);
    let y = (p.y - 26.0).max(2.0);
    frame.fill(&Path::rounded_rectangle(Point::new(x, y), Size::new(w, 18.0), 4.0.into()), iced::Color::from_rgba(0.0, 0.0, 0.0, 0.8));
    frame.fill_text(Text { content: said.to_owned(), position: Point::new(x + 6.0, y + 9.0), color: iced::Color::WHITE, size: 12.0.into(), font: iced::Font::MONOSPACE, align_y: Vertical::Center, ..Default::default() });
}

/// A lane's ground under its blocks, from the edit's start to `end`
/// (edit time).
fn lane_ground(frame: &mut Frame, t: &Timeline, b: Rectangle, (top, h): (f32, f32), end: f64, radius: f32, colour: iced::Color) {
    let x0 = t.x(0.0, b);
    frame.fill(&Path::rounded_rectangle(Point::new(x0, top), Size::new((t.x(end, b) - x0).max(0.0), h), radius.into()), colour);
}

/// A folded lane: where its blocks are (`spans`: edit time, length), thin
/// strips about `mid`.
fn folded_strips(frame: &mut Frame, t: &Timeline, b: Rectangle, mid: f32, spans: impl IntoIterator<Item = (f64, f64)>, colour: iced::Color) {
    for (from, len) in spans {
        let (l, r) = (t.x(from, b), t.x(from + len, b));
        frame.fill(&Path::rounded_rectangle(Point::new(l, mid - 3.0), Size::new((r - l).max(2.0), 6.0), 2.0.into()), colour.scale_alpha(0.7));
    }
}

/// A block of a coloured lane (a sound clip, a text or picture): full
/// colour when selected.
fn coloured_block(frame: &mut Frame, (l, r): (f32, f32), (top, h): (f32, f32), colour: iced::Color, selected: bool) {
    frame.fill(&block_path((l, r), top, h), if selected { colour } else { colour.scale_alpha(0.55) });
}

/// A clip's marks of belonging (gap 8): its group's colour as a frame
/// round it and a band along its lane's top over it (a group's clips side
/// by side make one band), and the selection's frame when it's selected
/// beside the first.
fn belonging(frame: &mut Frame, t: &Timeline, theme: &Theme, (l, r): (f32, f32), (top, h): (f32, f32), (id, group): (crate::project::Id, Option<crate::project::Id>)) {
    if let Some(&(_, colour)) = group.and_then(|g| t.groups.iter().find(|(id, _)| *id == g)) {
        frame.stroke(&block_path((l, r), top, h), Stroke::default().with_width(3.0).with_color(colour));
        frame.fill(&Path::rectangle(Point::new(l - GAP / 2.0, top), Size::new(r - l + GAP, 5.0)), colour);
    }
    if t.also.contains(&id) {
        selection_frame(frame, &block_path((l, r), top, h), theme);
    }
}

fn block_path((l, r): (f32, f32), top: f32, h: f32) -> Path {
    Path::rounded_rectangle(Point::new(l, top), Size::new((r - l).max(1.0), h), 4.0.into())
}

/// The selected block's frame and trim handles, on any lane.
fn selected_block(frame: &mut Frame, theme: &Theme, (l, r): (f32, f32), (top, h): (f32, f32), more: (bool, bool)) {
    selection_frame(frame, &block_path((l, r), top, h), theme);
    trim_handles(frame, (l, r), top, h, more);
}

/// Where two blocks overlap (`l`..`r`): shaded, and with `cross` an X
/// across it, as editors draw a crossfade.
fn crossfade(frame: &mut Frame, (l, r): (f32, f32), (top, h): (f32, f32), cross: bool) {
    frame.fill(&Path::rectangle(Point::new(l, top), Size::new(r - l, h)), iced::Color::from_rgba(0.0, 0.0, 0.0, 0.35));
    if cross {
        let x = Path::new(|p| {
            p.move_to(Point::new(l, top + h));
            p.line_to(Point::new(r, top));
            p.move_to(Point::new(l, top));
            p.line_to(Point::new(r, top + h));
        });
        frame.stroke(&x, Stroke::default().with_width(1.5).with_color(iced::Color::from_rgba(1.0, 1.0, 1.0, 0.85)));
    }
}

impl Timeline {
    /// The transitions lane's zones, left to right edges in pixels: each
    /// join's overlap and the edge looks on either side of a join (`side`
    /// as `Hit::Zone`), with the cut it's on.
    fn zones(&self, b: Rectangle) -> Vec<(usize, usize, Option<End>, f32, f32)> {
        let n = self.blocks.len();
        let mut zones = Vec::new();
        for (i, c) in self.blocks.iter().enumerate() {
            let (from, end) = (c.from, c.from + c.len());
            if i > 0 && c.cut.crossfade > 0.0 {
                zones.push((i, i, None, self.x(from, b), self.x(from + c.cut.crossfade, b)));
            }
            if let Some(e) = c.cut.edge_in.as_ref().filter(|_| i > 0) {
                zones.push((i, i, Some(End::In), self.x(from, b), self.x(from + e.seconds.min(c.len()), b)));
            }
            if let Some(e) = c.cut.edge_out.as_ref().filter(|_| i + 1 < n) {
                zones.push((i + 1, i, Some(End::Out), self.x(end - e.seconds.min(c.len()), b), self.x(end, b)));
            }
        }
        zones
    }

    /// The stingers on the lane (gap 25d), each on the join before cut
    /// `i`: its left and right edges and its cut point (the join itself),
    /// in pixels, and its name (its file's).
    fn stinger_zones(&self, b: Rectangle) -> Vec<(usize, f32, f32, f32, String, bool)> {
        self.blocks
            .iter()
            .enumerate()
            .filter_map(|(i, c)| {
                let s = c.cut.stinger.as_ref().filter(|_| i > 0)?;
                let (from, to) = s.span(c.from);
                let name = s.file.file_stem().map_or_else(String::new, |n| n.to_string_lossy().into_owned());
                // Whether it still fits the cuts beside its join (the user,
                // 2026-11-27: one cut shorter after it was put on lay over
                // three joins, as if put on all of them).
                let fits = crate::stinger::fits(self.blocks[i - 1].len(), c.len(), s.cut_at, s.len()).is_ok();
                Some((i, self.x(from, b), self.x(to, b), self.x(c.from, b), name, fits))
            })
            .collect()
    }

    /// What a press at `x` on the transitions lane meets: the edge that
    /// sets a zone's length (an overlap's start, an edge look's inner
    /// side), the zone, a stinger (its join picked), or empty lane.
    fn zone_hit(&self, x: f32, b: Rectangle) -> Hit {
        let zones = self.zones(b);
        let grip = |at: f32| (x - at).abs() <= 5.0;
        for &(_, cut, side, l, r) in &zones {
            if grip(if side == Some(End::In) { r } else { l }) {
                return Hit::ZoneEdge { cut, side };
            }
        }
        if let Some(&(join, _, side, ..)) = zones.iter().find(|z| x >= z.3 && x <= z.4) {
            return Hit::Zone { join, side };
        }
        self.stinger_zones(b).iter().find(|z| x >= z.1 && x <= z.2).map_or(Hit::ZoneDraw, |z| Hit::Zone { join: z.0, side: None })
    }

    /// The lane's name: «▾ Transitions» open, «▸ Transitions (3)» folded.
    fn trans_tag(&self) -> String {
        let n = self.zones(Rectangle::default()).len() + self.stinger_zones(Rectangle::default()).len();
        if self.folds.transitions { format!("▸ Transitions ({n})") } else { "▾ Transitions".to_owned() }
    }

    /// The zones on the lane, the join picked framed, and a rectangle
    /// being drawn.
    fn draw_zones(&self, frame: &mut Frame, theme: &Theme, b: Rectangle, drag: &Drag) {
        let (top, h) = (self.rows.trans_top + 2.0, self.rows.trans - 4.0);
        self.draw_stingers(frame, theme, b, (top, h));
        for (join, cut, side, l, r) in self.zones(b) {
            let shape = Path::rectangle(Point::new(l, top), Size::new(r - l, h));
            frame.fill(&shape, TRANSITION.scale_alpha(if side.is_none() { 0.55 } else { 0.3 }));
            frame.stroke(&shape, Stroke::default().with_width(1.0).with_color(TRANSITION));
            let picked = match side {
                None => self.picked.join() == Some(join),
                Some(end) => self.picked.edge() == Some((cut, end)),
            };
            if picked {
                selection_frame(frame, &block_path((l, r), top, h), theme);
            }
            // Its look's name, where it fits and the lane's open.
            let c = &self.blocks[cut].cut;
            let look = match side {
                None => c.transition.map_or("Dissolve", |l| l.name()),
                Some(End::In) => c.edge_in.as_ref().map_or("", |e| e.look.name()),
                Some(End::Out) => c.edge_out.as_ref().map_or("", |e| e.look.name()),
            };
            if !self.folds.transitions && r - l > look.chars().count() as f32 * 6.0 + 8.0 {
                frame.fill_text(Text { content: look.to_owned(), position: Point::new(l + 4.0, top + h / 2.0), color: iced::Color::WHITE, size: 11.0.into(), align_y: Vertical::Center, ..Default::default() });
            }
        }
        if let Drag::Zone { x0, x1 } = *drag {
            let shape = Path::rectangle(Point::new(x0.min(x1), top), Size::new((x1 - x0).abs(), h));
            frame.stroke(&shape, Stroke::default().with_width(1.5).with_color(TRANSITION));
        }
    }
}

impl Timeline {
    /// The stingers on the lane: a striped zone over its span, its cut
    /// point a bright line (where the edit switches under it), its name
    /// where it fits; framed when its join is picked.
    fn draw_stingers(&self, frame: &mut Frame, theme: &Theme, b: Rectangle, (top, h): (f32, f32)) {
        for (join, l, r, at, name, fits) in self.stinger_zones(b) {
            // One that no longer fits in red, said so: it runs over the
            // joins beside it.
            let ink = if fits { TRANSITION } else { NO_FIT };
            let shape = Path::rectangle(Point::new(l, top), Size::new(r - l, h));
            frame.fill(&shape, ink.scale_alpha(0.25));
            // Stripes, so it reads as a clip laid over, not an overlap.
            frame.with_clip(Rectangle::new(Point::new(l, top), Size::new((r - l).max(1.0), h)), |f| {
                let mut x = l - h;
                while x < r {
                    f.stroke(&Path::line(Point::new(x, top + h), Point::new(x + h, top)), Stroke::default().with_width(1.0).with_color(ink.scale_alpha(0.45)));
                    x += 6.0;
                }
            });
            frame.stroke(&shape, Stroke::default().with_width(1.0).with_color(ink));
            frame.fill(&Path::rectangle(Point::new(at - 1.0, top), Size::new(2.0, h)), iced::Color::WHITE);
            if self.picked.join() == Some(join) {
                selection_frame(frame, &block_path((l, r), top, h), theme);
            }
            let label = if fits { format!("✦ {name}") } else { format!("⚠ {name} — doesn't fit") };
            if !self.folds.transitions && at - l > label.chars().count() as f32 * 6.0 + 8.0 {
                name_tag(frame, (l + 3.0, top + (h - 15.0) / 2.0), 15.0, &label, 11.0, 5.5);
            }
        }
    }
}

/// Transitions' colour (`TRANSITIONS.md`: their zones orange).
pub(super) const TRANSITION: iced::Color = iced::Color::from_rgb(1.0, 0.6, 0.15);
/// A stinger that no longer fits its join's cuts.
const NO_FIT: iced::Color = iced::Color::from_rgb(1.0, 0.3, 0.3);

/// An edge look (gap 25b) from the cut's edge at `edge` to `inner`: a
/// wedge as high as the lane at the edge, none inside, as a fade reads.
fn edge_wedge(frame: &mut Frame, edge: f32, inner: f32, h: f32) {
    let wedge = Path::new(|p| {
        p.move_to(Point::new(edge, 0.0));
        p.line_to(Point::new(edge, h));
        p.line_to(Point::new(inner, h));
        p.close();
    });
    frame.fill(&wedge, TRANSITION.scale_alpha(0.4));
    let slope = Path::line(Point::new(edge, 0.0), Point::new(inner, h));
    frame.stroke(&slope, Stroke::default().with_width(1.5).with_color(iced::Color::from_rgba(1.0, 0.7, 0.3, 0.9)));
}

/// An effect keyframe: a small square at (`x`, `mid`).
fn effect_mark(frame: &mut Frame, x: f32, mid: f32) {
    let mark = Path::rectangle(Point::new(x - 3.5, mid - 3.5), Size::new(7.0, 7.0));
    frame.fill(&mark, EFFECT_MARK);
    frame.stroke(&mark, Stroke::default().with_width(1.0).with_color(iced::Color::from_rgba(0.0, 0.0, 0.0, 0.7)));
}

/// A block's name on a dark tag from (`x`, `top`), `h` high, so it reads
/// over a picture or a waveform; `size` the text's, `per_char` about how
/// wide a character is.
fn name_tag(frame: &mut Frame, (x, top): (f32, f32), h: f32, name: &str, size: f32, per_char: f32) {
    frame.fill(&Path::rounded_rectangle(Point::new(x, top), Size::new(name.chars().count() as f32 * per_char + 8.0, h), 3.0.into()), iced::Color::from_rgba(0.0, 0.0, 0.0, 0.6));
    frame.fill_text(Text {
        content: name.to_owned(),
        position: Point::new(x + 4.0, top + h / 2.0),
        color: iced::Color::WHITE,
        size: size.into(),
        align_y: Vertical::Center,
        ..Default::default()
    });
}

/// The selected clip's frame: thick in the accent colour, over a dark
/// line so it stands off any picture or waveform (gap 7; WCAG 1.4.11's
/// 3:1 against both). It was 2 px and easy to miss.
fn selection_frame(frame: &mut Frame, block: &Path, theme: &Theme) {
    frame.stroke(block, Stroke::default().with_width(5.0).with_color(iced::Color::from_rgba(0.0, 0.0, 0.0, 0.7)));
    frame.stroke(block, Stroke::default().with_width(3.0).with_color(theme.extended_palette().primary.strong.color));
}

/// Trim handles at a selected clip's ends (`l`, `r`), only there, so a stray
/// drag on another clip moves it rather than trims it (iMovie, InShot).
/// Yellow where there's footage beyond that edge (`more`: in, out), red at
/// the file's end (FCP), each on a dark edge to show on any picture.
fn trim_handles(frame: &mut Frame, (l, r): (f32, f32), top: f32, h: f32, more: (bool, bool)) {
    const MORE: iced::Color = iced::Color::from_rgb(0.98, 0.80, 0.18);
    const END: iced::Color = iced::Color::from_rgb(0.92, 0.30, 0.30);
    for (x, more) in [(l + 5.0, more.0), (r - 5.0, more.1)] {
        frame.fill(&Path::rounded_rectangle(Point::new(x - 3.0, top + 5.0), Size::new(6.0, h - 10.0), 3.0.into()), iced::Color::from_rgba(0.0, 0.0, 0.0, 0.6));
        frame.fill(&Path::rounded_rectangle(Point::new(x - 2.0, top + 6.0), Size::new(4.0, h - 12.0), 2.0.into()), if more { MORE } else { END });
    }
}

/// Whether `x` takes the in edge (`Some(true)`) or out edge of a block
/// drawn from `l` to `r`, or its body (`None`): `EDGE` inside each end,
/// and anything outside that reaches it.
/// A block narrower than three edges is split in thirds, so its middle
/// still moves it; it used to be all edge, and couldn't be moved.
fn edge_of(l: f32, r: f32, x: f32) -> Option<bool> {
    let reach = if r - l < 3.0 * EDGE { (r - l) / 3.0 } else { EDGE };
    if x - l <= reach {
        Some(true)
    } else if r - x <= reach {
        Some(false)
    } else {
        None
    }
}

/// A volume line on `lane` through `line` (x, dB, left to right, bent
/// stretches in steps) with its `points` as dots (x, dB; NaN x for one not
/// shown), the `selected` one labelled with its level.
fn draw_line(frame: &mut Frame, b: Rectangle, lane: Lane, colour: iced::Color, line: &[(f32, f64)], points: &[(f32, f64)], selected: Option<usize>) {
    let y = |db| Timeline::volume_y(lane, db);
    let line = Path::new(|p| {
        let mut at = line.iter().map(|&(x, db)| Point::new(x, y(db)));
        if let Some(first) = at.next() {
            p.move_to(first);
        }
        at.for_each(|q| p.line_to(q));
    });
    frame.stroke(&line, Stroke::default().with_width(1.5).with_color(colour));
    for (i, &(x, db)) in points.iter().enumerate() {
        if x.is_nan() {
            continue;
        }
        let at = Point::new(x, y(db));
        let chosen = Some(i) == selected;
        let dot = Path::circle(at, if chosen { POINT + 1.0 } else { POINT });
        frame.fill(&dot, if chosen { iced::Color::WHITE } else { colour });
        frame.stroke(&dot, Stroke::default().with_width(1.0).with_color(iced::Color::from_rgba(0.0, 0.0, 0.0, 0.6)));
        if chosen {
            let label = if db <= VOLUME_BOTTOM { "off".to_owned() } else { format!("{db:+.1} dB") };
            let (w, h) = (label.len() as f32 * 6.0 + 8.0, 14.0);
            let left = if at.x + 8.0 + w > b.width { at.x - 8.0 - w } else { at.x + 8.0 };
            let top = (at.y - h / 2.0).clamp(lane.0 - 4.0, lane.0 + lane.1 + 4.0 - h);
            frame.fill(&Path::rounded_rectangle(Point::new(left, top), Size::new(w, h), 3.0.into()), iced::Color::from_rgba(0.0, 0.0, 0.0, 0.7));
            frame.fill_text(Text {
                content: label,
                position: Point::new(left + 4.0, top + h / 2.0),
                color: iced::Color::WHITE,
                size: 11.0.into(),
                align_y: Vertical::Center,
                ..Default::default()
            });
        }
    }
}

/// The two keyframe rows under a track from `top`: faint bands over the
/// edit's length (`t`), like the lanes, not the widget's whole width;
/// effects above, `keys` (view or motion) below.
fn draw_rows(frame: &mut Frame, theme: &Theme, t: &Timeline, b: Rectangle, top: f32, keys: Option<f32>) {
    let palette = theme.extended_palette();
    let (l, r) = (t.x(0.0, b).max(0.0), t.x(t.duration, b).min(b.width));
    let rows = [Some((top, EFFECTS)), keys.map(|k| (k, KEYS))];
    for (y, h) in rows.into_iter().flatten() {
        frame.fill(&Path::rectangle(Point::new(l, y + 1.0), Size::new((r - l).max(0.0), h - 2.0)), palette.background.weak.color.scale_alpha(0.25));
    }
}

/// The header column's ground, over whatever lies under it as the lanes
/// scroll: the canvas's full height, a rule at its right.
fn draw_head_ground(frame: &mut Frame, theme: &Theme, h: f32) {
    let palette = theme.extended_palette();
    frame.fill(&Path::rectangle(Point::ORIGIN, Size::new(HEAD, h)), palette.background.base.color);
    frame.fill(&Path::rectangle(Point::new(HEAD - 1.0, 0.0), Size::new(1.0, h)), palette.background.strong.color);
}

/// A lane's cell in the header column, `top` to `top + h`: a light ground
/// in the lane's colour and a rule under it, so each lane's header reads
/// as its own (user, 2026-11-04).
fn head_cell(frame: &mut Frame, top: f32, h: f32, colour: iced::Color) {
    frame.fill(&Path::rectangle(Point::new(0.0, top + 1.0), Size::new(HEAD - 1.0, (h - 2.0).max(0.0))), colour.scale_alpha(0.13));
    frame.fill(&Path::rectangle(Point::new(0.0, top + h - 1.0), Size::new(HEAD - 1.0, 1.0)), iced::Color::from_rgba(1.0, 1.0, 1.0, 0.12));
}

/// The keyframe rows' names (`draw_rows`'s), in the header column: the
/// effects row's (`effects`) at `top`, the keys' row at its own top.
fn head_rows(frame: &mut Frame, theme: &Theme, (top, effects): (f32, &str), keys: Option<(f32, &str)>) {
    let ink = theme.extended_palette().background.base.text.scale_alpha(0.45);
    for (y, h, name) in [Some((top, EFFECTS, effects)), keys.map(|(k, name)| (k, KEYS, name))].into_iter().flatten() {
        frame.fill_text(Text { content: name.to_owned(), position: Point::new(PICK + 14.0, y + h / 2.0), color: ink, size: 10.0.into(), align_y: Vertical::Center, ..Default::default() });
    }
}

/// Where a lane's name sits in the header: the middle of a short lane; in
/// a tall one a little up, its level under it.
fn tag_mid(top: f32, h: f32) -> f32 {
    if h >= 34.0 { top + h / 2.0 - 6.0 } else { top + h / 2.0 }
}

/// A lane's own level under its name in the header, when it isn't 0 dB
/// and the lane has room: so a clip reading «0 dB» on a lane at −6 dB
/// isn't a puzzle (the user, 2026-11-02).
fn head_level(frame: &mut Frame, top: f32, h: f32, db: f64) {
    if h < 34.0 || db.abs() < 0.05 {
        return;
    }
    let label = if db <= crate::project::OFF_DB { "lane off".to_owned() } else { format!("lane {db:+.1} dB").replace('-', "−") };
    let colour = if db < 0.0 { iced::Color::from_rgb(0.98, 0.80, 0.18) } else { iced::Color::from_rgb(1.0, 0.55, 0.3) };
    frame.fill_text(Text { content: label, position: Point::new(PICK + 4.0, tag_mid(top, h) + 15.0), color: colour, size: 10.0.into(), align_y: Vertical::Center, ..Default::default() });
}

/// A keyframe mark at (`x`, `y`) shaped by its ease: smooth a diamond,
/// linear a circle, hold a square.
fn key_mark(x: f32, y: f32, ease: Ease) -> Path {
    match ease {
        Ease::Smooth => Path::new(|p| {
            p.move_to(Point::new(x, y - DIAMOND));
            p.line_to(Point::new(x + DIAMOND, y));
            p.line_to(Point::new(x, y + DIAMOND));
            p.line_to(Point::new(x - DIAMOND, y));
            p.close();
        }),
        Ease::Linear => Path::circle(Point::new(x, y), DIAMOND * 0.8),
        Ease::Hold => Path::rectangle(Point::new(x - DIAMOND * 0.7, y - DIAMOND * 0.7), Size::new(DIAMOND * 1.4, DIAMOND * 1.4)),
    }
}

struct Marks(Arc<Timeline>);

impl std::ops::Deref for Marks {
    type Target = Timeline;

    fn deref(&self) -> &Timeline {
        &self.0
    }
}

impl Timeline {
    /// A right-click: on a cut, a sound or a sound clip, its menu where
    /// the pointer is (Info is in it); on a sound lane's empty stretch,
    /// the track's menu.
    fn right_press(&self, bounds: Rectangle, cursor: mouse::Cursor) -> Option<canvas::Action<Message>> {
        use super::sound_ui::{Menu, SoundMsg};
        let p = cursor.position_in(bounds)?;
        if let Some(message) = Some(p).filter(|p| p.x >= HEAD).and_then(|p| self.cut_lanes().right(p, bounds).or_else(|| self.frame_lanes().right(p, bounds))) {
            return Some(canvas::Action::publish(message).and_capture());
        }
        // A speed point: taken away (gap 31e).
        if let Some(speed_lane::SpeedHit::Key { cut, key }) = self.speed_hit(p, bounds) {
            return Some(canvas::Action::publish(Message::SpeedPoint(cut, SpeedPoint::Remove(key))).and_capture());
        }
        // A lane's header first, then a point or a line: each has a
        // menu of its own.
        let menu = if p.x < HEAD {
            self.head_menu(p)?
        } else if let Some((own, i)) = self.sound_at(p, bounds) {
            Menu::Point(own, i)
        } else if let Some(own) = self.on_sound_line(p, bounds) {
            Menu::Line(own)
        } else if self.rows.on_clip_sound(p.y) {
            Menu::Own(Own::Cut(self.block_at(p.x, bounds)?))
        } else if let Some(lane) = self.rows.sound_at_y(p.y) {
            let which = self.sounds[lane].which;
            self.music_at(lane, p.x, bounds).map_or(Menu::Track(which), |i| Menu::Own(Own::Clip(which, i)))
        } else if let Some(Hit::Zone { join, side }) = self.rows.on_transitions(p.y).then(|| self.zone_hit(p.x, bounds)) {
            // A transition on its lane: taken away, a stinger's sound muted.
            Menu::Transition(join, side)
        } else if p.y < self.rows.effects_top {
            // A cut's picture: its menu (its pieces, Info, its speed).
            let i = self.block_at(p.x, bounds)?;
            Menu::Cut(i, self.blocks[i].clip(self.t(p.x, bounds)))
        } else {
            return None;
        };
        Some(canvas::Action::publish(Message::Sound(SoundMsg::Menu(Some((menu, cursor.position()?))))).and_capture())
    }

    /// A left press: what's under it (`hit`) acted on, and the drag it
    /// starts kept in `state`.
    fn press(&self, state: &mut State, bounds: Rectangle, cursor: mouse::Cursor) -> Option<canvas::Action<Message>> {
        let p = cursor.position_in(bounds)?;
        let drag = &mut state.drag;
        let per_px = self.span / Timeline::width(bounds) as f64;
        let message = match self.hit(p, bounds, state.ctrl, state.shift) {
            Hit::Nothing => return None,
            Hit::Scroll => {
                // On the thumb, drag it; elsewhere on the bar, centre it there first.
                let (l, r) = self.scroll_thumb(bounds);
                let per_px = self.duration / Timeline::width(bounds) as f64;
                let start = if p.x >= l && p.x <= r { self.start } else { self.start + (p.x - (l + r) / 2.0) as f64 * per_px };
                *drag = Drag::Scroll { x0: p.x, start };
                Message::TimelinePan(start)
            }
            Hit::Listen(lane, solo) => Message::Listen(lane, solo),
            Hit::Fold(lane, folded) => Message::Fold(lane, folded),
            // A lane's header: its own settings in one place.
            Hit::Head => Message::Sound(super::sound_ui::SoundMsg::Menu(Some((self.head_menu(p)?, cursor.position()?)))),
            Hit::Effect { cut, key, t } => {
                // A jump there, and a drag retimes it.
                *drag = Drag::Effect { cut, key };
                Message::Effect(super::effects::EffectMsg::Jump(cut, t))
            }
            h @ (Hit::CutFade { .. } | Hit::SoundEdge { .. } | Hit::Point { delete: false, .. } | Hit::ClipFade { .. } | Hit::Clip { .. }) => self.press_sound(h, drag, p.x, per_px)?,
            Hit::Point { own, key, delete: true } => Message::Sound(super::sound_ui::SoundMsg::DeletePoint(own, key)),
            Hit::LevelTag(own) => self.tag_press(drag, &mut state.tag_click, own, p)?,
            // A sound point where clicked, dragged on.
            Hit::NewPoint(own) => match self.press_line(drag, own, p, bounds) {
                Some(message) => message,
                None => return Some(canvas::Action::request_redraw().and_capture()),
            },
            Hit::CutSound(cut) => Message::Select(cut),
            Hit::CutEdge { cut, crossfade: true, .. } => {
                // How far it overlaps the cut before.
                *drag = Drag::Crossfade { cut, x0: p.x, from: self.blocks[cut].cut.crossfade, per_px };
                Message::Select(cut)
            }
            Hit::CutEdge { cut, start, .. } => {
                let c = &self.blocks[cut];
                *drag = Drag::Trim { cut, start, x0: p.x, from: if start { c.cut.start } else { c.cut.end }, per_px };
                Message::Select(cut)
            }
            Hit::Cut(cut) => {
                *drag = Drag::Move { cut, id: self.blocks[cut].cut.id, x0: p.x, moved: false, to: cut };
                Message::Select(cut)
            }
            Hit::FrameKey(cut, t) => {
                *drag = Drag::FrameKey { cut, from: t, to: t, x0: p.x, per_px, moved: false };
                Message::FrameKeyPick(cut, t)
            }
            Hit::Join(cut) => Message::SelectJoin(cut),
            h @ Hit::ZoneEdge { .. } => self.press_zone(h, drag, p.x, per_px)?,
            Hit::Zone { join, side } => Message::TransitionZone(join, side),
            Hit::Speed(h) => match self.speed_press(h, drag) {
                Some(message) => message,
                None => return Some(canvas::Action::request_redraw().and_capture()),
            },
            Hit::Auto(group, h) => match self.cut_group(group).press(h, p, state.ctrl) {
                Ok(d) => {
                    *drag = Drag::Auto(group, d);
                    return Some(canvas::Action::request_redraw().and_capture());
                }
                Err(message) => message,
            },
            Hit::ZoneDraw => {
                *drag = Drag::Zone { x0: p.x, x1: p.x };
                return Some(canvas::Action::request_redraw().and_capture());
            }
            Hit::Key { cut, key } => {
                *drag = Drag::Key { cut, key };
                Message::KeyJump(cut, key)
            }
            Hit::Playhead if state.shift => {
                *drag = Drag::Range { from: self.t(p.x, bounds) };
                Message::Range(None)
            }
            Hit::Playhead => {
                *drag = Drag::Playhead;
                Message::Scrub(self.t(p.x, bounds))
            }
        };
        Some(canvas::Action::publish(message).and_capture())
    }

    /// A press on a sound: a cut's sound fade or edge, a volume point, a
    /// sound clip, its fade or edge: the drag it starts, and what it says.
    fn press_sound(&self, hit: Hit, drag: &mut Drag, x: f32, per_px: f64) -> Option<Message> {
        Some(match hit {
            Hit::CutFade { cut, in_edge } => {
                let c = &self.blocks[cut];
                *drag = Drag::Fade { own: Own::Cut(cut), in_edge, x0: x, from: if in_edge { c.cut.sound_fade_in } else { c.cut.sound_fade_out }, per_px };
                Message::Select(cut)
            }
            Hit::SoundEdge { cut, start } => {
                // Its sound alone runs on past the picture or stops
                // short (a J- or L-cut).
                let c = &self.blocks[cut];
                let from = if start { c.cut.start - c.cut.sound_before } else { c.cut.end + c.cut.sound_after };
                *drag = Drag::SoundEdge { cut, start, x0: x, from, per_px };
                Message::Select(cut)
            }
            Hit::Point { own, key, .. } => {
                *drag = Drag::Point { own, key };
                Message::PointSelect(own, key)
            }
            // The clip's level knob.
            Hit::ClipFade { lane, clip, in_edge } => {
                let m = &self.sounds[lane].blocks[clip];
                *drag = Drag::Fade { own: Own::Clip(self.sounds[lane].which, clip), in_edge, x0: x, from: if in_edge { m.clip.fade_in } else { m.clip.fade_out }, per_px };
                Message::SelectMusic(self.sounds[lane].which, clip)
            }
            Hit::Clip { lane, clip, edge } => {
                let m = &self.sounds[lane].blocks[clip];
                *drag = match edge {
                    Some(start) => Drag::MusicTrim { lane, clip, start, x0: x, from: if start { m.clip.start } else { m.clip.start + m.len() }, per_px },
                    None => Drag::MusicMove { lane, clip, id: m.clip.id, x0: x, at: m.clip.at, per_px, moved: false },
                };
                Message::SelectMusic(self.sounds[lane].which, clip)
            }
            _ => return None,
        })
    }

    /// A press on a join's zone edge: its overlap or an edge look's length.
    fn press_zone(&self, hit: Hit, drag: &mut Drag, x: f32, per_px: f64) -> Option<Message> {
        Some(match hit {
            Hit::ZoneEdge { cut, side: None } => {
                *drag = Drag::Crossfade { cut, x0: x, from: self.blocks[cut].cut.crossfade, per_px };
                Message::TransitionZone(cut, None)
            }
            Hit::ZoneEdge { cut, side: Some(end) } => {
                let c = &self.blocks[cut].cut;
                let from = if end == End::In { c.edge_in.as_ref() } else { c.edge_out.as_ref() }.map_or(0.0, |e| e.seconds);
                *drag = Drag::EdgeLength { cut, end, x0: x, from, per_px };
                Message::TransitionZone(if end == End::Out { cut + 1 } else { cut }, Some(end))
            }
            _ => return None,
        })
    }

    /// The pointer moved during a drag: what the drag does at `position`.
    /// A drag on a sound's own line or its handles: a fade, a point, a
    /// stretch bent (gap 33h), the level tag; `p` in the widget, `shift`
    /// finer steps.
    fn drag_line(&self, drag: &mut Drag, p: Point, shift: bool, bounds: Rectangle) -> Option<Message> {
        Some(match drag {
            Drag::Fade { own, in_edge, x0, from, per_px } => {
                // Rightwards lengthens a fade in, leftwards a fade out.
                let dx = (p.x - *x0) as f64 * *per_px;
                Message::Fade(*own, *in_edge, *from + if *in_edge { dx } else { -dx })
            }
            Drag::Point { own, key } => {
                let (t, db) = self.own_point(*own, p, bounds)?;
                Message::PointMove(*own, *key, t, db)
            }
            Drag::Bend { own, key, x0, y0, moved, .. } => {
                *moved |= (p.x - *x0).abs().max((p.y - *y0).abs()) > DRAG_FROM;
                if !*moved {
                    return None;
                }
                Message::LineBend(*own, *key, self.bend_to(*own, *key, p, bounds)?, false)
            }
            Drag::Level { own, y0, from } => {
                // Up is louder: 0.25 dB a pixel in 0.5 dB steps,
                // Shift a fifth of that in 0.1 dB steps.
                let (per_px, step) = if shift { (0.05, 0.1) } else { (0.25, 0.5) };
                let db = *from + ((*y0 - p.y) as f64 * per_px / step).round() * step;
                Message::Level(*own, db)
            }
            _ => return None,
        })
    }

    fn drag_to(&self, state: &mut State, position: Point, bounds: Rectangle) -> Option<canvas::Action<Message>> {
        let x = position.x - bounds.x;
        let shift = state.shift;
        let drag = &mut state.drag;
        let message = match drag {
            Drag::None => return None,
            Drag::Playhead => self.playhead_to(x, bounds),
            Drag::Range { from } => Message::Range(Some((*from, self.t(x, bounds)))),
            Drag::Key { cut, key } => {
                let c = &self.blocks[*cut];
                let edit_t = self.t(x, bounds).clamp(c.from, c.from + c.len());
                Message::KeyMove(*cut, *key, c.clip(edit_t))
            }
            Drag::Effect { cut, key } => {
                let c = &self.blocks[*cut];
                let edit_t = self.t(x, bounds).clamp(c.from, c.from + c.len());
                Message::Effect(super::effects::EffectMsg::KeyMove(*cut, *key, c.clip(edit_t)))
            }
            Drag::Trim { cut, start, x0, from, per_px } => {
                // The pointer moves edit seconds; the edge's clip time moves
                // at the cut's speed (at 4× it moved four times too slowly).
                let c = &self.blocks[*cut];
                let t = c.cut.speed.clip_after(*from, (x - *x0) as f64 * *per_px);
                // Its out edge snaps; what comes after it moves with
                // it. Its in edge stays put on screen as it trims.
                let at = (!*start).then(|| self.snap(&[c.at(t)], *per_px, |of| matches!(of, Of::Cut(j) | Of::CutSound(j) | Of::Mark(j) if j >= *cut))).flatten();
                let (cut, start, speed) = (*cut, *start, c.cut.speed.clone());
                snapped(at, |by| Message::Trim(cut, start, speed.clip_after(t, by)))
            }
            Drag::SoundEdge { cut, start, x0, from, per_px } => {
                // Onto a join (its own picture's too, back home) or a
                // neighbour's sound edge.
                let c = &self.blocks[*cut];
                let t = c.cut.speed.clip_after(*from, (x - *x0) as f64 * *per_px);
                let at = self.snap(&[c.at(t)], *per_px, |of| of == Of::CutSound(*cut));
                let (cut, start, speed) = (*cut, *start, c.cut.speed.clone());
                snapped(at, |by| Message::SoundEdge(cut, start, speed.clip_after(t, by)))
            }
            Drag::Move { .. } => return self.drag_cut(drag, x, bounds),
            Drag::FrameKey { .. } => return self.drag_frame_key(drag, x),
            Drag::Scroll { x0, start } => Message::TimelinePan(*start + (x - *x0) as f64 * self.duration / Timeline::width(bounds) as f64),
            Drag::MusicMove { lane, clip, x0, at, per_px, moved, .. } => {
                *moved |= (x - *x0).abs() > DRAG_FROM;
                let at = *at + (x - *x0) as f64 * *per_px;
                let len = self.sounds[*lane].blocks[*clip].len();
                let (lane, clip, overlap) = (*lane, *clip, state.shift);
                let to = self.snap(&[at, at + len], *per_px, |of| of == Of::Sound(lane, clip));
                snapped(to, |by| Message::MusicMove(self.sounds[lane].which, clip, at + by, overlap))
            }
            Drag::Crossfade { cut, x0, from, per_px } => Message::Crossfade(*cut, *from + (*x0 - x) as f64 * *per_px),
            Drag::Zone { x1, .. } => {
                *x1 = x;
                return Some(canvas::Action::request_redraw().and_capture());
            }
            Drag::SpeedKey { cut, key } => self.speed_drag(*cut, *key, Point::new(x, position.y - bounds.y), bounds)?,
            Drag::Auto(group, d) => {
                let message = self.cut_group(*group).drag(d, Point::new(x, position.y - bounds.y), bounds, self.held);
                return Some(message.map_or_else(canvas::Action::request_redraw, canvas::Action::publish).and_capture());
            }
            // Inward lengthens: rightwards on a start, leftwards on an end.
            Drag::EdgeLength { cut, end, x0, from, per_px } => {
                let dx = (x - *x0) as f64 * *per_px;
                Message::EdgeSeconds(*cut, *end, *from + if *end == End::In { dx } else { -dx })
            }
            Drag::Fade { .. } | Drag::Point { .. } | Drag::Bend { .. } | Drag::Level { .. } => self.drag_line(drag, Point::new(x, position.y - bounds.y), shift, bounds)?,
            Drag::MusicTrim { lane, clip, start, x0, from, per_px } => {
                // File time to edit time is fixed while trimming:
                // either edge moves, the sound stays put.
                let m = &self.sounds[*lane].blocks[*clip];
                let t = *from + (x - *x0) as f64 * *per_px;
                let to_edit = m.clip.at - m.clip.start;
                let (lane, clip, start, overlap) = (*lane, *clip, *start, state.shift);
                let to = self.snap(&[t + to_edit], *per_px, |of| of == Of::Sound(lane, clip));
                snapped(to, |by| Message::MusicTrim(self.sounds[lane].which, clip, start, t + by, overlap))
            }
        };
        Some(canvas::Action::publish(message).and_capture())
    }
}

/// The left button let go: a moved cut lands, any other drag ends.
fn release(drag: Drag) -> Option<canvas::Action<Message>> {
    match drag {
        Drag::None => None,
        Drag::Move { cut, moved: true, to, .. } => Some(canvas::Action::publish(Message::MoveCut(cut, to)).and_capture()),
        Drag::FrameKey { cut, from, to, moved: true, .. } => Some(canvas::Action::publish(Message::FrameKeyMove(cut, from, to)).and_capture()),
        Drag::FrameKey { .. } => Some(canvas::Action::request_redraw().and_capture()),
        Drag::Move { id, .. } | Drag::MusicMove { id, moved: false, .. } => Some(canvas::Action::publish(Message::SelectOne(id)).and_capture()),
        // A click on the line: a point there, as before (gap 33h).
        Drag::Bend { own, t, db, moved: false, .. } => Some(canvas::Action::publish(Message::PointClick(own, t, db)).and_capture()),
        Drag::Scroll { .. } => Some(canvas::Action::request_redraw().and_capture()),
        // The drawn zone and the lanes' drags are let go in `Marks::update`,
        // which knows the times.
        Drag::Zone { .. } | Drag::Auto(..) | Drag::Range { .. } => Some(canvas::Action::request_redraw().and_capture()),
        Drag::Playhead | Drag::Key { .. } | Drag::Effect { .. } | Drag::Trim { .. } | Drag::MusicMove { .. } | Drag::MusicTrim { .. } | Drag::Fade { .. } | Drag::Point { .. } | Drag::Bend { .. } | Drag::SpeedKey { .. } | Drag::Level { .. } | Drag::Crossfade { .. } | Drag::SoundEdge { .. } | Drag::EdgeLength { .. } => {
            Some(canvas::Action::publish(Message::ScrubDone).and_capture())
        }
    }
}

impl canvas::Program<Message> for Marks {
    type State = State;

    fn update(&self, state: &mut State, event: &iced::Event, bounds: Rectangle, cursor: mouse::Cursor) -> Option<canvas::Action<Message>> {
        use iced::Event::{Keyboard, Mouse};
        // Esc cancelled the drag in the app: nothing more of it, not even
        // its release (a cut's move lands then).
        if state.epoch != self.drag_epoch {
            state.epoch = self.drag_epoch;
            state.drag = Drag::None;
        }
        match event {
            Keyboard(iced::keyboard::Event::ModifiersChanged(m)) => {
                state.shift = m.shift();
                state.ctrl = m.command();
                None
            }
            Mouse(mouse::Event::WheelScrolled { delta }) => wheel(delta, self, cursor, bounds),
            Mouse(mouse::Event::ButtonPressed(mouse::Button::Right)) => self.right_press(bounds, cursor),
            Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => self.press(state, bounds, cursor),
            Mouse(mouse::Event::CursorMoved { position }) => self.drag_to(state, *position, bounds),
            Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => match std::mem::take(&mut state.drag) {
                // A rectangle drawn on the transitions lane: a few pixels
                // at least, or it was a click.
                Drag::Zone { x0, x1 } if (x1 - x0).abs() > 4.0 => Some(canvas::Action::publish(Message::TransitionDraw(self.t(x0, bounds), self.t(x1, bounds))).and_capture()),
                Drag::Auto(group, d) => Some(self.cut_group(group).release(d, bounds).map_or_else(canvas::Action::request_redraw, canvas::Action::publish).and_capture()),
                drag => release(drag),
            },
            _ => None,
        }
    }

    fn draw(&self, state: &State, renderer: &Renderer, theme: &Theme, bounds: Rectangle, cursor: mouse::Cursor) -> Vec<Geometry> {
        let drag = &state.drag;
        let palette = theme.extended_palette();
        let mut frame = Frame::new(renderer, bounds.size());
        draw_rows(&mut frame, theme, self, bounds, self.rows.effects_top, (self.rows.keys > 0.0).then_some(self.rows.keys_top));
        draw_rows(&mut frame, theme, self, bounds, self.rows.frame_top, None);
        draw_rows(&mut frame, theme, self, bounds, self.rows.speed_top, None);
        self.draw_speed(&mut frame, theme, bounds);
        for group in [false, true] {
            self.cut_group(group).draw(&mut frame, theme, bounds, if let Drag::Auto(g, d) = drag && *g == group { Some(d) } else { None });
        }
        self.draw_frame_key(&mut frame, theme, bounds, drag);
        self.draw_zones(&mut frame, theme, bounds, drag);
        self.draw_cut_marks(&mut frame, theme, bounds);
        if let Drag::Move { moved: true, to, .. } = drag {
            let t = self.blocks.get(*to).map_or(self.duration, |c| c.from);
            let x = self.x(t, bounds);
            frame.fill(&Path::rectangle(Point::new(x - 1.5, 0.0), Size::new(3.0, self.rows.cuts)), palette.primary.strong.color);
        }

        let mid = self.rows.seek_top + SEEK / 2.0;
        let keys_mid = self.rows.keys_top + KEYS / 2.0;
        let (x0, x1) = (self.x(0.0, bounds), self.x(self.duration, bounds));
        // Where the picture's lanes end and the sound's begin: the sound
        // group's name, then a rule across the edit (gap 50d).
        let x0 = x0.max(HEAD + PICK);
        frame.fill(&Path::rectangle(Point::new(x0, mid - 0.5), Size::new((x1 - x0).max(0.0), 1.0)), palette.background.strong.color);
        let at = self.x(self.position, bounds);
        // The view's keyframes, while framing (their row is gone otherwise).
        for (ci, c) in self.blocks.iter().enumerate().filter(|_| self.rows.keys > 0.0) {
            for &(ki, t, ease, follows) in &c.keys {
                let (x, mid) = (self.x(c.at(t), bounds), keys_mid);
                // Smooth is a diamond, linear a circle, hold a square.
                let mark = key_mark(x, mid, ease);
                let fill = if Some((ci, ki)) == self.current { palette.primary.strong.color } else { palette.background.base.text };
                frame.fill(&mark, fill);
                frame.stroke(&mark, Stroke::default().with_width(1.5).with_color(palette.background.base.color));
                // A keyframe that follows the stick wears a ring.
                if follows {
                    frame.stroke(&Path::circle(Point::new(x, mid), DIAMOND * 1.7), Stroke::default().with_width(1.5).with_color(fill));
                }
            }
        }
        frame.fill(&Path::rectangle(Point::new(at - 1.0, 0.0), Size::new(2.0, self.rows.seek_top)), palette.primary.strong.color);
        frame.fill(&Path::rectangle(Point::new(at - 1.0, self.rows.sounds_top), Size::new(2.0, self.rows.sounds_h())), palette.primary.strong.color);
        if self.zoomed() {
            let y = self.rows.height - SCROLL / 2.0 - SCROLL_BAR / 2.0;
            let pill = |l: f32, r: f32| Path::rounded_rectangle(Point::new(l, y), Size::new((r - l).max(SCROLL_BAR), SCROLL_BAR), (SCROLL_BAR / 2.0).into());
            frame.fill(&pill(HEAD + PICK, HEAD + PICK + Timeline::width(bounds)), palette.background.strong.color);
            let (l, r) = self.scroll_thumb(bounds);
            let active = matches!(drag, Drag::Scroll { .. });
            frame.fill(&pill(l, r), if active { palette.primary.strong.color } else { palette.background.base.text.scale_alpha(0.5) });
        }
        self.draw_heads(&mut frame, theme);
        if let (Some(p), Some(said)) = (cursor.position_in(bounds), self.readout(drag)) {
            readout(&mut frame, bounds, p, &said);
        }
        if let Some(note) = self.step_note {
            readout(&mut frame, bounds, Point::new(at - 14.0, 30.0), note);
        }
        draw_snap_line(&mut frame, self, bounds, self.rows.height);
        // The kept sound lanes under the rest: nothing else is drawn over
        // their stretch but the playhead, the headers and the readouts.
        let key = self.sound_key(bounds, theme);
        if state.sounds_key.replace(key) != key {
            state.sounds.clear();
        }
        let sounds = state.sounds.draw(renderer, bounds.size(), |frame| {
            self.draw_sounds(frame, theme, bounds);
            self.draw_clip_sound(frame, theme, bounds);
        });
        vec![sounds, frame.into_geometry()]
    }

    fn mouse_interaction(&self, state: &State, bounds: Rectangle, cursor: mouse::Cursor) -> mouse::Interaction {
        match state.drag {
            Drag::Trim { .. } | Drag::MusicTrim { .. } | Drag::Fade { .. } | Drag::Crossfade { .. } | Drag::SoundEdge { .. } => mouse::Interaction::ResizingHorizontally,
            Drag::Level { .. } => mouse::Interaction::ResizingVertically,
            Drag::None => cursor.position_in(bounds).map_or_else(mouse::Interaction::default, |p| self.hit(p, bounds, state.ctrl, state.shift).pointer()),
            _ => mouse::Interaction::Grabbing,
        }
    }
}

/// Where a clip's waveform goes: its block's sides, top and height, and
/// the stretch of the file it shows: its in point (file time), its length
/// on the edit, and the speed it reads the file at.
struct Wave<'a> {
    left: f32,
    right: f32,
    top: f32,
    height: f32,
    start: f64,
    len: f64,
    speed: &'a crate::speed::Speed,
}

impl Wave<'_> {
    /// Per two pixels, the loudest peak under them: `heard`'s peaks scaled
    /// by `gain` at that file time, drawn in `colour`; what goes over full
    /// scale (the limiter will hold it) in orange; and `file`'s own peaks
    /// faint behind, so a level change shows against what was there.
    fn draw(&self, frame: &mut Frame, b: Rectangle, file: &crate::waveform::Waveform, heard: &crate::waveform::Waveform, gain: impl Fn(f64) -> f32, colour: iced::Color) {
        let (l, r, h) = (self.left, self.right, self.height - 4.0);
        let per_px = self.len / (r - l).max(1.0) as f64;
        let mid = self.top + self.height / 2.0;
        let peak = |w: &crate::waveform::Waveform, t0: f64, t1: f64| {
            let (i0, i1) = ((t0 / crate::waveform::WAVE_STEP) as usize, ((t1 / crate::waveform::WAVE_STEP) as usize).max((t0 / crate::waveform::WAVE_STEP) as usize + 1));
            w.peaks.get(i0..i1.min(w.peaks.len())).map_or(0.0, |s| s.iter().fold(0.0f32, |a, &v| a.max(v)))
        };
        let (mut behind, mut bars, mut over) = (canvas::path::Builder::new(), canvas::path::Builder::new(), canvas::path::Builder::new());
        let mut x = l.max(0.0);
        while x < r.min(b.width) {
            let (t0, t1) = (self.speed.clip_after(self.start, (x - l) as f64 * per_px), self.speed.clip_after(self.start, (x + 2.0 - l) as f64 * per_px));
            let raw = peak(file, t0, t1);
            let bh = (raw * h).max(1.0);
            behind.rectangle(Point::new(x, mid - bh / 2.0), Size::new(1.5, bh));
            let loud = peak(heard, t0, t1) * gain((t0 + t1) / 2.0);
            let bh = (loud.min(1.0) * h).max(1.0);
            (if loud > 1.0 { &mut over } else { &mut bars }).rectangle(Point::new(x, mid - bh / 2.0), Size::new(1.5, bh));
            x += 2.0;
        }
        frame.fill(&behind.build(), colour.scale_alpha(0.2));
        frame.fill(&bars.build(), colour);
        frame.fill(&over.build(), OVER_COLOUR);
    }
}

/// Where a fade's knob is drawn and pressed: at the fade's end (`at`), but
/// at least `FADE_INSET` inside the clip's end (`l` for a fade in, `r` for
/// a fade out), so neighbours' knobs don't stack at a join.
fn fade_knob_x((l, r): (f32, f32), at: f32, fade_in: bool) -> f32 {
    if fade_in { at.max(l + FADE_INSET) } else { at.min(r - FADE_INSET) }
}

/// A clip's fades, `len` seconds long between `l` and `r`: shaded above a
/// line from its corner to where each fade ends, a handle there along the
/// top (a white knob, also where there's no fade yet, to grab one).
fn draw_fades(frame: &mut Frame, (l, r): (f32, f32), top: f32, h: f32, len: f64, (fade_in, fade_out): (f64, f64)) {
    for (fade, at_start) in [(fade_in, true), (fade_out, false)] {
        let w = (fade / (len.max(1e-9)) * (r - l) as f64) as f32;
        let (corner, end) = if at_start { (l, l + w) } else { (r, r - w) };
        if w > 0.5 {
            let shade = Path::new(|p| {
                p.move_to(Point::new(corner, top));
                p.line_to(Point::new(end, top));
                p.line_to(Point::new(corner, top + h));
                p.close();
            });
            frame.fill(&shade, iced::Color::from_rgba(0.0, 0.0, 0.0, 0.4));
            frame.stroke(&Path::line(Point::new(corner, top + h), Point::new(end, top)), Stroke::default().with_width(1.0).with_color(iced::Color::from_rgba(1.0, 1.0, 1.0, 0.7)));
        }
        let knob = Path::circle(Point::new(fade_knob_x((l, r), end, at_start), top + 5.0), 4.5);
        frame.fill(&knob, iced::Color::WHITE);
        frame.stroke(&knob, Stroke::default().with_width(1.0).with_color(iced::Color::from_rgba(0.0, 0.0, 0.0, 0.7)));
    }
}

/// Whether a lane's clips, ending at `ends`, reach the film's end
/// `video` (gap 101): held there by a drag, or past it; its mark there
/// turns red. Never without pictures.
fn at_film_end(video: f64, mut ends: impl Iterator<Item = f64>) -> bool {
    video > 0.0 && ends.any(|e| e >= video - 1e-3)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project::VolumeKey;

    fn block(from: f64, len: f64, crossfade: f64) -> Block {
        let cut = crate::project::Cut { crossfade, ..crate::project::Cut::new("a.mp4".into(), 0.0, len) };
        Block { cut, labels: vec![], from, most: f64::INFINITY, keys: vec![], thumbs: vec![], wave: None, even_wave: None, level: "0 dB".into() }
    }

    /// Cuts a 0..4 and b 3..7 (crossfading 3..4), a 7..10; on Voice a clip
    /// 2..6 with a point; on a 1000 px window showing 0..10 s.
    fn timeline() -> (Timeline, Rectangle) {
        let mut sounds: Vec<SoundLane> = SoundTrack::ALL.iter().map(|&which| SoundLane { which, track: Default::default(), blocks: vec![] }).collect();
        let voice = sounds.iter_mut().find(|l| l.which == SoundTrack::Voice).unwrap();
        let clip = crate::project::MusicClip { input: "take.wav".into(), at: 2.0, start: 1.0, end: 5.0, fade_in: 1.0, volume: vec![VolumeKey { t: 3.0, volume: 0.0, curve: 0.0 }], ..Default::default() };
        voice.track.clips.push(clip.clone());
        voice.blocks.push(MusicBlock { clip, label: "take".into(), most: f64::INFINITY, wave: None, even_wave: None, hits: None, level: "0 dB".into() });
        let t = Timeline {
            blocks: vec![block(0.0, 4.0, 0.0), block(3.0, 4.0, 1.0), block(7.0, 3.0, 0.0)],
            sounds,
            picked: Picked::None,
            video: 10.0, clips_db: 0.0, duration: 10.0, start: 0.0, span: 10.0, position: 0.0,
            current: None, overlays: vec![vec![]], texts: vec![vec![]], drag_epoch: 0, step_note: None,
            rows: Rows::new(1.0, false, Folds { sfx2: false, ..Folds::default() }, 0),
            listen: Default::default(),
            check_marks: vec![],
            ruler: RULER_LARGE,
            folds: Folds::default(),
            snapping: true,
            snap_line: None,
            auto_lanes: vec![],
            absolute: vec![],
            overlay_auto: vec![vec![]],
            text_auto: vec![vec![]],
            active_lanes: [0; 2],
            lane_heads: [vec![LaneHead::default()], vec![LaneHead::default()]],
            groups: Vec::new(),
            fps: 30.0,
            also: Vec::new(),
            frame_key: None,
            range: None,
            carrying: None,
            held: Default::default(),
        };
        (t, Rectangle::new(Point::ORIGIN, Size::new(1000.0 + 2.0 * PICK, 300.0)))
    }

    /// The time seam's film (`TIME-SEAM.md`, guard 1) on the timeline:
    /// its cuts where `offsets` puts them, its song on the Music lane, the
    /// window showing 0..17 s; `open`, the effects' lanes (with exposure,
    /// the film's automation) and the Frame lanes unfolded, else the key
    /// bars they fold into.
    fn film_timeline(open: bool) -> (Timeline, Rectangle) {
        let p = crate::time_snapshot::film();
        let (mut t, _) = timeline();
        t.blocks = p.cuts.iter().zip(crate::project::offsets(&p.cuts)).map(|(c, from)| Block { cut: c.clone(), from, ..block(0.0, 1.0, 0.0) }).collect();
        let li = t.sounds.iter().position(|l| l.which == SoundTrack::Music).unwrap();
        t.sounds[li].blocks = p.music.clips.iter().map(|clip| MusicBlock { clip: clip.clone(), label: "song".into(), most: f64::INFINITY, wave: None, even_wave: None, hits: None, level: "0 dB".into() }).collect();
        t.sounds[li].track = p.music.clone();
        (t.video, t.duration, t.span) = (p.duration(), p.duration(), 17.0);
        let exposure = crate::grade::NAMES.iter().position(|&n| n == "exposure").unwrap();
        t.auto_lanes = vec![crate::player::automation_ui::Param::Grade(exposure)];
        t.folds = Folds { effects: !open, frame: !open, ..Folds::default() };
        t.rows = Rows::new(1.0, false, t.folds, t.auto_lanes.len());
        let b = Rectangle::new(Point::ORIGIN, Size::new(1000.0 + 2.0 * PICK, t.rows.height));
        (t, b)
    }

    /// What's under the pointer at every pixel, each row as runs of the
    /// same hit, written where it differs from the row above.
    fn hit_map(t: &Timeline, b: Rectangle) -> String {
        let mut s = String::new();
        let mut last = String::new();
        for y in 0..t.rows.height as i32 {
            let mut runs: Vec<(i32, String)> = Vec::new();
            for x in 0..b.width as i32 {
                let hit = format!("{:?}", t.hit(Point::new(x as f32 + 0.5, y as f32 + 0.5), b, false, false));
                if runs.last().is_none_or(|r| r.1 != hit) {
                    runs.push((x, hit));
                }
            }
            let row: String = runs.iter().map(|(x, h)| format!(" {x}:{h}")).collect();
            if row != last {
                s += &format!("y {y}{row}\n");
                last = row;
            }
        }
        s
    }

    /// The film's timeline as it was, its lanes folded and open: where
    /// each block and its sound are, what snaps, its marks and zones, and
    /// what's under the pointer everywhere. The seam moves none of it at
    /// speed 1.
    #[test]
    fn a_stinger_shows_over_its_join_and_a_press_on_it_picks_the_join() {
        let (mut t, b) = timeline();
        // On the join at 7 s (before the third cut), 0.8 s of its 2 s before it.
        t.blocks[2].cut.stinger = Some(crate::stinger::Stinger { file: "/p/leaks.mp4".into(), start: 10.0, end: 12.0, cut_at: 0.8, blend: Default::default(), level: 0.0, sound: true, muted: false });
        let zones = t.stinger_zones(b);
        assert_eq!(zones.len(), 1);
        let (join, l, r, at, name, fits) = &zones[0];
        assert!(*fits);
        assert_eq!((*join, name.as_str()), (2, "leaks"));
        assert!((at - t.x(7.0, b)).abs() < 0.01 && (l - t.x(6.2, b)).abs() < 0.01 && (r - t.x(8.2, b)).abs() < 0.01);
        assert!(matches!(t.zone_hit(t.x(7.5, b), b), Hit::Zone { join: 2, side: None }));
        assert!(matches!(t.zone_hit(t.x(9.5, b), b), Hit::ZoneDraw), "beyond it, the empty lane");
    }

    #[test]
    fn the_films_timeline_is_where_it_was() {
        use crate::time_snapshot::{golden, n};
        use std::fmt::Write;
        let mut s = String::new();
        for open in [false, true] {
            let (t, b) = film_timeline(open);
            writeln!(s, "lanes open: {open}").unwrap();
            for c in &t.blocks {
                let ((l, r), (sl, sr)) = (t.block_x(c, b), t.sound_x(c, b));
                writeln!(s, "block {l} {r} sound {sl} {sr}").unwrap();
            }
            writeln!(s, "snap {}", t.snap_targets().iter().map(|(at, of)| format!("{}:{of:?}", n(*at))).collect::<Vec<_>>().join(" ")).unwrap();
            writeln!(s, "frame keys {:?}", t.frame_keys()).unwrap();
            writeln!(s, "flags {:?}", t.flags(b).iter().map(|f| (f.0, n(f.1), f.2)).collect::<Vec<_>>()).unwrap();
            writeln!(s, "zones {:?}", t.zones(b)).unwrap();
            s += &hit_map(&t, b);
        }
        golden("time-timeline", &s);
    }

    #[test]
    fn a_cut_snaps_to_the_beats_of_a_track_that_snaps_and_a_song_not_to_its_own() {
        use crate::beats::Beat;
        let (mut t, _) = timeline();
        let li = t.sounds.iter().position(|l| l.which == crate::project::SoundTrack::Music).unwrap();
        let clip = crate::project::MusicClip { input: "song.wav".into(), at: 0.0, start: 0.0, end: 20.0, ..Default::default() };
        let beats = vec![Beat { t: 7.3, strength: 0.9 }];
        t.sounds[li].blocks.push(MusicBlock { clip, label: String::new(), most: f64::INFINITY, wave: None, even_wave: None, hits: Some(Arc::new(beats)), level: String::new() });
        let near = |t: &Timeline| t.snap_targets().iter().any(|&(at, _)| (at - 7.3).abs() < 1e-9);
        assert!(!near(&t), "shown only, not snapping");
        t.sounds[li].blocks[0].clip.beats = Some(crate::project::Beats { threshold: 0.5, snap: true });
        assert!(near(&t));
        assert!(t.snap(&[7.32], 0.01, |of| of == Of::Sound(li, 0)).is_none(), "the song itself doesn't snap to its own");
        assert!(t.snap(&[7.32], 0.01, |_| false).is_some_and(|(by, _)| (by + 0.02).abs() < 1e-9), "a cut's edge does");
    }

    #[test]
    fn shift_on_the_lanes_marks_a_range_and_the_playhead_snaps() {
        let (t, b) = timeline();
        // The seek row between the picture's lanes and the sound's.
        let p = Point::new(t.x(5.0, b), t.rows.seek_top + 1.0);
        assert!(matches!(t.hit(p, b, false, true), Hit::Playhead), "{:?}", t.hit(p, b, false, true));
        let mut state = State { shift: true, ..State::default() };
        let pressed = t.press(&mut state, b, mouse::Cursor::Available(Point::new(b.x + p.x, b.y + p.y)));
        assert!(pressed.is_some() && matches!(state.drag, Drag::Range { .. }), "Shift: a range");
        // The playhead dragged next to a cut's start lands on it.
        let join = t.blocks[1].from;
        let msg = t.playhead_to(t.x(join, b) + 3.0, b);
        assert!(matches!(&msg, Message::Snapped(Some(at), _) if (*at - join).abs() < 1e-9), "{msg:?}");
    }

    #[test]
    fn a_beat_snaps_to_the_frame_a_cut_can_be_on() {
        let (mut t, _) = timeline();
        t.fps = 25.0;
        // The first cut starts 13 ms into its clip: its frames aren't the
        // edit's 40 ms grid.
        t.blocks[0].cut.start = 0.013;
        let f = t.on_frame(1.007);
        let clip_t = t.blocks[0].clip(f);
        assert!(((clip_t * 25.0) - (clip_t * 25.0).round()).abs() < 1e-9, "on one of the clip's frames: {clip_t}");
        assert!((f - 1.007).abs() <= 0.02 + 1e-9, "the nearest, at most half a frame away");
    }

    /// A cut at 2×: its sound's volume points sit where their footage is
    /// on the edit, a point placed there is at that clip time, and its
    /// sound's span is its picture's.
    #[test]
    fn a_fast_cut_s_sound_line_is_placed_through_its_speed() {
        let (mut t, _) = timeline();
        let b = &mut t.blocks[0];
        b.cut.speed = crate::speed::Speed::constant(2.0);
        let (start, from) = (b.cut.start, b.from);
        b.cut.volume = vec![crate::project::VolumeKey { t: start + 1.0, volume: -6.0, curve: 0.0 }];
        let o = t.own_place(Own::Cut(0)).unwrap();
        assert_eq!((o.from, o.len), (from, t.blocks[0].len()));
        assert!((o.edit(start + 1.0) - (from + 0.5)).abs() < 1e-12 && (o.own(from + 0.5) - (start + 1.0)).abs() < 1e-12);
        assert!((o.end() - t.blocks[0].cut.end).abs() < 1e-12);
        // Its sound stopping a clip second short snaps where it's drawn:
        // half a second in on the edit (the audit, 2026-11-15).
        t.blocks[0].cut.sound_after = -1.0;
        let end = t.blocks[0].from + t.blocks[0].len() - 0.5;
        assert!(t.snap_targets().iter().any(|&(at, of)| of == Of::CutSound(0) && (at - end).abs() < 1e-9), "{:?}", t.snap_targets());
    }

    /// The time seam on the timeline: a cut at 2× is drawn half as long,
    /// its clip times placed through its speed, and the playhead's frames
    /// are its clip's frames there too.
    #[test]
    fn a_fast_cut_is_drawn_and_framed_through_its_speed() {
        let (mut t, _) = timeline();
        t.fps = 25.0;
        let b = &mut t.blocks[0];
        let clip = b.cut.clip_len();
        b.cut.speed = crate::speed::Speed::constant(2.0);
        assert!((b.len() - clip / 2.0).abs() < 1e-12);
        let mid = b.cut.start + clip / 2.0;
        assert!((b.at(mid) - (b.from + clip / 4.0)).abs() < 1e-12 && (b.clip(b.at(mid)) - mid).abs() < 1e-12);
        let f = t.on_frame(t.blocks[0].from + 0.31);
        let clip_t = t.blocks[0].clip(f);
        assert!(((clip_t * 25.0) - (clip_t * 25.0).round()).abs() < 1e-9, "on one of the clip's frames: {clip_t}");
    }

    #[test]
    fn a_locked_lane_says_so_on_its_name() {
        let (mut t, _) = timeline();
        let li = t.sounds.iter().position(|l| l.which == crate::project::SoundTrack::Music).unwrap();
        assert_eq!(t.sound_tag(li), "Music");
        t.sounds[li].track.sync = true;
        assert_eq!(t.sound_tag(li), "Music · sync");
    }

    #[test]
    fn a_songs_beats_show_within_its_clip_at_the_threshold() {
        use crate::beats::Beat;
        let clip = crate::project::MusicClip { input: "song.wav".into(), at: 10.0, start: 2.0, end: 6.0, ..Default::default() };
        let beats = [(1.0, 0.9), (3.0, 0.3), (5.0, 0.8), (7.0, 1.0)].map(|(t, strength)| Beat { t, strength });
        let m = MusicBlock { clip, label: String::new(), most: f64::INFINITY, wave: None, even_wave: None, hits: Some(Arc::new(beats.to_vec())), level: String::new() };
        assert_eq!(m.beat_times(0.0).collect::<Vec<_>>(), [11.0, 13.0], "in the file's 2-6 s, on the edit from 10");
        assert_eq!(m.beat_times(0.5).collect::<Vec<_>>(), [13.0], "the strong one alone");
    }

    #[test]
    fn the_selected_cuts_sound_edges_are_where_its_sound_runs() {
        let (mut t, b) = timeline();
        // The last cut (7..10 s) selected, its sound from half a second
        // before its picture (a J-cut) to a second short of its end.
        t.picked = Picked::Cut(2);
        (t.blocks[2].cut.sound_before, t.blocks[2].cut.sound_after) = (0.5, -1.0);
        let (l, r) = t.sound_x(&t.blocks[2], b);
        assert!((l - t.x(6.5, b)).abs() < 2.0 && (r - t.x(9.0, b)).abs() < 2.0, "{l} {r}");
        assert_eq!(t.sound_edge_at(l + 2.0, b), Some((2, true)));
        assert_eq!(t.sound_edge_at(r - 2.0, b), Some((2, false)));
        // The picture's own edge is not the sound's, nor is the middle.
        assert_eq!(t.sound_edge_at(t.x(7.5, b), b), None);
        assert_eq!(t.sound_edge_at(t.x(10.0, b), b), None);
        // Nothing for a cut not selected.
        t.picked = Picked::Cut(0);
        assert_eq!(t.sound_edge_at(l + 2.0, b), None);
    }

    #[test]
    fn drags_snap_to_joins_sounds_and_markers_but_not_their_own_edges() {
        let (mut t, _) = timeline();
        // 100 px a second: a join 10 px off is taken, one 20 px off isn't.
        let per_px = 0.01;
        let any = |_: Of| false;
        let by = |s: Option<(f64, f64)>| s.map(|(by, _)| (by * 1000.0).round() / 1000.0);
        assert_eq!(by(t.snap(&[7.1], per_px, any)), Some(-0.1));
        assert_eq!(by(t.snap(&[7.25], per_px, any)), None);
        // The next cut's sound starting half a second early, at 6.5 s, and
        // a marker on the first cut at 1.5 s.
        t.blocks[2].cut.sound_before = 0.5;
        t.blocks[0].cut.marks = vec![crate::project::Mark { t: 1.5, note: String::new() }];
        assert_eq!(by(t.snap(&[6.47], per_px, any)), Some(0.03));
        assert_eq!(by(t.snap(&[1.45], per_px, any)), Some(0.05));
        // Its own edges aren't targets: the Voice clip (2..6) dragged by
        // its start near 2 doesn't snap back onto itself.
        let li = t.sounds.iter().position(|l| l.which == SoundTrack::Voice).unwrap();
        assert_eq!(by(t.snap(&[2.05], per_px, any)), Some(-0.05));
        assert_eq!(t.snap(&[2.05], per_px, |of| of == Of::Sound(li, 0)), None);
        // Off (N, or Shift held): nothing snaps.
        t.snapping = false;
        assert_eq!(t.snap(&[7.01], per_px, any), None);
    }

    #[test]
    fn the_kept_sound_lanes_redraw_for_what_they_show_never_for_the_playhead() {
        let (mut t, b) = timeline();
        let theme = Theme::KanagawaDragon;
        let key = t.sound_key(b, &theme);
        // Playing, dragging the playhead, snapping: the same drawing.
        t.position = 7.3;
        t.snap_line = Some(7.0);
        assert_eq!(t.sound_key(b, &theme), key);
        // What the lanes show: each redraws them.
        let changed = |f: &dyn Fn(&mut Timeline)| {
            let mut u = timeline().0;
            f(&mut u);
            u.sound_key(b, &theme) != key
        };
        assert!(changed(&|u| u.picked = Picked::Cut(1)));
        assert!(changed(&|u| u.start = 1.0));
        assert!(changed(&|u| u.clips_db = -3.0));
        assert!(changed(&|u| u.blocks[1].cut.sound_after = 0.5));
        assert!(changed(&|u| u.blocks[0].cut.volume.push(crate::project::VolumeKey { t: 1.0, volume: -6.0, curve: 0.0 })));
        assert!(changed(&|u| u.sounds[0].track.volume = -6.0));
        // A line bent between its points (gap 33h: it once didn't redraw).
        assert!(changed(&|u| u.sounds[3].blocks[0].clip.volume[0].curve = 0.5));
        assert!(changed(&|u| u.picked = Picked::Point(Own::Cut(0), 0)));
        assert_ne!(t.sound_key(Rectangle::new(Point::ORIGIN, Size::new(b.width * 2.0, b.height)), &theme), key, "a wider window");
    }

    #[test]
    fn time_starts_after_the_header_column_whose_lanes_open_their_menus() {
        use super::super::sound_ui::Menu;
        let (t, b) = timeline();
        assert_eq!(t.x(0.0, b), HEAD + PICK);
        assert!((t.t(HEAD + PICK + Timeline::width(b), b) - 10.0).abs() < 1e-6);
        // A sound lane's header: its own menu; the clip sound's too.
        let li = t.sounds.iter().position(|l| l.which == SoundTrack::Voice).unwrap();
        let mid = t.rows.sound_top(li) + t.rows.lane_h(li) / 2.0;
        assert_eq!(t.head_menu(Point::new(HEAD - 10.0, mid)), Some(Menu::Track(SoundTrack::Voice)));
        assert_eq!(t.head_menu(Point::new(20.0, t.rows.cuts + t.rows.clip_sound / 2.0)), Some(Menu::ClipSound));
        // The picture's row has none.
        assert_eq!(t.head_menu(Point::new(20.0, t.rows.cuts / 2.0)), None);
        // In a tall lane the name and its S and M sit a little up, its
        // level under them; the buttons are where they're drawn.
        let at = t.sound_mid(li);
        let [solo, _] = listen_buttons(&t.sound_tag(li), at);
        assert_eq!(t.listen_button_at(solo.center()), Some((super::super::listen::lane_of(SoundTrack::Voice), true)));
    }

    #[test]
    fn solo_and_mute_sit_beside_each_sound_lanes_name() {
        let (t, _) = timeline();
        let li = t.sounds.iter().position(|l| l.which == SoundTrack::Voice).unwrap();
        let mid = t.rows.sound_top(li) + t.rows.lane_h(li) / 2.0;
        let [solo, mute] = listen_buttons("Voice", mid);
        let voice = super::super::listen::lane_of(SoundTrack::Voice);
        assert_eq!(t.listen_button_at(solo.center()), Some((voice, true)));
        assert_eq!(t.listen_button_at(mute.center()), Some((voice, false)));
        let [solo, _] = listen_buttons("Clip sound", t.rows.cuts + t.rows.clip_sound / 2.0);
        assert_eq!(t.listen_button_at(solo.center()), Some((super::super::listen::CLIP_SOUND, true)));
        // Past them, and the level tags start beyond.
        assert_eq!(t.listen_button_at(Point::new(mute.x + 40.0, mid)), None);
        assert!(mute.x + mute.width < PICK + 125.0);
    }

    #[test]
    fn sfx_2_folds_to_a_strip_that_opens_on_a_press() {
        let (mut t, b) = timeline();
        let li = t.sounds.iter().position(|l| l.which == SoundTrack::Sfx2).unwrap();
        let clip = crate::project::MusicClip { input: "boom.wav".into(), at: 2.0, start: 0.0, end: 1.0, ..Default::default() };
        t.sounds[li].blocks.push(MusicBlock { clip, label: "boom".into(), most: f64::INFINITY, wave: None, even_wave: None, hits: None, level: "0 dB".into() });
        let open = t.rows;
        t.rows = Rows::new(1.0, false, Folds::default(), 0);
        assert_eq!(t.rows.lane_h(li), FOLDED);
        assert_eq!(open.height - t.rows.height, open.lane_h(li) - FOLDED, "only SFX 2 shrinks");
        assert_eq!(t.sound_tag(li), "▸ SFX 2 (1)");
        // Folded: a press anywhere on it opens it, nothing on it is hit.
        let mid = t.rows.sound_top(li) + FOLDED / 2.0;
        assert_eq!(t.fold_at(Point::new(t.x(2.5, b), mid)), Some((FoldLane::Sfx2, false)));
        assert_eq!(t.fade_at(li, Point::new(t.x(2.5, b), mid), b), None);
        // Open: only its name folds it; the other lanes never fold.
        t.rows = open;
        assert_eq!(t.sound_tag(li), "▾ SFX 2");
        let mid = t.rows.sound_top(li) + t.rows.lane_h(li) / 2.0;
        assert_eq!(t.fold_at(fold_tag(&t.sound_tag(li), mid).center()), Some((FoldLane::Sfx2, true)));
        assert_eq!(t.fold_at(Point::new(t.x(2.5, b), mid)), None);
        let voice = t.sounds.iter().position(|l| l.which == SoundTrack::Voice).unwrap();
        assert_eq!(t.fold_at(Point::new(PICK + 20.0, t.rows.sound_top(voice) + 5.0)), None);
    }

    #[test]
    fn the_ruler_marks_time_at_a_readable_step() {
        // 80 px apart at least, whatever the zoom.
        for per_px in [0.001, 0.01, 0.05, 0.2, 1.0, 5.0] {
            let (step, minors) = ruler_step(per_px);
            assert!(step / per_px >= 80.0 && minors >= 3, "{per_px}: {step}");
        }
        assert_eq!(ruler_step(0.01).0, 1.0);
        assert_eq!(ruler_label(65.0, 5.0), "1:05");
        assert_eq!(ruler_label(65.5, 0.5), "1:05.5");
        assert_eq!(ruler_label(3725.0, 60.0), "1:02:05");
    }

    #[test]
    fn an_automation_lane_finds_a_point_an_edge_a_clip_or_room_to_draw() {
        use super::auto::LaneHit;
        use crate::automation::{AutoClip, AutoPoint};
        let (mut t, b) = timeline();
        // Exposure's lane open; cut 0 (0..4 s, clip time 0..4) moves it over 1..3 s.
        (t.auto_lanes, t.folds.effects) = (vec![super::super::automation_ui::Param::Grade(crate::grade::EXPOSURE)], false);
        t.rows = Rows::new(1.0, false, t.folds, 1);
        t.blocks[0].cut.automation = vec![AutoClip { param: "exposure".into(), from: 1.0, to: 3.0, points: vec![AutoPoint { t: 2.0, v: 1.5, ease: Default::default() }], follows: None, animation: None }];
        let lanes = t.cut_lanes();
        let clip = &t.blocks[0].cut.automation[0];
        let (top, h) = lanes.lane(0);
        let mid = top + h / 2.0;
        assert!((lanes.value(0, clip, lanes.y(0, clip, 1.5)) - 1.5).abs() < 1e-3, "height and value both ways");
        let at = |s: f64, y: f32| t.hit(Point::new(t.x(s, b), y), b, false, false);
        assert!(matches!(at(2.0, lanes.y(0, clip, 1.5)), Hit::Auto(false, LaneHit::Point { lane: 0, owner: 0, t }) if t == 2.0));
        assert!(matches!(at(1.0, mid), Hit::Auto(false, LaneHit::Edge { start: true, .. })) && matches!(at(3.0, mid), Hit::Auto(false, LaneHit::Edge { start: false, .. })));
        assert!(matches!(at(2.5, top + h - 3.0), Hit::Auto(false, LaneHit::Clip { owner: 0, .. })));
        assert!(matches!(at(0.5, mid), Hit::Auto(false, LaneHit::Empty { lane: 0, owner: 0 })));
        // The point's value tag, beside it: drags its value.
        let tag = lanes.value_tag(0, t.x(2.0, b), lanes.y(0, clip, 1.5), 1.5);
        assert!(matches!(t.hit(tag.center(), b, false, false), Hit::Auto(false, LaneHit::Value { owner: 0, t, v, .. }) if t == 2.0 && v == 1.5));
        assert_eq!(lanes.tag(), "▾ Effects");
    }

    /// Gap 108: two zoom clips on one lane, up to 140 % and to 233 %, each
    /// fill the lane on their own scale; Absolute puts both on 100–800 %.
    #[test]
    fn each_automation_clip_fills_its_lane_on_its_own_scale() {
        use crate::automation::{AutoClip, AutoPoint};
        let (mut t, _) = timeline();
        t.folds.frame = false;
        t.rows = Rows::new(1.0, false, t.folds, 0);
        let clip = |to: f64| AutoClip { param: "frame.zoom".into(), from: 0.5, to: 3.5, points: vec![AutoPoint { t: 1.0, v: 100.0, ease: Default::default() }, AutoPoint { t: 3.0, v: to, ease: Default::default() }], follows: None, animation: None };
        for (i, to) in [(0, 140.0), (1, 233.0)] {
            t.blocks[i].cut.flat = true;
            t.blocks[i].cut.automation = vec![clip(to)];
        }
        let lanes = t.frame_lanes();
        let (a, b) = (&t.blocks[0].cut.automation[0], &t.blocks[1].cut.automation[0]);
        assert!((lanes.y(2, a, 140.0) - lanes.y(2, b, 233.0)).abs() < 1e-3, "both tops alike");
        assert!((lanes.y(2, a, 100.0) - lanes.y(2, b, 100.0)).abs() < 1e-3, "both bottoms alike");
        t.absolute = vec![super::super::automation_ui::Param::Frame(2)];
        let lanes = t.frame_lanes();
        assert!(lanes.y(2, a, 140.0) > lanes.y(2, b, 233.0) + 1.0, "on one scale 233 % sits higher");
    }

    /// A point dragged on a fitted clip holds still under the pointer:
    /// its scale is the one it had when pressed, not refitted to it as it
    /// moves (the audit, 2026-11-15: it ran away to the range's end).
    #[test]
    fn a_dragged_point_keeps_its_clip_s_scale() {
        use super::auto::{LaneDrag, LaneHit};
        use super::super::automation_ui::AutoMsg;
        use crate::automation::{AutoClip, AutoPoint};
        let (mut t, b) = timeline();
        t.folds.frame = false;
        t.rows = Rows::new(1.0, false, t.folds, 0);
        t.blocks[0].cut.flat = true;
        let point = |t: f64, v: f64| AutoPoint { t, v, ease: Default::default() };
        t.blocks[0].cut.automation = vec![AutoClip { param: "frame.zoom".into(), from: 0.5, to: 3.5, points: vec![point(1.0, 100.0), point(3.0, 143.0)], follows: None, animation: None }];
        let (top, _) = t.frame_lanes().lane(2);
        let mut drag = t.frame_lanes().press(LaneHit::Point { lane: 2, owner: 0, t: 3.0 }, Point::ORIGIN, false).unwrap();
        let mut got = Vec::new();
        for _ in 0..3 {
            let Some(Message::Auto(AutoMsg::Point { v, .. })) = t.frame_lanes().drag(&mut drag, Point::new(t.x(3.0, b), top + 6.0), b, Default::default()) else { panic!("a point's value") };
            got.push(v);
            t.blocks[0].cut.automation[0].points[1].v = v;
        }
        assert!(matches!(drag, LaneDrag::Point { .. }));
        assert!(got.windows(2).all(|w| (w[0] - w[1]).abs() < 1e-9), "{got:?}");
    }

    #[test]
    fn the_frame_row_opens_into_its_four_lanes_under_the_effects() {
        use super::auto::LaneHit;
        use crate::automation::{AutoClip, AutoPoint};
        let (mut t, b) = timeline();
        t.folds.frame = false;
        t.rows = Rows::new(1.0, false, t.folds, 0);
        t.blocks[0].cut.automation = vec![AutoClip { param: "frame.zoom".into(), from: 1.0, to: 3.0, points: vec![AutoPoint { t: 2.0, v: 150.0, ease: Default::default() }], follows: None, animation: None }];
        t.blocks[0].cut.flat = true;
        let lanes = t.frame_lanes();
        assert_eq!((lanes.params.len(), lanes.tag()), (4, "▾ Frame".to_owned()));
        assert!(t.rows.frame_top >= t.rows.auto_top && t.rows.keys_top > t.rows.frame_auto_top, "under the Effects row, over the View row");
        // The zoom lane (2), its point and an empty stretch, as the Frame row's.
        let at = |s: f64, y: f32| t.hit(Point::new(t.x(s, b), y), b, false, false);
        assert!(matches!(at(2.0, lanes.y(2, &t.blocks[0].cut.automation[0], 150.0)), Hit::Auto(true, LaneHit::Point { lane: 2, owner: 0, t }) if t == 2.0));
        let (top, h) = lanes.lane(0);
        assert!(matches!(at(0.5, top + h / 2.0), Hit::Auto(true, LaneHit::Empty { lane: 0, owner: 0 })));
        // Folded, it takes one row and no lanes: the Speed row (gap 31e)
        // comes right under it.
        t.folds.frame = true;
        t.rows = Rows::new(1.0, false, t.folds, 0);
        assert_eq!(t.rows.speed_top, t.rows.frame_auto_top);
    }

    #[test]
    fn the_folded_frame_row_is_a_bar_of_frame_keys() {
        use crate::automation::{AutoClip, AutoPoint};
        let (mut t, b) = timeline();
        let lane = |param: &str, ts: &[f64]| AutoClip { param: param.into(), from: 0.0, to: 4.0, points: ts.iter().map(|&t| AutoPoint { t, v: 100.0, ease: Default::default() }).collect(), follows: None, animation: None };
        t.blocks[0].cut.automation = vec![lane("frame.zoom", &[1.0, 3.0, 5.0]), lane("frame.x", &[1.0]), lane("exposure", &[2.0])];
        assert!(t.frame_keys().is_empty(), "a 360 cut has none");
        t.blocks[0].cut.flat = true;
        assert_eq!(t.frame_keys(), [(0, 1.0), (0, 3.0)], "once a time, the Frame lanes' only, within the cut (0-4 s)");
        let mid = t.rows.frame_top + EFFECTS / 2.0;
        assert!(matches!(t.hit(Point::new(t.x(3.0, b), mid), b, false, false), Hit::FrameKey(0, k) if k == 3.0));
        t.folds.frame = false;
        t.rows = Rows::new(1.0, false, t.folds, 0);
        assert_eq!(t.frame_key_at(Point::new(t.x(3.0, b), mid), b), None, "open, its lanes take the clicks");
    }

    #[test]
    fn a_style_shows_as_a_bar_in_a_row_of_its_own() {
        let (mut t, b) = timeline();
        t.blocks[1].cut.style = Some(crate::project::Style { look: crate::transition::Look::Vhs, params: Default::default() });
        t.folds.effects = false;
        let lanes = t.cut_lanes();
        assert_eq!((lanes.fixed.clone(), lanes.tag()), (vec!["Style"], "▾ Effects".to_owned()));
        assert_eq!(lanes.owners[1].fixed, [("Style", "VHS".to_owned())]);
        let (top, h) = lanes.lane(0);
        assert_eq!(lanes.hit(Point::new(t.x(t.blocks[1].from + 0.5, b), top + h / 2.0), b), None, "shown, not edited there");
    }

    #[test]
    fn a_slip_moves_the_footage_with_the_pointer() {
        // Right by 10 px at 0.1 s a pixel: it shows from a second earlier.
        assert!((slipped(3.0, 10.0, 0.1) - 2.0).abs() < 1e-9);
        assert!((slipped(3.0, -10.0, 0.1) - 4.0).abs() < 1e-9);
        // Not before the file's start.
        assert_eq!(slipped(0.5, 10.0, 0.1), 0.0);
    }

    #[test]
    fn a_track_shows_its_lanes_as_a_group() {
        let (mut t, b) = timeline();
        let item = crate::overlay::Item { id: 9, input: "".into(), text: Some(Default::default()), at: 2.0, start: 0.0, end: 4.0, motion: vec![], effects: vec![], bars: None, automation: vec![], kind: None, style: None, group: None };
        t.texts = vec![vec![OverlayBlock { item, label: "hi".into(), thumb: None, frames: vec![] }], vec![]];
        t.text_auto = vec![vec![], vec![]];
        t.folds.text = false;
        let t = Arc::new(t);
        let (low, high) = (OverlayLane(t.clone(), Track::Text, 0), OverlayLane(t.clone(), Track::Text, 1));
        assert_eq!((high.tag_name("Text"), low.tag_name("Text")), ("▾ Text 2".to_owned(), "Text 1".to_owned()), "the top lane carries the fold");
        let at = |lane: &OverlayLane, s: Sign| lane.signs().into_iter().find(|(k, _)| *k == s).map(|(_, r)| r.center());
        assert_eq!(high.hit(at(&high, Sign::Add).unwrap(), b), OverlayHit::Sign(Sign::Add));
        assert_eq!(high.hit(at(&high, Sign::Remove).unwrap(), b), OverlayHit::Sign(Sign::Remove), "an empty lane of two goes");
        assert_eq!((at(&low, Sign::Remove), low.blocks().len()), (None, 1), "one with items stays");
        assert_eq!(low.hit(at(&low, Sign::Eye).unwrap(), b), OverlayHit::Sign(Sign::Eye), "each can be hidden");
        assert_eq!(low.r(0), (Track::Text, 0, 0));
        // A drag's lane by height: above the low lane is the high one.
        assert_eq!((low.lane_at_y(5.0), low.lane_at_y(-5.0), high.lane_at_y(high.height() + 5.0), high.lane_at_y(-50.0)), (0, 1, 0, 1), "none above the top");
    }

    #[test]
    fn a_clips_pieces_get_one_lines_colour_and_a_whole_clip_none() {
        let (mut t, _) = timeline();
        t.blocks[0].cut.origin = Some(7);
        assert_eq!(t.piece_colour(0), None, "its other pieces gone: whole again to the eye");
        t.blocks[2].cut.origin = Some(7);
        t.blocks[1].cut.origin = Some(8);
        assert!(t.piece_colour(0).is_some() && t.piece_colour(0) == t.piece_colour(2));
        assert_eq!(t.piece_colour(1), None);
    }

    #[test]
    fn a_lane_running_past_the_film_shows_a_red_mark_and_a_trim_sign() {
        let b = timeline().1;
        // Text from 2 to 6 s on a film `video` long.
        let lane = |video: f64| {
            let mut t = timeline().0;
            let item = crate::overlay::Item { id: 9, input: "".into(), text: Some(Default::default()), at: 2.0, start: 0.0, end: 4.0, motion: vec![], effects: vec![], bars: None, automation: vec![], kind: None, style: None, group: None };
            t.texts = vec![vec![OverlayBlock { item, label: "hi".into(), thumb: None, frames: vec![] }]];
            t.text_auto = vec![vec![]];
            t.folds.text = false;
            t.video = video;
            OverlayLane(Arc::new(t), Track::Text, 0)
        };
        assert!(lane(6.0).signs().iter().all(|(s, _)| *s != Sign::Trim), "ends with the film: nothing to trim");
        let lane = lane(5.0);
        let trim = lane.signs().into_iter().find(|(s, _)| *s == Sign::Trim).unwrap().1.center();
        assert_eq!((lane.hit(trim, b), lane.past_end()), (OverlayHit::Sign(Sign::Trim), vec![9]));
        assert!(at_film_end(6.0, [2.0, 6.0].into_iter()) && at_film_end(5.0, [6.0].into_iter()), "held at it, or past it");
        assert!(!at_film_end(6.0, [5.9].into_iter()) && !at_film_end(0.0, [3.0].into_iter()), "short of it, or no film");
    }

    #[test]
    fn one_key_is_a_value_with_no_mark() {
        let key = |t| crate::overlay::MotionKey { t, place: Default::default(), ease: Default::default() };
        let lane_with = |motion| {
            let (mut t, _) = timeline();
            let item = crate::overlay::Item { id: 9, input: "logo.png".into(), text: None, at: 2.0, start: 0.0, end: 4.0, motion, effects: vec![], bars: None, automation: vec![], kind: None, style: None, group: None };
            t.overlays = vec![vec![OverlayBlock { item, label: "logo".into(), thumb: None, frames: vec![] }]];
            t.folds.overlay = false;
            OverlayLane(Arc::new(t), Track::Overlay, 0)
        };
        let (_, b) = timeline();
        let at_start = |lane: &OverlayLane| Point::new(lane.0.x(2.0, b), lane.motion_top() + KEYS / 2.0);
        let one = lane_with(vec![key(0.0)]);
        assert_eq!(one.key_at(at_start(&one), b), None, "a slider's value");
        let two = lane_with(vec![key(0.0), key(2.0)]);
        assert!(two.key_at(at_start(&two), b).is_some(), "two animate it");
    }

    #[test]
    fn an_overlay_lane_has_its_own_automation_lanes_with_its_place() {
        use super::auto::LaneHit;
        use super::super::automation_ui::{AutoOn, Param};
        use crate::automation::{AutoClip, AutoPoint};
        let (_, b) = timeline();
        let lane_with = |params: Vec<Param>, effects_open: bool| {
            let (mut t, _) = timeline();
            let x = AutoClip { param: "x".into(), from: 0.0, to: 4.0, points: vec![AutoPoint { t: 1.0, v: 0.25, ease: Default::default() }], follows: None, animation: None };
            let item = crate::overlay::Item { id: 9, input: "logo.png".into(), text: None, at: 2.0, start: 0.0, end: 4.0, motion: vec![], effects: vec![], bars: None, automation: vec![x], kind: None, style: None, group: None };
            t.overlays = vec![vec![OverlayBlock { item, label: "logo".into(), thumb: None, frames: vec![] }]];
            (t.overlay_auto, t.folds.overlay, t.folds.overlay_motion, t.folds.overlay_effects) = (vec![params], false, false, !effects_open);
            OverlayLane(Arc::new(t), Track::Overlay, 0)
        };
        let lane = lane_with(vec![Param::Place(0)], false);
        let lanes = lane.lanes(true);
        assert_eq!((lane.lanes(false).params.len(), lane.height()), (0, lane.0.rows.overlay + EFFECTS + KEYS + AUTO), "its place's lane under its Motion row");
        // The point at its own 1 s, edit 3 s, a quarter across.
        let p = Point::new(lane.0.x(3.0, b), lanes.y(0, &lanes.owners[0].clips[0], 0.25));
        assert!(matches!(lane.hit(p, b), OverlayHit::Auto(true, LaneHit::Point { lane: 0, owner: 0, t }) if t == 1.0));
        assert_eq!(lanes.owners[0].on, AutoOn::Item(9));
        assert_eq!(Param::Place(0).label(0.25), "0.25");
        // An effect's lane open too: Motion moves down under it.
        let lane2 = lane_with(vec![Param::Grade(crate::grade::OPACITY), Param::Place(0)], true);
        assert_eq!(lane2.motion_top(), lane2.0.rows.overlay + EFFECTS + AUTO);
        assert_eq!((lane2.lanes(false).tag(), lane2.lanes(true).tag()), ("▾ Effects".to_owned(), "▾ Motion".to_owned()));
        // A clip's edges snap to its item's, within reach; Shift frees them.
        let (motion, o) = (lane2.lanes(true), &lane2.lanes(true).owners[0]);
        let near = |px: f32| motion.own_time(o, motion.x(o, 4.0, b) - px, b);
        assert_eq!((motion.snapped(o, near(5.0), b, false), motion.snapped(o, near(5.0), b, true)), (4.0, near(5.0)), "onto its end");
        assert_eq!(motion.snapped(o, near(40.0), b, false), near(40.0), "out of reach");
        // Each row's name folds its lanes.
        for motion in [false, true] {
            let lanes = lane2.lanes(motion);
            let p = Point::new(HEAD / 2.0, lanes.row_top + lanes.row_h / 2.0);
            assert!(lanes.on_tag(p), "{motion}: on its tag");
            assert_eq!(lane2.hit(p, b), OverlayHit::LanesFold(motion), "{motion}");
        }
    }

    #[test]
    fn the_transitions_lane_finds_a_zone_its_length_edge_or_room_to_draw() {
        let (mut t, b) = timeline();
        // The overlap of cuts 0 and 1 is 3..4 s; an in edge on cut 2, 7..8 s.
        t.blocks[2].cut.edge_in = Some(crate::project::Edge { look: crate::transition::Look::EdgeBlur, seconds: 1.0, params: Default::default() });
        let y = t.rows.trans_top + t.rows.trans / 2.0;
        let hit = |s: f64| t.hit(Point::new(t.x(s, b), y), b, false, false);
        assert!(matches!(hit(3.5), Hit::Zone { join: 1, side: None }));
        assert!(matches!(hit(3.0), Hit::ZoneEdge { cut: 1, side: None }), "the overlap's start sets its length");
        assert!(matches!(hit(7.5), Hit::Zone { join: 2, side: Some(End::In) }));
        assert!(matches!(hit(8.0), Hit::ZoneEdge { cut: 2, side: Some(End::In) }), "an in's inner side");
        assert!(matches!(hit(5.5), Hit::ZoneDraw));
    }

    #[test]
    fn the_rows_stack_top_to_bottom_at_every_scale() {
        for scale in [0.5, 0.75, 1.0, 2.0, 3.0, 5.0] {
            for framing in [false, true] {
                let r = Rows::new(scale, framing, Folds { effects: false, ..Folds::default() }, 2);
                assert!(r.cuts < r.effects_top && r.effects_top < r.seek_top && r.seek_top < r.sounds_top && r.sounds_top < r.height, "{scale} {framing}: {r:?}");
                assert_eq!(r.keys > 0.0, framing, "the View row only while framing");
                for i in 0..SOUND_LANES {
                    let middle = r.sound_top(i) + r.lane_h(i) / 2.0;
                    assert_eq!(r.sound_at_y(middle), Some(i));
                }
                assert_eq!(r.sound_at_y(r.sounds_top - 1.0), None);
                assert_eq!(r.sound_at_y(r.height - SCROLL + 1.0), None, "the scrollbar isn't a lane");
                assert!(r.on_clip_sound(r.cuts + 1.0) && !r.on_clip_sound(r.trans_top));
                assert!(r.on_transitions(r.trans_top) && !r.on_transitions(r.effects_top) && r.trans_top < r.effects_top);
            }
        }
        // Scaled outside its range, it holds at the ends.
        assert_eq!(Rows::new(10.0, false, Folds::default(), 0).cuts, Rows::new(3.0, false, Folds::default(), 0).cuts);
    }

    #[test]
    fn a_press_finds_the_cut_the_edge_and_the_level_under_it() {
        let (t, b) = timeline();
        let x = |s: f64| t.x(s, b);
        // In the crossfade the incoming cut lies on top.
        assert_eq!(t.block_at(x(3.5), b), Some(1));
        assert_eq!(t.block_at(x(1.0), b), Some(0));
        assert_eq!(t.block_at(x(8.0), b), Some(2));
        // The join at 7 s: the later cut's in edge.
        assert_eq!(t.edge_hit(x(7.0) + 1.0, b), Some((2, true)));
        assert_eq!(t.edge_hit(x(5.0), b), None);
        // Only the selected cut's edges take a press; at the join it's the
        // selected one's, even when the cut after it lies over the join.
        let mut t2 = timeline().0;
        assert_eq!(t2.selected_edge(x(7.0) + 1.0, b), None, "nothing selected: no handles");
        t2.picked = Picked::Cut(1);
        assert_eq!(t2.selected_edge(x(7.0) - 1.0, b), Some((1, false)));
        assert_eq!(t2.selected_edge(x(7.0) + 1.0, b), Some((1, false)), "the selected cut's out edge, not the next one's in");
        // 12 px in from an end is still the edge; a narrow block is split
        // in thirds, so its middle moves it.
        assert_eq!(edge_of(100.0, 300.0, 111.0), Some(true));
        assert_eq!(edge_of(100.0, 300.0, 113.0), None);
        assert_eq!(edge_of(100.0, 130.0, 105.0), Some(true));
        assert_eq!(edge_of(100.0, 130.0, 115.0), None);
        assert_eq!(edge_of(100.0, 130.0, 125.0), Some(false));
        // Markers: in their cut's stretch only, in edit order.
        let mut t3 = timeline().0;
        t3.blocks[2].cut.marks = vec![crate::project::Mark { t: 1.0, note: "late".into() }];
        t3.blocks[0].cut.marks = vec![crate::project::Mark { t: 2.0, note: String::new() }, crate::project::Mark { t: 5.0, note: "past its out".into() }];
        let f = t3.flags(b);
        assert_eq!(f.iter().map(|f| (f.0, f.1)).collect::<Vec<_>>(), [(0, 2.0), (2, 1.0)]);
        assert!((f[1].2 - x(8.0)).abs() < 0.01, "cut 2 starts at 7 s: its 1 s is 8 s");
        assert_eq!((signed(1.24), signed(-0.4), signed(0.0), seconds(4.31), seconds(62.5), dailix_sheet::clock(59.96, 1)), ("+0:01.2".into(), "−0:00.4".into(), "+0:00.0".into(), "4.3 s".into(), "1:02.5".into(), "1:00.0".into()));
        // The level line: y back to dB, every level outside 0 dB's ±1 dB
        // reachable on the narrow clip sound lane too.
        let lane = t.rows.cut_lane();
        for db in [-30.0, -12.0, -3.0, 4.5] {
            assert!((Timeline::volume_db(lane, Timeline::volume_y(lane, db)) - db).abs() < 0.2, "{db}");
        }
        assert_eq!(Timeline::volume_db(lane, Timeline::volume_y(lane, 0.5)), 0.0, "0 dB caught");
        assert_eq!(Timeline::volume_db(lane, lane.0 + lane.1 + 50.0), VOLUME_BOTTOM, "below the lane is off");
    }

    #[test]
    fn a_cuts_volume_line_runs_where_its_sound_does() {
        let (mut t, b) = timeline();
        let ruler = timeline().0;
        let x = |s: f64| ruler.x(s, b);
        // The last cut (7..10 s) with a point at clip time 1 s, its sound
        // cut a second short (an L-cut the other way).
        t.blocks[2].cut.volume = vec![VolumeKey { t: 1.0, volume: 0.0, curve: 0.0 }];
        t.blocks[2].cut.sound_after = -1.0;
        let y = Timeline::volume_y(t.rows.cut_lane(), 0.0);
        assert_eq!(t.on_sound_line(Point::new(x(8.5), y), b), Some(Own::Cut(2)));
        assert_eq!(t.on_sound_line(Point::new(x(9.5), y), b), None, "past its sound's end: no line");
        // Run on half a second before its picture: the line reaches there.
        t.blocks[2].cut.sound_before = 0.5;
        assert_eq!(t.on_sound_line(Point::new(x(6.7), y), b), Some(Own::Cut(2)));
    }

    #[test]
    fn a_press_and_the_pointer_read_one_answer_of_whats_under_it() {
        use mouse::Interaction as I;
        let (mut t, b) = timeline();
        let ruler = timeline().0;
        let x = |s: f64| ruler.x(s, b);
        let at = |t: &Timeline, x: f32, y: f32, ctrl: bool, shift: bool| t.hit(Point::new(x, y), b, ctrl, shift);
        // A cut moves; the selected one's edges trim, Shift on its in edge
        // crossfades (not on the first cut, which has none before it).
        assert_eq!(at(&t, x(1.0), 10.0, false, false), Hit::Cut(0));
        t.picked = Picked::Cut(1);
        assert_eq!(at(&t, x(7.0) - 1.0, 10.0, false, false), Hit::CutEdge { cut: 1, start: false, crossfade: false });
        assert_eq!(at(&t, x(3.0) + 1.0, 10.0, false, true), Hit::CutEdge { cut: 1, start: true, crossfade: true });
        assert_eq!(Hit::CutEdge { cut: 1, start: true, crossfade: true }.pointer(), I::ResizingHorizontally);
        // On Voice: its point grabs, Ctrl takes it away; off the clip,
        // even with Ctrl, a press does nothing and the pointer says so.
        let li = t.sounds.iter().position(|l| l.which == SoundTrack::Voice).unwrap();
        let line = Timeline::volume_y(t.rows.sound_lane(li), 0.0);
        let own = Own::Clip(SoundTrack::Voice, 0);
        assert_eq!(at(&t, x(4.0), line, false, false), Hit::Point { own, key: 0, delete: false });
        assert_eq!(at(&t, x(4.0), line, true, false), Hit::Point { own, key: 0, delete: true });
        assert_eq!(at(&t, x(8.0), line, true, false), Hit::Nothing);
        assert_eq!(Hit::Nothing.pointer(), I::default());
        // Ctrl elsewhere on the clip: a new point, the crosshair.
        let low = t.rows.sound_top(li) + t.rows.lane_h(li) - 2.0;
        assert_eq!(at(&t, x(5.0), low, true, false), Hit::NewPoint(own));
        assert_eq!(Hit::NewPoint(own).pointer(), I::Crosshair);
        // The gap under the marks: the playhead goes there.
        assert_eq!(at(&t, x(5.0), t.rows.seek_top + 1.0, false, false), Hit::Playhead);
        // The scrollbar only takes a press while zoomed in.
        assert_eq!(at(&t, x(5.0), t.rows.height - 1.0, false, false), Hit::Nothing);
    }

    #[test]
    fn a_press_on_a_sound_clip_finds_its_fade_its_point_and_its_line() {
        let (t, b) = timeline();
        let li = t.sounds.iter().position(|l| l.which == SoundTrack::Voice).unwrap();
        let x = |s: f64| t.x(s, b);
        let lane = t.rows.sound_lane(li);
        // Its fade-in handle along the top, where the 1 s fade ends.
        assert_eq!(t.fade_at(li, Point::new(x(3.0), t.rows.sound_top(li) + 4.0), b), Some((0, true)));
        // Two clips meeting at 200 px with no fades: their knobs 16 px apart,
        // not one over the other.
        assert_eq!((fade_knob_x((100.0, 200.0), 200.0, false), fade_knob_x((200.0, 300.0), 200.0, true)), (192.0, 208.0));
        assert_eq!(fade_knob_x((100.0, 200.0), 150.0, false), 150.0, "a longer fade's knob at its end");
        // Its point (file time 3 s is edit time 4 s), and its line.
        let own = Own::Clip(SoundTrack::Voice, 0);
        assert_eq!(t.sound_at(Point::new(x(4.0), Timeline::volume_y(lane, 0.0)), b), Some((own, 0)));
        assert_eq!(t.on_sound_line(Point::new(x(5.0), Timeline::volume_y(lane, 0.0)), b), Some(own));
        assert_eq!(t.on_sound_line(Point::new(x(5.0), Timeline::volume_y(lane, -20.0)), b), None);
        // A new point there: the file's own time.
        let (at, db) = t.own_point(own, Point::new(x(5.0), Timeline::volume_y(lane, -6.0)), b).unwrap();
        assert!((at - 4.0).abs() < 0.02 && (db + 6.0).abs() < 0.2, "{at} {db}");
        // A new point on the clip's own line, in file time, dragged on.
        let mut drag = Drag::None;
        let y = Timeline::volume_y(lane, -6.0);
        let on_clip = t.add_point(&mut drag, own, Point::new(x(5.0), y), b);
        assert!(matches!(on_clip, Some(Message::PointAdd(o, at, db)) if o == own && (at - 4.0).abs() < 0.02 && (db + 6.0).abs() < 0.2));
        assert!(matches!(drag, Drag::Point { key: 1, .. }), "after its point at 3 s");
        // Its level tag: a press starts a drag of its level, a second
        // within a double-click's time puts it back to normal.
        let tag = t.level_tag_at(own, b).expect("room for the tag");
        let on_tag = Point::new(tag.x + 2.0, tag.y + 7.0);
        assert_eq!(t.level_tag_hit(on_tag, b), Some(own));
        let (mut drag, mut last) = (Drag::None, None);
        assert!(matches!(t.tag_press(&mut drag, &mut last, own, on_tag), Some(Message::SelectMusic(SoundTrack::Voice, 0))));
        assert!(matches!(drag, Drag::Level { from: 0.0, .. }));
        assert!(matches!(t.tag_press(&mut drag, &mut last, own, on_tag), Some(Message::Sound(super::super::sound_ui::SoundMsg::Restore(o))) if o == own));
        // Off the clips there's no clip, and its edges are its edges.
        assert_eq!(t.music_at(li, x(8.0), b), None);
        assert_eq!(t.music_edge_at(li, 0, x(6.0) - 1.0, b), Some(false));
    }
}

/// A level tag at `at` (if there's room): dark, white text, as on the cuts.
fn draw_tag(frame: &mut Frame, at: Option<Rectangle>, label: &str) {
    let Some(r) = at else { return };
    frame.fill(&Path::rounded_rectangle(r.position(), r.size(), 3.0.into()), iced::Color::from_rgba(0.0, 0.0, 0.0, 0.7));
    frame.fill_text(Text { content: label.to_owned(), position: Point::new(r.x + 4.0, r.y + r.height / 2.0), color: iced::Color::WHITE, size: 10.0.into(), align_y: Vertical::Center, ..Default::default() });
}

/// A lane's solo and mute buttons, after its name tag (`lane_tag`).
fn listen_buttons(name: &str, mid: f32) -> [Rectangle; 2] {
    let x = PICK + 2.0 + name.chars().count() as f32 * 6.0 + 22.0 + 3.0;
    let b = |x: f32| Rectangle::new(Point::new(x, mid - 7.0), Size::new(14.0, 14.0));
    [b(x), b(x + 16.0)]
}

/// Lane `lane`'s «S» and «M», lit when on: yellow solo, red mute.
fn draw_listen(frame: &mut Frame, name: &str, mid: f32, listen: &super::listen::Listen, lane: usize) {
    let [solo, mute] = listen_buttons(name, mid);
    for (r, label, on, lit) in [(solo, "S", listen.solo[lane], iced::Color::from_rgb(0.95, 0.79, 0.3)), (mute, "M", listen.muted[lane], iced::Color::from_rgb(1.0, 0.3, 0.3))] {
        frame.fill(&Path::rounded_rectangle(r.position(), r.size(), 3.0.into()), if on { lit } else { iced::Color::from_rgba(0.0, 0.0, 0.0, 0.7) });
        let ink = if on { iced::Color::BLACK } else { iced::Color::from_rgba(1.0, 1.0, 1.0, 0.75) };
        frame.fill_text(Text { content: label.into(), position: Point::new(r.x + 3.5, r.y + r.height / 2.0), color: ink, size: 10.0.into(), align_y: Vertical::Center, ..Default::default() });
    }
}

/// A sound lane's colour, as the timeline draws it (the mix check too).
pub(super) fn lane_colour(lane: crate::mixcheck::Lane, theme: &Theme) -> iced::Color {
    match lane {
        crate::mixcheck::Lane::ClipSound => SOUND_LINE,
        crate::mixcheck::Lane::Track(SoundTrack::Music) => theme.extended_palette().success.base.color,
        crate::mixcheck::Lane::Track(SoundTrack::Sfx) => SFX_COLOUR,
        crate::mixcheck::Lane::Track(SoundTrack::Sfx2) => SFX2_COLOUR,
        crate::mixcheck::Lane::Track(SoundTrack::Voice) => VOICE_COLOUR,
    }
}

/// The time ruler over every lane (gap 50, as editors have it on top):
/// seconds marked at a step that suits the zoom, the playhead's head to
/// drag, the mix check's findings along its foot. `large` is the default;
/// the compact one is the old seek bar's height.
pub struct Ruler(pub Arc<Timeline>);

/// The ruler's height, large and compact.
pub const RULER_LARGE: f32 = 28.0;
pub const RULER_COMPACT: f32 = 16.0;

/// Between the major ticks: as many seconds as keep them 80 px apart or
/// more, and how many minor ticks each holds.
fn ruler_step(seconds_per_px: f64) -> (f64, u32) {
    const STEPS: [(f64, u32); 15] = [(0.1, 5), (0.2, 4), (0.5, 5), (1.0, 5), (2.0, 4), (5.0, 5), (10.0, 5), (15.0, 3), (30.0, 6), (60.0, 6), (120.0, 4), (300.0, 5), (600.0, 6), (1800.0, 6), (3600.0, 6)];
    STEPS.into_iter().find(|&(s, _)| s / seconds_per_px >= 80.0).unwrap_or((7200.0, 4))
}

/// A ruler label: «1:05», «1:05.5» under a second's step, «1:02:05» past
/// an hour.
fn ruler_label(t: f64, step: f64) -> String {
    let whole = t.round_ties_even() as u64;
    let (h, m, s) = (whole / 3600, whole / 60 % 60, whole % 60);
    if step < 1.0 {
        let tenth = ((t * 10.0).round() as u64) % 10;
        format!("{}:{:02}.{tenth}", t as u64 / 60, (t as u64) % 60)
    } else if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}

#[derive(Default)]
pub struct RulerState {
    dragging: bool,
}

/// Markers' colour: apart from the playhead's and the lanes'.
const MARK: iced::Color = iced::Color::from_rgb(0.97, 0.40, 0.66);

/// How far either side of a marker's flag a press takes it.
const MARK_REACH: f32 = 7.0;

/// The markers' row over the ruler, open and folded (the user, 2026-11-03:
/// flags on the ruler were covered by the playhead's head).
pub const FLAGS_OPEN: f32 = 24.0;
pub const FLAGS_FOLDED: f32 = 8.0;

/// The markers' row: a flag on each marker's pole, its note beside it,
/// over the ruler where the playhead's head doesn't cover them. A click
/// selects one and puts the playhead there (Del then takes the marker,
/// not the cut), a drag moves it within its cut, a double- or right-click
/// opens its window; the name at the left folds the row to a strip.
pub struct Flags(pub Arc<Timeline>);

#[derive(Default)]
pub struct FlagsState {
    /// A marker being dragged: its cut and its clip time now.
    mark: Option<(usize, f64)>,
    /// The last press on a flag, for a double-click.
    click: Option<(std::time::Instant, usize, f64)>,
    /// `Timeline::drag_epoch` when the press began (Esc drops the drag).
    epoch: u64,
}

impl Flags {
    /// Whether `p` is on the row's name (which folds it).
    fn on_name(p: Point) -> bool {
        p.x <= PICK + 82.0
    }
}

impl canvas::Program<Message> for Flags {
    type State = FlagsState;

    fn draw(&self, _: &FlagsState, renderer: &Renderer, theme: &Theme, bounds: Rectangle, _: mouse::Cursor) -> Vec<Geometry> {
        let t = &self.0;
        let mut frame = Frame::new(renderer, bounds.size());
        let h = bounds.height;
        frame.fill(&Path::rectangle(Point::ORIGIN, bounds.size()), theme.extended_palette().background.weak.color.scale_alpha(0.4));
        let flags = t.flags(bounds);
        let outline = Stroke::default().with_width(1.0).with_color(iced::Color::from_rgba(0.0, 0.0, 0.0, 0.8));
        for (n, &(cut, mt, x, note)) in flags.iter().enumerate() {
            let chosen = t.picked.mark().is_some_and(|(c, m)| c == cut && (m - mt).abs() < crate::model::ops::cuts::SAME_MARK);
            frame.fill(&Path::rectangle(Point::new(x - 0.9, 0.0), Size::new(1.8, h)), MARK);
            if t.folds.marks {
                frame.fill(&Path::rectangle(Point::new(x - 2.5, 0.0), Size::new(5.0, h)), MARK);
                continue;
            }
            // 15 % bigger than they were on the ruler, outlined to stand off.
            let w = 9.5;
            let pennant = Path::new(|p| {
                p.move_to(Point::new(x, 2.0));
                p.line_to(Point::new(x + w, 2.0 + w * 0.6));
                p.line_to(Point::new(x, 2.0 + w * 1.2));
                p.close();
            });
            frame.fill(&pennant, if chosen { iced::Color::WHITE } else { MARK });
            frame.stroke(&pennant, if chosen { Stroke::default().with_width(2.0).with_color(MARK) } else { outline });
            let room = flags.get(n + 1).map_or(bounds.width, |f| f.2) - x - w - 8.0;
            let fits = (room / 7.0).max(0.0) as usize;
            if !note.is_empty() && fits >= 3 {
                let shown: String = if note.chars().count() > fits { note.chars().take(fits - 1).chain(std::iter::once('…')).collect() } else { note.to_owned() };
                let wide = shown.chars().count() as f32 * 6.9 + 8.0;
                frame.fill(&Path::rounded_rectangle(Point::new(x + w + 2.0, h / 2.0 - 8.0), Size::new(wide, 16.0), 3.0.into()), iced::Color::from_rgba(0.0, 0.0, 0.0, 0.65));
                frame.fill_text(Text { content: shown, position: Point::new(x + w + 6.0, h / 2.0), color: MARK, size: 12.5.into(), align_y: Vertical::Center, ..Default::default() });
            }
        }
        draw_head_ground(&mut frame, theme, h);
        head_cell(&mut frame, 0.0, h, MARK);
        if !t.folds.marks {
            lane_tag(&mut frame, "▾ Markers", MARK, h / 2.0);
        } else {
            frame.fill_text(Text { content: "▸ Markers".into(), position: Point::new(PICK + 4.0, h / 2.0), color: MARK, size: 9.0.into(), align_y: Vertical::Center, ..Default::default() });
        }
        draw_snap_line(&mut frame, t, bounds, bounds.height);
        vec![frame.into_geometry()]
    }

    fn update(&self, state: &mut FlagsState, event: &iced::Event, bounds: Rectangle, cursor: mouse::Cursor) -> Option<canvas::Action<Message>> {
        use iced::Event::Mouse;
        let t = &self.0;
        // Esc cancelled the drag in the app: let it go.
        if state.epoch != t.drag_epoch {
            (state.epoch, state.mark) = (t.drag_epoch, None);
        }
        if let Mouse(mouse::Event::WheelScrolled { delta }) = event {
            return wheel(delta, t, cursor, bounds);
        }
        match event {
            Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                let p = cursor.position_in(bounds)?;
                let Some((cut, mt)) = t.flag_at(bounds, p.x) else {
                    return Flags::on_name(p).then(|| canvas::Action::publish(Message::Fold(FoldLane::Marks, !t.folds.marks)).and_capture());
                };
                // Twice on it: its window, to name or delete it.
                let again = state.click.is_some_and(|(at, c, m)| c == cut && m == mt && at.elapsed() < DOUBLE_CLICK);
                state.click = Some((std::time::Instant::now(), cut, mt));
                if again {
                    return Some(canvas::Action::publish(Message::MarkEdit(cut, mt)).and_capture());
                }
                state.mark = Some((cut, mt));
                Some(canvas::Action::publish(Message::MarkSelect(cut, mt)).and_capture())
            }
            Mouse(mouse::Event::CursorMoved { position }) => {
                let (cut, from) = state.mark?;
                let c = t.blocks.get(cut)?;
                let at = t.t(position.x - bounds.x, bounds);
                let snap = t.snap(&[at], t.span / Timeline::width(bounds) as f64, |of| of == Of::Mark(cut));
                let to = c.clip(at + snap.map_or(0.0, |(by, _)| by)).clamp(c.cut.start, c.cut.end);
                state.mark = Some((cut, to));
                Some(canvas::Action::publish(snapped(snap, |_| Message::MarkMove(cut, from, to))).and_capture())
            }
            Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                state.mark.take()?;
                Some(canvas::Action::publish(Message::ScrubDone).and_capture())
            }
            Mouse(mouse::Event::ButtonPressed(mouse::Button::Right)) => {
                let p = cursor.position_in(bounds)?;
                let (cut, mt) = t.flag_at(bounds, p.x)?;
                Some(canvas::Action::publish(Message::MarkEdit(cut, mt)).and_capture())
            }
            _ => None,
        }
    }

    fn mouse_interaction(&self, state: &FlagsState, bounds: Rectangle, cursor: mouse::Cursor) -> mouse::Interaction {
        let Some(p) = cursor.position_in(bounds) else { return mouse::Interaction::default() };
        if state.mark.is_some() {
            mouse::Interaction::Grabbing
        } else if self.0.flag_at(bounds, p.x).is_some() {
            mouse::Interaction::Grab
        } else if Flags::on_name(p) {
            mouse::Interaction::Pointer
        } else {
            mouse::Interaction::default()
        }
    }
}

impl canvas::Program<Message> for Ruler {
    type State = RulerState;

    fn draw(&self, _state: &RulerState, renderer: &Renderer, theme: &Theme, bounds: Rectangle, _: mouse::Cursor) -> Vec<Geometry> {
        let t = &self.0;
        let palette = theme.extended_palette();
        let mut frame = Frame::new(renderer, bounds.size());
        let h = bounds.height;
        let large = h >= RULER_LARGE - 0.5;
        frame.fill(&Path::rectangle(Point::ORIGIN, bounds.size()), palette.background.weak.color.scale_alpha(0.6));
        let per_px = t.span.max(1e-9) / Timeline::width(bounds) as f64;
        let (step, minors) = ruler_step(per_px);
        let ink = palette.background.base.text;
        let first = (t.start / step).floor() * step;
        let mut m = first;
        while m <= t.start + t.span + step {
            let x = t.x(m, bounds);
            frame.fill(&Path::rectangle(Point::new(x, h * 0.45), Size::new(1.0, h * 0.55)), ink.scale_alpha(0.7));
            frame.fill_text(Text { content: ruler_label(m.max(0.0), step), position: Point::new(x + 3.0, if large { 3.0 } else { 1.0 }), color: ink.scale_alpha(0.85), size: (if large { 11.0 } else { 9.0 }).into(), ..Default::default() });
            for k in 1..minors {
                let x = t.x(m + step * k as f64 / minors as f64, bounds);
                frame.fill(&Path::rectangle(Point::new(x, h * 0.75), Size::new(1.0, h * 0.25)), ink.scale_alpha(0.35));
            }
            m += step;
        }
        // Close in, each frame of the cuts in sight: the steps a playhead
        // and a cut move by (gap 13).
        let frame_px = (1.0 / t.fps.max(1.0) / per_px) as f32;
        if frame_px >= 6.0 {
            for c in &t.blocks {
                let (from, to) = (c.from.max(t.start), (c.from + c.len()).min(t.start + t.span));
                let first = (c.clip(from) * t.fps).ceil() as i64;
                let last = (c.clip(to) * t.fps).floor() as i64;
                for k in first..=last {
                    let x = t.x(c.at(k as f64 / t.fps), bounds);
                    frame.fill(&Path::rectangle(Point::new(x, h * 0.85), Size::new(1.0, h * 0.15)), ink.scale_alpha(0.3));
                }
            }
        }
        // Where the video ends, when the music runs on past it.
        if t.duration > t.video + 1e-6 {
            let x = t.x(t.video, bounds);
            frame.fill(&Path::rectangle(Point::new(x, 0.0), Size::new(1.0, h)), ink.scale_alpha(0.5));
        }
        // The range marked (gap 92): a band, its ends marked.
        if let Some((a, b)) = t.range {
            let (l, r) = (t.x(a, bounds), t.x(b, bounds));
            let band = palette.primary.base.color;
            frame.fill(&Path::rectangle(Point::new(l, 0.0), Size::new(r - l, h)), band.scale_alpha(0.25));
            for x in [l, r] {
                frame.fill(&Path::rectangle(Point::new(x - 1.0, 0.0), Size::new(2.0, h)), band);
            }
        }
        // The mix check's findings along its foot: red to fix, yellow a hint.
        for &(from, to, fix) in &t.check_marks {
            let colour = if fix { iced::Color::from_rgb(1.0, 0.3, 0.3) } else { iced::Color::from_rgb(0.95, 0.79, 0.3) };
            let (a, b) = (t.x(from, bounds), t.x(to, bounds).max(t.x(from, bounds) + 3.0));
            frame.fill(&Path::rectangle(Point::new(a, h - 3.0), Size::new(b - a, 3.0)), colour);
        }
        // The markers' poles: their flags fly in the row above (`Flags`),
        // clear of the playhead's head.
        for f in t.flags(bounds) {
            frame.fill(&Path::rectangle(Point::new(f.2 - 0.75, 0.0), Size::new(1.5, h)), MARK.scale_alpha(0.8));
        }
        // The playhead's head: a tab to drag, its line on down the lanes.
        let at = t.x(t.position, bounds);
        let head = Path::new(|p| {
            let w = if large { 6.0 } else { 4.5 };
            p.move_to(Point::new(at - w, 0.0));
            p.line_to(Point::new(at + w, 0.0));
            p.line_to(Point::new(at + w, h * 0.55));
            p.line_to(Point::new(at, h));
            p.line_to(Point::new(at - w, h * 0.55));
            p.close();
        });
        frame.fill(&head, palette.primary.strong.color);
        draw_head_ground(&mut frame, theme, h);
        draw_snap_line(&mut frame, t, bounds, bounds.height);
        vec![frame.into_geometry()]
    }

    fn update(&self, state: &mut RulerState, event: &iced::Event, bounds: Rectangle, cursor: mouse::Cursor) -> Option<canvas::Action<Message>> {
        use iced::Event::Mouse;
        match event {
            Mouse(mouse::Event::WheelScrolled { delta }) => wheel(delta, &self.0, cursor, bounds),
            // The playhead alone (the user, 2026-11-11: a range is marked on
            // the lanes), snapping as on the lanes.
            Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                let p = cursor.position_in(bounds).filter(|p| p.x >= HEAD)?;
                state.dragging = true;
                Some(canvas::Action::publish(self.0.playhead_to(p.x, bounds)).and_capture())
            }
            Mouse(mouse::Event::CursorMoved { position }) if state.dragging => Some(canvas::Action::publish(self.0.playhead_to(position.x - bounds.x, bounds)).and_capture()),
            Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) if state.dragging => {
                state.dragging = false;
                Some(canvas::Action::publish(Message::ScrubDone).and_capture())
            }
            _ => None,
        }
    }

    fn mouse_interaction(&self, state: &RulerState, bounds: Rectangle, cursor: mouse::Cursor) -> mouse::Interaction {
        if state.dragging {
            mouse::Interaction::Grabbing
        } else if cursor.position_in(bounds).is_some() {
            mouse::Interaction::Pointer
        } else {
            mouse::Interaction::default()
        }
    }
}

/// The lanes that fold to a thin row (gap 50: folded by default, the
/// picture and its sound the lanes that matter most).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FoldLane {
    Text,
    Overlay,
    Sfx2,
    /// The markers' row over the ruler.
    Marks,
    /// The transitions lane over the effects row (gap 25f).
    Transitions,
    /// The Effects row's automation lanes (gap 39), the cuts', the
    /// overlays' and the text's.
    Effects,
    /// The cuts' Frame row's lanes (gap 107).
    Frame,
    /// The cuts' Speed row's lane (gap 31e).
    Speed,
    OverlayEffects,
    TextEffects,
    /// Their Motion rows' lanes (place).
    OverlayMotion,
    TextMotion,
}

/// Which of them are folded.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Folds {
    pub text: bool,
    pub overlay: bool,
    pub sfx2: bool,
    pub marks: bool,
    pub transitions: bool,
    pub effects: bool,
    /// The cuts' Frame row's lanes (gap 107).
    pub frame: bool,
    /// The cuts' Speed row's lane (gap 31e).
    pub speed: bool,
    pub overlay_effects: bool,
    pub text_effects: bool,
    pub overlay_motion: bool,
    pub text_motion: bool,
}

impl Default for Folds {
    fn default() -> Self {
        Folds { text: true, overlay: true, sfx2: true, marks: false, transitions: false, effects: true, frame: true, speed: true, overlay_effects: true, text_effects: true, overlay_motion: true, text_motion: true }
    }
}

impl Folds {
    pub fn set(&mut self, lane: FoldLane, folded: bool) {
        *match lane {
            FoldLane::Text => &mut self.text,
            FoldLane::Overlay => &mut self.overlay,
            FoldLane::Sfx2 => &mut self.sfx2,
            FoldLane::Marks => &mut self.marks,
            FoldLane::Transitions => &mut self.transitions,
            FoldLane::Effects => &mut self.effects,
            FoldLane::Frame => &mut self.frame,
            FoldLane::Speed => &mut self.speed,
            FoldLane::OverlayEffects => &mut self.overlay_effects,
            FoldLane::TextEffects => &mut self.text_effects,
            FoldLane::OverlayMotion => &mut self.overlay_motion,
            FoldLane::TextMotion => &mut self.text_motion,
        } = folded;
    }
}

/// A folded lane's height.
const FOLDED: f32 = 18.0;

/// Where a lane's name tag is (`lane_tag`), centred on `mid`: a click
/// there folds or opens a foldable lane.
fn fold_tag(name: &str, mid: f32) -> Rectangle {
    Rectangle::new(Point::new(PICK + 2.0, mid - 7.5), Size::new(name.chars().count() as f32 * 6.0 + 22.0, 15.0))
}
