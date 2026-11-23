//! What lies over the edit's picture at a moment: its layers (the layers
//! refactor, before gap 25d's stingers draw). The export
//! (`overlay::Overlays`) and the player (`player/overlay_ui.rs`) both ask
//! `layers_at` and only turn each layer's source into pixels and draw
//! it, so a new kind of layer is added here once, not in each.

use crate::grade::Grade;
use crate::overlay::{Lane, Spot};
use crate::project::Id;
use std::path::PathBuf;

/// How a layer lies over what's under it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize, schemars::JsonSchema, clap::ValueEnum)]
#[serde(rename_all = "snake_case")]
pub enum Blend {
    /// Over it by its own transparency.
    #[default]
    Normal,
    /// Lightens only: black leaves what's under it as it is (light leaks,
    /// flashes; most stinger packs are shot on black).
    Screen,
    /// Over it, its dark parts clear by their brightness.
    BlackClear,
}

impl Blend {
    pub const ALL: [Blend; 3] = [Blend::Normal, Blend::Screen, Blend::BlackClear];

    pub fn name(self) -> &'static str {
        match self {
            Blend::Normal => "normal",
            Blend::Screen => "screen",
            Blend::BlackClear => "black clear",
        }
    }

    /// The layer's colour `c` (straight, 0..1) with strength `a` over
    /// `under`: the one rule `overlay::composite` keeps and `overlay.wgsl`
    /// follows. Black clear's strength is `a` times `c`'s brightness.
    pub fn over(self, c: [f64; 3], a: f64, under: [f64; 3]) -> [f64; 3] {
        match self {
            Blend::Normal => [0, 1, 2].map(|k| c[k] * a + under[k] * (1.0 - a)),
            Blend::Screen => [0, 1, 2].map(|k| under[k] + c[k] * a * (1.0 - under[k])),
            Blend::BlackClear => Blend::Normal.over(c, a * luma(c), under),
        }
    }
}

/// A colour's brightness (Rec. 709 weights), as `overlay.wgsl` has it.
pub fn luma(c: [f64; 3]) -> f64 {
    0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2]
}

/// Whose layer it is: what made it, so its pixels (a still loaded, a
/// video's feed) are kept for it while it shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Owner {
    /// An item on an overlay or text lane.
    Item(Id),
    /// The stinger on the join before cut `Id` (gap 25d).
    Stinger(Id),
}

/// Where a layer's pixels come from.
#[derive(Clone, Debug, PartialEq)]
pub enum Source {
    /// A still picture (a file, a text drawn, bars), by `Item::key`.
    Still(String),
    /// A video's frame at its own time `at`, dressed as `dress` says.
    Video { file: PathBuf, at: f64, dress: Option<crate::dress::Kind> },
}

/// What keeps a video's feed: its owner, file and dress. A change of any
/// is another feed.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct FeedKey {
    pub owner: Owner,
    pub file: PathBuf,
    pub dress: Option<crate::dress::Kind>,
}

/// One layer at a moment: its owner, its source, where and graded how it
/// draws (bars draw twice), and its style look at its own time.
#[derive(Clone, Debug)]
pub struct Layer {
    pub owner: Owner,
    pub source: Source,
    pub spots: Vec<(Spot, Grade)>,
    pub style: Option<(crate::transition::Spec, f32)>,
    pub blend: Blend,
}

impl Layer {
    /// Its video's feed key, if it's a video.
    pub fn feed(&self) -> Option<FeedKey> {
        match &self.source {
            Source::Video { file, dress, .. } => Some(FeedKey { owner: self.owner, file: file.clone(), dress: *dress }),
            Source::Still(_) => None,
        }
    }
}

/// What can lie over an edit's picture: its shown lanes (lowest first)
/// and its stingers. Built once by `of`, for the export, the previews
/// and the player alike.
#[derive(Default)]
pub struct Over<'a> {
    pub lanes: Vec<&'a Lane>,
    pub stingers: Vec<crate::stinger::Placed>,
}

