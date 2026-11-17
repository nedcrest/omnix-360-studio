//! Overlays and text in the player: their pictures read or drawn for the
//! view, the Text group's words kept in step, what draws over the picture,
//! the on-screen handles, and their blocks on the timeline.

use std::path::PathBuf;
use super::*;
use crate::model::ops::items::ItemOp;
use crate::model::ops::{End, Op};

/// A small picture of an overlay for its timeline block: 48 px high,
/// over a dark checker so transparency shows.
pub(super) fn overlay_thumb(picture: &crate::overlay::Picture) -> timeline::Thumb {
    let h = 48usize;
    let w = (picture.width * h / picture.height.max(1)).clamp(1, 4 * h);
    let mut rgba = Vec::with_capacity(w * h * 4);
    for y in 0..h {
        for x in 0..w {
            let (sx, sy) = (x * picture.width / w, y * picture.height / h);
            let p = &picture.rgba[(sy * picture.width + sx) * 4..][..4];
            let under = if (x / 6 + y / 6) % 2 == 0 { 60.0 } else { 90.0 };
            let a = p[3] as f32 / 255.0;
            rgba.extend([0, 1, 2].map(|c| (p[c] as f32 + under * (1.0 - a)).min(255.0) as u8));
            rgba.push(255);
        }
    }
    timeline::Thumb { image: iced::widget::image::Handle::from_rgba(w as u32, h as u32, rgba), aspect: w as f32 / h as f32 }
}

/// How long a video item showing its file from `start` (to `end` now)
/// may be: to its file's end; while the file's length isn't known, no
/// longer than it is (gap 4).
fn video_room(file_length: Option<f64>, start: f64, end: f64) -> f64 {
    file_length.map_or(end - start, |l| l - start)
}

impl App {
    /// Starts getting each overlay picture the edit uses that isn't ready
    /// yet, at the view's quality: a file read (4096 px on its long side at
    /// most), text drawn (for a 1440 px high frame). Those no longer used
    /// (text since retyped) are let go.
    pub(super) fn load_overlay_pictures(&mut self) -> Task<Message> {
        let mut tasks = Vec::new();
        // A video's frames come from its feed (`video_frames`), not a picture.
        let items: Vec<_> = self.edit.lanes().flat_map(|l| &l.items).filter(|i| !i.is_video()).cloned().collect();
        let keys: std::collections::HashSet<String> = items.iter().map(crate::overlay::Item::key).collect();
        self.overlay_pictures.retain(|k, _| keys.contains(k));
        self.overlay_thumbs.retain(|k, _| keys.contains(k));
        for item in items {
            let key = item.key();
            if self.overlay_pictures.contains_key(&key) {
                continue;
            }
            self.overlay_pictures.insert(key.clone(), None);
            tasks.push(Task::perform(
                blocking(move || item.picture(4096, 1440).map(|(p, missing)| (Arc::new(p), missing)).map_err(|e| format!("{e:#}"))),
                move |r| Message::OverlayPicture(key.clone(), r),
            ));
        }
        Task::batch(tasks)
    }

    /// Fills the panel's text box with the selected text overlay's words
    /// when the selection moves to another one.
    pub(super) fn settle_text(&mut self) {
        let words = self.selection.item(&self.edit).and_then(|r| self.edit.item(r)?.text.as_ref().map(|t| (r, t.content.clone())));
        match words {
            Some((i, content)) if self.text_of != Some(i) || self.text_content.text().trim_end_matches('\n') != content => {
                self.text_content = iced::widget::text_editor::Content::with_text(&content);
                self.text_of = Some(i);
            }
            Some(_) => {}
            None => self.text_of = None,
        }
    }

    /// The overlays showing at the playhead, lowest first: the layers the
    /// export burns in (`layers::layers_at`), their pixels from the
    /// pictures loaded and the video feeds.
    pub(super) fn overlay_draws(&self) -> Vec<gpu::OverlayDraw> {
        use crate::layers::Source;
        let t = self.position();
        let black = self.edit.fades.black(t, self.edit.duration());
        let layers = crate::layers::layers_at(&crate::layers::Over::of(&self.edit), t);
        let videos = self.video_frames(&layers);
        layers
            .into_iter()
            .filter_map(|layer| {
                let (id, picture) = match &layer.source {
                    Source::Still(key) => self.overlay_pictures.get(key)?.clone()?,
                    Source::Video { .. } => videos.get(&layer.feed()?)?.clone(),
                };
                let (style, blend) = (layer.style, layer.blend);
                Some(layer.spots.into_iter().map(move |(spot, grade)| gpu::OverlayDraw { id, picture: picture.clone(), spot, grade, black, style, blend }))
            })
            .flatten()
            .collect()
    }

