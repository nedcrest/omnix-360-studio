//! What lies over the edit's picture at a moment: its layers (the layers
//! refactor, before gap 25d's stingers draw). The export
//! (`overlay::Overlays`) and the player (`player/overlay_ui.rs`) both ask
//! `layers_at` and only turn each layer's source into pixels and draw
//! it, so a new kind of layer is added here once, not in each.

use crate::grade::Grade;
use crate::overlay::{Lane, Spot};
use crate::project::Id;
use std::path::PathBuf;

/// Whose layer it is: what made it, so its pixels (a still loaded, a
/// video's feed) are kept for it while it shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Owner {
    /// An item on an overlay or text lane.
    Item(Id),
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

/// The layers at edit time `t` of `lanes` (lowest first): each item
/// showing there, a video at its own time.
pub fn layers_at<'a>(lanes: impl IntoIterator<Item = &'a Lane>, t: f64) -> Vec<Layer> {
    lanes
        .into_iter()
        .filter_map(|lane| lane.at(t).map(|(_, item)| item))
        .map(|item| {
            let source = if item.is_video() { Source::Video { file: item.input.clone(), at: item.local(t), dress: item.kind } } else { Source::Still(item.key()) };
            let style = item.style.as_ref().map(|s| (s.spec(), item.local(t) as f32));
            Layer { owner: Owner::Item(item.id), source, spots: crate::overlay::spots(item, t), style }
        })
        .collect()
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
        let at = |t: f64| layers_at([&low, &high], t);
        assert_eq!(at(1.0).len(), 1, "the video starts at 4 s");
        let both = at(5.0);
        assert_eq!(both.iter().map(|l| l.owner).collect::<Vec<_>>(), [Owner::Item(1), Owner::Item(2)]);
        assert!(matches!(&both[0].source, Source::Still(k) if k.starts_with("file:logo.png")));
        // The video at its own time: 1 s in from its start at 2 s.
        assert_eq!(both[1].source, Source::Video { file: "village.mp4".into(), at: 3.0, dress: None });
        assert_eq!(feeds_wanted(&both), [(FeedKey { owner: Owner::Item(2), file: "village.mp4".into(), dress: None }, 3.0)]);
    }

    #[test]
    fn feeds_not_wanted_now_are_let_go() {
        let key = |id| FeedKey { owner: Owner::Item(id), file: "v.mp4".into(), dress: None };
        let mut feeds = std::collections::HashMap::from([(key(1), ()), (key(2), ())]);
        keep_feeds(&mut feeds, &[(key(2), 0.0)]);
        assert_eq!(feeds.keys().cloned().collect::<Vec<_>>(), [key(2)]);
    }
}