impl<'a> Over<'a> {
    pub fn of(p: &'a crate::project::Project) -> Over<'a> {
        Over { lanes: p.shown_lanes().collect(), stingers: p.stingers() }
    }

    /// Whether anything lies over the picture at edit time `t`.
    pub fn any_at(&self, t: f64) -> bool {
        self.stingers.iter().any(|s| s.at(t)) || self.lanes.iter().any(|l| l.at(t).is_some())
    }
}

/// The layers at edit time `t`, lowest first: the stingers right over
/// the picture (a title stays over a flash), then each lane's item
/// showing there, a video at its own time.
pub fn layers_at(over: &Over, t: f64) -> Vec<Layer> {
    let stingers = over.stingers.iter().filter(|s| s.at(t)).map(|s| Layer {
        owner: Owner::Stinger(s.cut),
        source: Source::Video { file: s.stinger.file.clone(), at: s.own_time(t), dress: None },
        // The whole frame, as a picture fitted to it is.
        spots: vec![(Spot::Placed(crate::overlay::Place::default()), Grade::default())],
        style: None,
        blend: s.stinger.blend,
    });
    let items = over.lanes.iter().filter_map(|lane| lane.at(t).map(|(_, item)| item)).map(|item| {
        let source = if item.is_video() { Source::Video { file: item.input.clone(), at: item.local(t), dress: item.kind } } else { Source::Still(item.key()) };
        let style = item.style.as_ref().map(|s| (s.spec(), item.local(t) as f32));
        Layer { owner: Owner::Item(item.id), source, spots: crate::overlay::spots(item, t), style, blend: Blend::Normal }
    });
    stingers.chain(items).collect()
}

/// The video feeds layers want: each one's key and its own time.
pub fn feeds_wanted(layers: &[Layer]) -> Vec<(FeedKey, f64)> {
    layers
        .iter()
        .filter_map(|l| match &l.source {
            Source::Video { at, .. } => Some((l.feed()?, *at)),
            Source::Still(_) => None,
        })
        .collect()
}

/// `feeds` kept only for the keys wanted now: those no longer showing let
/// go (their decoders stop).
pub fn keep_feeds<F>(feeds: &mut std::collections::HashMap<FeedKey, F>, wanted: &[(FeedKey, f64)]) {
    feeds.retain(|k, _| wanted.iter().any(|(w, _)| w == k));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::overlay::Item;

    fn item(id: Id, input: &str, at: f64, start: f64, end: f64) -> Item {
        Item { id, input: input.into(), text: None, at, start, end, motion: vec![], effects: vec![], bars: None, automation: vec![], kind: None, style: None, group: None }
    }

    #[test]
    fn the_layers_at_a_time_are_the_items_showing_there_lowest_first() {
        let low = Lane { items: vec![item(1, "logo.png", 0.0, 0.0, 10.0)], ..Default::default() };
        let high = Lane { items: vec![item(2, "village.mp4", 4.0, 2.0, 6.0)], ..Default::default() };
        let over = Over { lanes: vec![&low, &high], stingers: vec![] };
        let at = |t: f64| layers_at(&over, t);
        assert_eq!(at(1.0).len(), 1, "the video starts at 4 s");
        let both = at(5.0);
        assert_eq!(both.iter().map(|l| l.owner).collect::<Vec<_>>(), [Owner::Item(1), Owner::Item(2)]);
        assert!(matches!(&both[0].source, Source::Still(k) if k.starts_with("file:logo.png")));
        // The video at its own time: 1 s in from its start at 2 s.
        assert_eq!(both[1].source, Source::Video { file: "village.mp4".into(), at: 3.0, dress: None });
        assert_eq!(feeds_wanted(&both), [(FeedKey { owner: Owner::Item(2), file: "village.mp4".into(), dress: None }, 3.0)]);
    }

    #[test]
    fn each_blend_lies_over_as_it_says() {
        let (white, grey, black) = ([1.0; 3], [0.5; 3], [0.0; 3]);
        assert_eq!(Blend::Normal.over(white, 0.5, black), [0.5; 3]);
        // Screen: black adds nothing; white over grey at full strength is white.
        assert_eq!(Blend::Screen.over(black, 1.0, grey), grey);
        assert_eq!(Blend::Screen.over(white, 1.0, grey), white);
        // Black clear: black is clear, white is over.
        assert_eq!(Blend::BlackClear.over(black, 1.0, grey), grey);
        assert_eq!(Blend::BlackClear.over(white, 1.0, grey), white);
    }

    #[test]
    fn a_stinger_lies_lowest_over_its_join_at_its_own_time() {
        use crate::stinger::{Placed, Stinger};
        let title = Lane { items: vec![item(1, "title.png", 0.0, 0.0, 60.0)], ..Default::default() };
        let leak = Stinger { file: "leaks.mp4".into(), start: 10.0, end: 12.0, cut_at: 0.8, blend: Blend::Screen, level: 0.0, sound: true, muted: false };
        let over = Over { lanes: vec![&title], stingers: vec![Placed { cut: 5, join: 30.0, stinger: leak, fits: Ok(()) }] };
        assert_eq!(layers_at(&over, 29.0).len(), 1, "it starts 0.8 s before the join");
        let both = layers_at(&over, 30.0);
        assert_eq!(both.iter().map(|l| l.owner).collect::<Vec<_>>(), [Owner::Stinger(5), Owner::Item(1)]);
        assert_eq!((both[0].source.clone(), both[0].blend), (Source::Video { file: "leaks.mp4".into(), at: 10.8, dress: None }, Blend::Screen));
        assert!(over.any_at(31.1) && layers_at(&over, 31.3).len() == 1, "it ends 1.2 s after");
    }

    #[test]
    fn feeds_not_wanted_now_are_let_go() {
        let key = |id| FeedKey { owner: Owner::Item(id), file: "v.mp4".into(), dress: None };
        let mut feeds = std::collections::HashMap::from([(key(1), ()), (key(2), ())]);
        keep_feeds(&mut feeds, &[(key(2), 0.0)]);
        assert_eq!(feeds.keys().cloned().collect::<Vec<_>>(), [key(2)]);
    }
}