    /// The video layers' frames: each one's feed asked for its frame at
    /// its own time (started if new; those no longer showing stopped),
    /// and the last frame each has made, by feed.
    fn video_frames(&self, layers: &[crate::layers::Layer]) -> std::collections::HashMap<crate::layers::FeedKey, (u64, Arc<crate::overlay::Picture>)> {
        const FPS: f64 = 30.0;
        let wanted = crate::layers::feeds_wanted(layers);
        let mut feeds = self.overlay_videos.borrow_mut();
        crate::layers::keep_feeds(&mut feeds, &wanted);
        let mut frames = std::collections::HashMap::new();
        for (key, at) in wanted {
            let live = feeds.entry(key.clone()).or_insert_with(|| crate::overlay_video::Live::start(key.file.clone(), (1280, 720), FPS, key.dress));
            live.ask(at, FPS);
            if let Some(f) = live.latest() {
                frames.insert(key, f);
            }
        }
        frames
    }

    /// Whether a video item's frame is on its way: the window draws on
    /// till it's in.
    pub(super) fn overlay_videos_waiting(&self) -> bool {
        self.overlay_videos.borrow().values().any(crate::overlay_video::Live::waiting)
    }

    /// The overlays showing at the playhead for the view's handles, while
    /// paused (playing, a drag would fight the motion keyframes).
    pub(super) fn overlay_handles(&self) -> handles::Handles {
        let t = self.position();
        let playing = self.playing();
        let items = self
            .edit
            .shown_lane_refs()
            .filter(|_| !playing)
            .filter_map(|(track, l, lane)| {
                // Bars have no place to drag.
                let (i, item) = lane.at(t).filter(|(_, it)| it.bars.is_none())?;
                // A video's from its feed: its last frame has its shape.
                let (_, picture) = if item.is_video() { self.overlay_videos.borrow().iter().find(|(k, _)| k.owner == crate::layers::Owner::Item(item.id))?.1.latest()? } else { self.overlay_pictures.get(&item.key())?.clone()? };
                Some(((track, l, i), crate::overlay::look(item, t).0, picture))
            })
            .collect();
        handles::Handles { items, selected: self.selection.item(&self.edit) }
    }

    /// Which lane of `track` something added goes on (gap 70): the
    /// selected item's, if it's on that track, else the active one.
    pub(super) fn adding_lane(&self, track: crate::overlay::Track) -> usize {
        let active = active_lane(&self.active_lanes, track, self.shown_lanes(track));
        self.selection.item(&self.edit).filter(|r| r.0 == track).map_or(active, |r| r.1)
    }

    /// The selected item onto the lane above (`up`; a new one on top from
    /// the top lane) or below, where it fits nearest its time: one step.
    pub(super) fn item_to_lane(&mut self, up: bool) {
        let Some((track, l, i)) = self.selection.item(&self.edit) else { return };
        let Some(it) = self.edit.lane(track, l).and_then(|lane| lane.items.get(i)) else { return };
        let (item, at) = (it.id, it.at);
        let Some(to) = (if up { Some(l + 1) } else { l.checked_sub(1) }) else { return };
        self.edit.begin();
        if to == self.edit.track_lanes(track).len() {
            self.op(Op::Item(ItemOp::AddLane { track }));
        }
        self.op(Op::Item(ItemOp::Move { item, at, lane: Some(to) }));
        self.edit.commit();
    }

    /// Picture `path` onto lane `lane` of the overlay track at edit time
    /// `at`, where it fits nearest (gap 91). From outside the project's
    /// folder it's copied into its pictures first, as the bin copies.
    pub(super) fn drop_picture(&mut self, path: PathBuf, lane: usize, at: f64) {
        let into = self.project_root().filter(|_| !self.inside_project(&path)).and_then(|r| super::bin_view::folder_for(&r, super::bin::Kind::Picture, None));
        let input = match into {
            Some(dir) => match super::bin_view::copy_in(&path, &dir) {
                Ok(copied) => copied,
                Err(e) => {
                    self.error = Some(e);
                    return;
                }
            },
            None => path,
        };
        self.folds.overlay = false;
        if let Some(id) = self.op(Op::Item(ItemOp::AddPictures { inputs: vec![input], at, len: ffmpeg::PICTURE_SECONDS, lane })).and_then(|o| o.made) {
            self.selection = Selection::Item(id);
            self.active_lanes[crate::overlay::Track::Overlay.index()] = lane;
        }
    }

    /// How many lanes `track` shows: its own, one at least.
    pub(super) fn shown_lanes(&self, track: crate::overlay::Track) -> usize {
        self.edit.track_lanes(track).len().max(1)
    }

    /// The timeline's blocks for each lane of `track`, the lowest first.
    pub(super) fn track_blocks(&self, track: crate::overlay::Track) -> Vec<Vec<timeline::OverlayBlock>> {
        (0..self.shown_lanes(track)).map(|l| self.overlay_blocks(track, l)).collect()
    }

    /// The automation lanes of each lane of `track`.
    pub(super) fn lanes_of_track(&self, track: crate::overlay::Track) -> Vec<Vec<super::automation_ui::Param>> {
        (0..self.shown_lanes(track)).map(|l| self.lanes_of(super::automation_ui::LaneOf::Track(track, l))).collect()
    }

    /// A video overlay slipped, or its file read (gap 4).
    fn on_overlay_video(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::OverlaySlip(r, start) => {
                // Not till its file's length is read (audit: it slipped past
                // the end of a file that failed to read).
                if let Some((item, len, most)) = self.edit.item(r).and_then(|it| Some((it.id, it.end - it.start, self.file_length(&it.input)?))) {
                    self.edit.begin();
                    self.op(Op::Item(ItemOp::Slip { item, start: start.clamp(0.0, (most - len).max(0.0)), most }));
                }
            }
            Message::OverlayVideoLoaded(read) => {
                let read = Arc::try_unwrap(read).unwrap_or_else(|a| (*a).clone());
                match read {
                    Ok(media) => {
                        self.overlay_video_loading.remove(&media.input);
                        if !self.library.iter().any(|m| m.input == media.input) {
                            return self.take_in(media);
                        }
                    }
                    Err(e) => self.error = Some(format!("Couldn't read a video on the overlay lane: {e}")),
                }
            }
            _ => {}
        }
        Task::none()
    }

    /// The timeline's blocks for lane `l` of `track`: a video's with its
    /// file's frames and length (gap 4).
    pub(super) fn overlay_blocks(&self, track: crate::overlay::Track, l: usize) -> Vec<timeline::OverlayBlock> {
        self.edit.lane(track, l).map_or_else(Vec::new, |lane| {
            lane.items
                .iter()
                .map(|it| {
                    let frames = if it.is_video() { self.thumbs.get(&it.input).cloned().unwrap_or_default() } else { Vec::new() };
                    timeline::OverlayBlock { item: it.clone(), label: it.name(), thumb: self.overlay_thumbs.get(&it.key()).cloned(), frames }
                })
                .collect()
        })
    }

    /// A video overlay's file's length, once read.
    fn file_length(&self, input: &std::path::Path) -> Option<f64> {
        self.library.iter().find(|m| m.input == input).map(|m| m.duration)
    }

    /// Reads the video overlays' files not read yet, into the library: their
    /// lengths for trimming and slipping, their frames for the blocks.
    pub(super) fn load_overlay_videos(&mut self) -> Task<Message> {
        let todo: Vec<std::path::PathBuf> = self.edit.lanes().flat_map(|l| &l.items).filter(|i| i.is_video()).map(|i| i.input.clone()).filter(|p| !self.library.iter().any(|m| &m.input == p) && !self.overlay_video_loading.contains(p)).collect();
        let tasks = todo.into_iter().map(|path| {
            self.overlay_video_loading.insert(path.clone());
            let opts = self.opts.clone();
            Task::perform(blocking(move || Media::load(path, &opts, &|_| {}).map_err(|e| format!("{e:#}"))), |r| Message::OverlayVideoLoaded(Arc::new(r)))
        });
        Task::batch(tasks.collect::<Vec<_>>())
    }
}

impl App {
    /// Overlays and text: this area's messages, as `handle` passes them on.
    pub(super) fn on_overlay_ui(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::AddOverlay => return pick_overlays(self.project.as_deref()),
            Message::OverlayPicked(paths) if !paths.is_empty() => {
                // Folded, the lane opens to show what came.
                self.folds.overlay = false;
                // One after another from the playhead, each where it fits.
                self.add_item(ItemOp::AddPictures { inputs: paths, at: self.position(), len: ffmpeg::PICTURE_SECONDS, lane: self.adding_lane(crate::overlay::Track::Overlay) });
            }
            Message::OverlayPicked(_) => {}
            Message::OverlaySelect(i) => {
                // Typing in another overlay is a change of its own for undo.
                self.edit.commit();
                match i {
                    Some(r) => {
                        self.pick(Selection::item_at(&self.edit, r));
                        self.active_lanes[r.0.index()] = r.1;
                    }
                    // An empty spot on its lane: only an item lets go.
                    None if self.selection.item(&self.edit).is_some() => self.selection = Selection::None,
                    None => {}
                }
            }
            m @ (Message::LaneAdd(_) | Message::LaneRename(..) | Message::LaneName(..) | Message::LaneHide(..) | Message::LaneSync(..) | Message::LaneActive(..) | Message::LaneRemove(..)) => return self.on_lane(m),
            Message::OverlayToLane(r, at, lane) => {
                if let Some(item) = self.edit.item(r).map(|it| it.id) {
                    self.op(Op::Item(ItemOp::Move { item, at, lane: Some(lane) }));
                    self.active_lanes[r.0.index()] = lane;
                }
                // The drag ends as any does: one step, the snap line gone
                // (audit A12).
                return self.update(Message::ScrubDone);
            }
            Message::OverlayMove(r, at) => {
                if let Some((item, was)) = self.edit.item(r).map(|it| (it.id, it.at)) {
                    self.edit.begin();
                    if self.moving_with(item).is_some() {
                        self.shift_picked(at - was);
                    } else {
                        self.op(Op::Item(ItemOp::Move { item, at, lane: None }));
                    }
                }
            }
            Message::OverlayTrim(r, start, t) => {
                if let Some(it) = self.edit.item(r) {
                    let most = if it.is_video() { video_room(self.file_length(&it.input), it.start, it.end) } else { ffmpeg::PICTURE_MOST };
                    let item = it.id;
                    self.edit.begin();
                    self.op(Op::Item(ItemOp::Trim { item, end: if start { End::In } else { End::Out }, t, most }));
                }
            }
            m @ (Message::OverlaySlip(..) | Message::OverlayVideoLoaded(_)) => return self.on_overlay_video(m),
            Message::OverlayJump(at) => {
                self.follow = true;
                if let Some((i, t)) = self.edit.locate(at) {
                    self.goto(i, t, false);
                }
            }
            Message::OverlayKeyMove(r, effects, key, t) => self.overlay_key_move(r, effects, key, t),
            Message::OverlayPicture(key, read) => self.overlay_picture(key, read),
            Message::AddText => {
                self.folds.text = false;
                self.add_item(ItemOp::AddText { text: Default::default(), at: self.position(), len: ffmpeg::PICTURE_SECONDS, lane: self.adding_lane(crate::overlay::Track::Text) });
                // Its words and look are set in the Effects panel, open now.
                self.text_of = None;
                self.side = Some(super::Side::Effects);
            }
            // Ten seconds of them, selected: their ratio, slide and colour
            // in the Effects panel.
            Message::AddBars => {
                self.folds.overlay = false;
                self.add_item(ItemOp::AddBars { bars: Default::default(), at: self.position(), len: 10.0, lane: self.adding_lane(crate::overlay::Track::Overlay) });
            }
            _ => {}
        }
        Task::none()
    }

    /// A track's lanes (gap 70, 97): one added on top, named, hidden,
    /// made the one new things go on, removed.
    fn on_lane(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::LaneAdd(track) => {
                self.op(Op::Item(ItemOp::AddLane { track }));
                self.active_lanes[track.index()] = self.edit.track_lanes(track).len() - 1;
            }
            Message::LaneSync(track, lane, on) => {
                self.sound_menu = None;
                self.op(Op::Item(ItemOp::LaneSync { track, lane, on }));
            }
            Message::LaneRename(track, lane) => {
                self.sound_menu = None;
                let now = self.edit.lane(track, lane).and_then(|l| l.name.clone()).unwrap_or_default();
                return self.ask(super::ask::Ask {
                    title: "Lane name".to_owned(),
                    text: "What's on it: «Subtitles», «Place names»… Empty gives back its number.".to_owned(),
                    answers: vec![("Name it".to_owned(), Message::LaneName(track, lane, String::new()))],
                    cancel: Message::AskClosed,
                    field: Some(now),
                });
            }
            Message::LaneName(track, lane, name) => {
                self.op(Op::Item(ItemOp::LaneName { track, lane, name: Some(name) }));
            }
            Message::LaneHide(track, lane, hidden) => {
                self.op(Op::Item(ItemOp::LaneHidden { track, lane, hidden }));
            }
            Message::LaneActive(track, lane) => {
                self.active_lanes[track.index()] = lane;
                if self.selection.item(&self.edit).is_some() {
                    self.selection = Selection::None;
                }
            }
            Message::LaneRemove(track, lane) => self.remove_lane(track, lane),
            _ => {}
        }
        Task::none()
    }

    /// Lane `lane` of `track` removed (an empty one), and what points at a
    /// lane following the lanes down (audit A5).
    fn remove_lane(&mut self, track: crate::overlay::Track, lane: usize) {
        if self.op(Op::Item(ItemOp::RemoveLane { track, lane })).is_none() {
            return;
        }
        let active = &mut self.active_lanes[track.index()];
        *active = after_removing(*active, lane).unwrap_or(lane.saturating_sub(1));
        self.extra_lanes = std::mem::take(&mut self.extra_lanes)
            .into_iter()
            .filter_map(|(of, p)| match of {
                super::automation_ui::LaneOf::Track(t, l) if t == track => after_removing(l, lane).map(|l| (super::automation_ui::LaneOf::Track(t, l), p)),
                _ => Some((of, p)),
            })
            .collect();
    }

    /// Added by `op` (pictures, text, bars) and selected.
    /// A video's span (its own times) over the picture at the playhead,
    /// on the overlay lane in use (gap 4); refused ops say why.
    pub(super) fn over_picture(&mut self, input: std::path::PathBuf, (start, end): (f64, f64)) {
        self.folds.overlay = false;
        let op = ItemOp::AddVideo { input, at: self.position(), start, end, lane: self.adding_lane(crate::overlay::Track::Overlay) };
        self.add_item(op);
    }

    fn add_item(&mut self, op: ItemOp) {
        if let Some(id) = self.op(Op::Item(op)).and_then(|o| o.made) {
            self.selection = Selection::Item(id);
        }
    }

    /// A picture read or drawn for overlay `key`, kept for the view and its
    /// thumbnail; a text's missing font said.
    fn overlay_picture(&mut self, key: String, read: Result<(Arc<crate::overlay::Picture>, Option<String>), String>) {
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
        match read {
            Ok((picture, missing)) => {
                if let Some(font) = missing {
                    self.error = Some(format!("The font {font} isn't on this computer; its text shows in Inter"));
                }
                self.overlay_thumbs.insert(key.clone(), overlay_thumb(&picture));
                self.overlay_pictures.insert(key, Some((NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed), picture)));
            }
            Err(e) => self.error = Some(format!("Couldn't read the overlay {}: {e}", key.trim_start_matches("file:"))),
        }
    }

    /// Item `r`'s effect key (`effects`) or place key `key` moved to its
    /// own time `t`, kept a frame clear; the playhead follows it.
    fn overlay_key_move(&mut self, r: crate::overlay::ItemRef, effects: bool, key: usize, t: f64) {
        self.follow = true;
        use crate::model::ops::keys::{EXACT, Graded, KeyOp, Line};
        let keys = |it: &crate::overlay::Item| if effects { it.effects.get(key).map(|k| k.t) } else { it.motion.get(key).map(|k| k.t) };
        let Some((id, from)) = self.edit.item(r).and_then(|it| Some((it.id, keys(it)?))) else { return };
        self.edit.begin();
        let line = if effects { Line::Effects(Graded::Item(id)) } else { Line::Motion(id) };
        self.op(Op::Key(KeyOp::Retime { line, from, t, gap: self.frame_len(), tolerance: EXACT }));
        let Some(item) = self.edit.item(r) else { return };
        let local = keys(item);
        // Follow the mark, so what it holds shows as it moves.
        if let Some(at) = local.map(|t| item.at + t - item.start)
            && let Some((i, t)) = self.edit.locate(at)
        {
            self.scrub_to(i, t);
        }
    }
}

/// The lane new things go on of `track`'s `count` (one at least): the
/// one made active, or the top one if that's gone.
pub(super) fn active_lane(active: &[usize; 2], track: crate::overlay::Track, count: usize) -> usize {
    active[track.index()].min(count - 1)
}

/// The file dialog for overlay pictures, from the project's folder.
fn pick_overlays(project: Option<&Path>) -> Task<Message> {
    let dir = project.and_then(|p| p.parent().map(Path::to_owned));
    Task::perform(
        async move {
            let mut dialog = rfd::AsyncFileDialog::new()
                .set_title("Add overlay pictures")
                .add_filter("Pictures", &["png", "PNG", "jpg", "JPG", "jpeg", "JPEG", "webp", "WEBP", "bmp", "BMP", "tif", "TIF", "tiff", "TIFF"]);
            if let Some(dir) = dir {
                dialog = dialog.set_directory(dir);
            }
            dialog.pick_files().await.unwrap_or_default().iter().map(|f| f.path().to_owned()).collect()
        },
        Message::OverlayPicked,
    )
}

/// Lane `l`'s number once lane `removed` is taken away: one down above it,
/// none for itself.
fn after_removing(l: usize, removed: usize) -> Option<usize> {
    match l.cmp(&removed) {
        std::cmp::Ordering::Less => Some(l),
        std::cmp::Ordering::Equal => None,
        std::cmp::Ordering::Greater => Some(l - 1),
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_video_items_out_edge_stops_at_its_files_end_or_where_it_is_till_read() {
        assert_eq!(super::video_room(Some(20.0), 5.0, 9.0), 15.0);
        assert_eq!(super::video_room(None, 5.0, 9.0), 4.0);
    }

    #[test]
    fn lanes_added_and_removed_carry_the_active_lane_and_text_lands_on_it() {
        use crate::overlay::Track;
        use super::super::{Message, Selection};
        let mut app = super::super::tests::app();
        let _ = app.update(Message::LaneAdd(Track::Text));
        assert_eq!((app.edit.track_lanes(Track::Text).len(), app.active_lanes[Track::Text.index()]), (2, 1), "the new one on top, active");
        let _ = app.update(Message::AddText);
        assert!(matches!(app.selection, Selection::Item(_)) && app.edit.text[1].items.len() == 1, "on the active lane, selected");
        let _ = app.update(Message::LaneAdd(Track::Text));
        let _ = app.update(Message::LaneRemove(Track::Text, 2));
        assert_eq!((app.edit.track_lanes(Track::Text).len(), app.active_lanes[Track::Text.index()]), (2, 1), "back to the one below");
    }

    #[test]
    fn the_active_lane_is_the_top_one_once_its_own_is_gone() {
        use crate::overlay::Track;
        let active = [3, 0];
        assert_eq!((super::active_lane(&active, Track::Overlay, 5), super::active_lane(&active, Track::Overlay, 2), super::active_lane(&active, Track::Text, 1)), (3, 1, 0));
        let lane = crate::overlay::Lane { name: Some("Subtitles".into()), hidden: true, ..Default::default() };
        assert_eq!(super::super::timeline::LaneHead::from(&lane), super::super::timeline::LaneHead { name: Some("Subtitles".into()), hidden: true, sync: false });
    }

    #[test]
    fn lanes_above_a_removed_one_move_down() {
        assert_eq!([0, 1, 2].map(|l| super::after_removing(l, 1)), [Some(0), None, Some(1)]);
    }

    #[test]
    fn a_lanes_menu_locks_it_and_its_name_says_so() {
        use crate::overlay::Track;
        use crate::player::{Message, tests::app};
        let mut app = app();
        let _ = app.update(Message::LaneSync(Track::Text, 0, true));
        assert!(app.edit.text[0].sync);
        let t = app.timeline_data();
        assert!(t.lane_heads[Track::Text.index()][0].sync, "the timeline's lane head knows it");
        let _ = app.update(Message::LaneSync(Track::Text, 0, false));
        assert!(!app.edit.text[0].sync);
    }
}
