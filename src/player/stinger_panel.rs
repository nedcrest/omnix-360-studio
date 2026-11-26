//! The Transitions panel's Stingers tab (gap 25d, step 5): the stinger on
//! the join picked — its cut point, blend and sound, or off — and a new
//! one cut from a video: the video opens in the bin's player, where its
//! I and O (or a segment picked) give the span, put on the join or put
//! in between; saved as a transition template with the Templates
//! section below, its licence read from the LICENSES.md beside the file.

use super::{App, Message, tip};
use crate::layers::Blend;
use crate::model::ops::{Op, cuts::CutOp};
use crate::stinger::Stinger;
use iced::widget::{button, column, row, slider, text, tooltip};
use iced::{Element, Length, Task};
use std::path::PathBuf;

#[derive(Debug, Clone)]
pub enum StingerMsg {
    /// The file dialog, at the stingers' folder.
    Choose,
    /// A video chosen: into the bin's player.
    Chosen(Option<PathBuf>),
    /// Opened to cut stingers from (`omnix play --stinger`): the panel on
    /// this tab, the video in the bin's player.
    Open(PathBuf),
    /// The bin player's span on the join picked, or put in at it.
    PutOn,
    Insert,
    /// The join's stinger changed: its cut point (seconds into it), at the
    /// bin player's playhead, its blend, its level; a drag let go.
    CutAt(f64),
    CutAtPlayhead,
    Blend(Blend),
    Level(f64),
    Done,
    TakeOff,
    /// A new stinger's name typed; the bin player's span saved under it
    /// as a stinger template, no join needed (the user, 2026-11-23: Save
    /// under Templates kept the join, an empty one, not the span).
    Name(String),
    SaveNew,
    /// The stinger on the join before cut `usize`: its sound muted
    /// (`true`) or back, there only (the user, 2026-11-23).
    Mute(usize, bool),
    /// Saved stinger `usize` (`App::stinger_templates`) on the join
    /// picked (`false`) or put in at it (`true`).
    Saved(usize, bool),
}

/// Where a stinger from the bin's player starts its cut point: its middle,
/// where a flash is usually brightest.
pub fn first_cut_point(len: f64) -> f64 {
    len / 2.0
}

impl App {
    pub(super) fn on_stinger(&mut self, msg: StingerMsg) -> Task<Message> {
        match msg {
            StingerMsg::Choose => {
                let dir = crate::stinger::packs();
                return Task::perform(
                    async move {
                        let mut d = rfd::AsyncFileDialog::new().set_title("A video to cut stingers from").add_filter("Videos", &super::bin::exts(super::bin::CLIP_EXT));
                        if let Some(dir) = dir.filter(|d| d.is_dir()) {
                            d = d.set_directory(dir);
                        }
                        d.pick_file().await.map(|f| f.path().to_owned())
                    },
                    |p| Message::Stinger(StingerMsg::Chosen(p)),
                );
            }
            StingerMsg::Open(path) => {
                self.side = Some(super::Side::Transitions);
                self.transitions_tab = super::transitions_panel::Kind::Stingers;
                return self.on_stinger(StingerMsg::Chosen(Some(path)));
            }
            // As a click on its tile: shown at the bin's side, in its player.
            StingerMsg::Chosen(Some(path)) => {
                let open = if self.bin.view { Task::none() } else { self.update(Message::BinView(super::bin_view::BinMsg::Toggle)) };
                return Task::batch([open, self.update(Message::BinView(super::bin_view::BinMsg::Show(path, super::bin::Kind::Clip)))]);
            }
            StingerMsg::PutOn | StingerMsg::Insert => self.stinger_from_source(matches!(msg, StingerMsg::Insert)),
            StingerMsg::Name(s) => self.stinger_name = s,
            StingerMsg::SaveNew => {
                let name = self.stinger_name.trim().to_owned();
                let Some(s) = self.source_stinger().filter(|_| !name.is_empty()) else { return Task::none() };
                match crate::stinger::save(&name, s) {
                    Ok(_) => {
                        self.save_status = Some(format!("Stinger «{name}» saved: under Saved stingers on any join"));
                        self.stinger_name.clear();
                        self.reread_templates();
                    }
                    Err(e) => self.error = Some(format!("{e:#}")),
                }
            }
            StingerMsg::Mute(i, muted) => {
                self.sound_menu = None;
                let Some(c) = self.edit.cuts.get(i) else { return Task::none() };
                if let Some(s) = c.stinger.clone() {
                    self.op(Op::Cut(CutOp::Stinger { cut: c.id, stinger: Some(Stinger { muted, ..s }) }));
                }
            }
            StingerMsg::Saved(k, insert) => {
                if let Some((_, s)) = self.stinger_templates.get(k) {
                    self.put_stinger(s.clone(), insert);
                }
            }
            StingerMsg::TakeOff => {
                if let Some(cut) = self.join {
                    self.op(Op::Cut(CutOp::Stinger { cut, stinger: None }));
                }
            }
            StingerMsg::Done => self.edit.commit(),
            m => self.change_stinger(m),
        }
        Task::none()
    }

    /// The bin player's clip and span (its picked segment, else I to its
    /// playhead: `bin_player::over_span`) as a stinger, screen, its cut
    /// point in its middle: on the join picked, or put in at it.
    fn stinger_from_source(&mut self, insert: bool) {
        if let Some(s) = self.source_stinger() {
            self.put_stinger(s, insert);
        }
    }

    /// The bin player's clip and span as a stinger, screen, its cut point
    /// in its middle.
    fn source_stinger(&self) -> Option<Stinger> {
        let s = self.bin.source.as_ref()?;
        let p = &s.clip.as_ref()?.playback;
        let picked = s.picked.and_then(|i| s.marks.get(i)).map(|m| (m.start, m.end));
        let (start, end) = super::bin_player::over_span(picked, s.mark_in, p.position(), p.media.duration);
        let sound = p.media.own_audio;
        Some(Stinger { file: s.path.clone(), start, end, cut_at: first_cut_point(end - start), blend: Blend::Screen, level: 0.0, sound, muted: false })
    }

    /// `stinger` on the join picked, or put in between its cuts.
    fn put_stinger(&mut self, stinger: Stinger, insert: bool) {
        let Some(i) = self.join_index() else { return };
        let wanted = stinger.cut_at;
        let op = if insert { CutOp::InsertStinger { at: crate::project::offsets(&self.edit.cuts)[i], stinger } } else { CutOp::Stinger { cut: self.edit.cuts[i].id, stinger: Some(stinger) } };
        self.op(Op::Cut(op));
        // Its cut point moved to fit (gap 130): said, not silent.
        if let Some(at) = self.edit.cuts.get(i).and_then(|c| c.stinger.as_ref()).map(|s| s.cut_at).filter(|at| !insert && (at - wanted).abs() > 1e-9) {
            self.save_status = Some(format!("Cut point moved from {wanted:.2} s to {at:.2} s so it fits the cuts beside the join"));
        }
    }

    /// The join's stinger with one setting changed, inside a drag's step.
    fn change_stinger(&mut self, msg: StingerMsg) {
        let Some(mut s) = self.join_cut().and_then(|c| c.stinger.clone()) else { return };
        match msg {
            StingerMsg::CutAt(t) => s.cut_at = t.clamp(0.0, s.len()),
            StingerMsg::CutAtPlayhead => {
                let Some(now) = self.bin.source.as_ref().filter(|b| b.path == s.file).and_then(|b| b.clip.as_ref()).map(|c| c.playback.position()) else { return };
                s.cut_at = (now - s.start).clamp(0.0, s.len());
            }
            StingerMsg::Blend(b) => s.blend = b,
            StingerMsg::Level(db) => s.level = db,
            _ => return,
        }
        let Some(cut) = self.join else { return };
        self.edit.begin();
        self.op(Op::Cut(CutOp::Stinger { cut, stinger: Some(s) }));
        if !matches!(msg, StingerMsg::CutAt(_) | StingerMsg::Level(_)) {
            self.edit.commit();
        }
    }

    /// The tab's body for join `i`, in frames (gap 130, `STINGER-UI.md`
    /// §2): the join's own stinger, its sound, the saved ones to put on,
    /// a new one cut from the bin's player.
    pub(super) fn stingers_body(&self, i: usize) -> Element<'_, Message> {
        use super::transitions_panel::{framed, note};
        let mut body = column![].spacing(12);
        match &self.edit.cuts[i].stinger {
            Some(s) => body = body.push(framed("On this join", self.stinger_settings(s))).push(framed("Its sound", self.stinger_sound(s))),
            None => body = body.push(framed("On this join", note("None: put a saved one on below, or cut a new one."))),
        }
        if !self.stinger_templates.is_empty() {
            body = body.push(framed("Put a saved one", self.saved_stingers()));
        }
        body.push(framed("Cut a new one", self.new_stinger())).into()
    }

    /// A new stinger from the bin's player: its span on the join or in
    /// between, or saved by name for later.
    fn new_stinger(&self) -> Element<'_, Message> {
        let to = |m: StingerMsg| Message::Stinger(m);
        let source = self.bin.source.as_ref().filter(|s| s.clip.is_some()).map(|s| s.path.file_name().unwrap_or_default().to_string_lossy().into_owned());
        let from = match &source {
            Some(name) => format!("From the bin's player: {name} (its picked segment, or I to its playhead)"),
            None => "Open a video in the bin's player and mark its stinger with I and O".to_owned(),
        };
        let ways = put_buttons(source.is_some().then(|| to(StingerMsg::PutOn)), source.is_some().then(|| to(StingerMsg::Insert)));
        let choose = tip(button(text("Choose a video…").size(13)).style(button::secondary).on_press(to(StingerMsg::Choose)), text("A stinger pack, from the stingers' folder"), tooltip::Position::Top);
        let name = iced::widget::text_input("Its name", &self.stinger_name).size(13).on_input(|s| Message::Stinger(StingerMsg::Name(s))).on_submit(to(StingerMsg::SaveNew)).width(Length::Fill);
        let ready = source.is_some() && !self.stinger_name.trim().is_empty();
        let save = tip(button(text("Save as a stinger").size(13)).style(button::secondary).on_press_maybe(ready.then(|| to(StingerMsg::SaveNew))), text("The span as a stinger template, no join needed: then under «Put a saved one» on any join, in any edit"), tooltip::Position::Top);
        column![quiet(from), ways, row![name, save].spacing(6), choose].spacing(8).into()
    }

    /// The saved stingers, each a card: its name and length, its two ways.
    fn saved_stingers(&self) -> Element<'_, Message> {
        let to = |m: StingerMsg| Message::Stinger(m);
        let card = |k: usize, name: &str, s: &Stinger| -> Element<'_, Message> {
            let head = text(format!("✦ {name}  ·  {:.1} s", s.len())).size(13);
            iced::widget::container(column![head, put_buttons(Some(to(StingerMsg::Saved(k, false))), Some(to(StingerMsg::Saved(k, true))))].spacing(4)).padding(6).width(Length::Fill).style(super::transitions_panel::frame_style).into()
        };
        column(self.stinger_templates.iter().enumerate().map(|(k, (name, s))| card(k, name, s))).spacing(6).into()
    }

    /// The join's stinger: its file and span, its cut point, its blend;
    /// off.
    fn stinger_settings<'a>(&'a self, s: &'a Stinger) -> Element<'a, Message> {
        let to = |m: StingerMsg| Message::Stinger(m);
        let name = s.file.file_stem().unwrap_or_default().to_string_lossy().into_owned();
        let blends = row(Blend::ALL.map(|b| button(text(b.name()).size(12)).padding([3, 6]).style(if b == s.blend { button::primary } else { button::secondary }).on_press(to(StingerMsg::Blend(b))).into())).spacing(4);
        let at_playhead = tip(button(text("At the player's playhead").size(12)).style(button::text).on_press(to(StingerMsg::CutAtPlayhead)), text("Where the bin's player stands in this video: its brightest frame, say"), tooltip::Position::Top);
        let frames = (s.cut_at * self.frame_len().recip()).round();
        column![
            text(format!("✦ {name}  ·  {:.2} s", s.len())).size(15),
            quiet(format!("{:.2}-{:.2} s of its file", s.start, s.end)),
            tip(text(format!("Cut point: {:.2} s in (frame {frames:.0})", s.cut_at)).size(13), text("Where the picture under it switches from the cut before to the cut after"), tooltip::Position::Left),
            slider(0.0..=s.len().max(0.01), s.cut_at, |t| Message::Stinger(StingerMsg::CutAt(t))).step(0.01).on_release(to(StingerMsg::Done)),
            at_playhead,
            text("Blend").size(13),
            blends,
            button(text("Take it off").size(13)).style(button::secondary).width(Length::Shrink).on_press(to(StingerMsg::TakeOff)),
        ]
        .spacing(6)
        .into()
    }

    /// The join's stinger's sound: its level, muted on this join or not.
    fn stinger_sound<'a>(&'a self, s: &'a Stinger) -> Element<'a, Message> {
        let to = |m: StingerMsg| Message::Stinger(m);
        if !s.sound {
            return quiet("It has no sound".to_owned()).into();
        }
        let said = if s.muted { "Muted on this join".to_owned() } else { format!("Level: {:+.1} dB", s.level) };
        column![
            text(said).size(13),
            slider(crate::stinger::LEVEL.0..=crate::stinger::LEVEL.1, s.level, |v| Message::Stinger(StingerMsg::Level(v))).step(0.5).on_release(to(StingerMsg::Done)),
            button(text(mute_label(s.muted)).size(12)).style(button::text).on_press_maybe(self.join_index().map(|i| to(StingerMsg::Mute(i, !s.muted)))),
        ]
        .spacing(6)
        .into()
    }
}

/// «Mute this transition's sound», or «Unmute» when it is: the panel's
/// button and the lane's menu say it alike.
pub(super) fn mute_label(muted: bool) -> &'static str {
    if muted { "Unmute this transition's sound" } else { "Mute this transition's sound" }
}

/// The two ways a stinger goes in, said in full (the user, 2026-11-23:
/// «Put on this join» / «Put in here» didn't say what each did): over
/// the join as its transition, or into the edit between the two cuts.
/// The same pair for a new one and a saved one.
pub(super) fn put_buttons<'a>(over: Option<Message>, insert: Option<Message>) -> Element<'a, Message> {
    let way = |label: &'static str, msg: Option<Message>| button(text(label).size(13)).width(Length::Fill).style(button::secondary).on_press_maybe(msg);
    column![way("As the join's transition — the edit keeps its length", over), way("Insert into the edit — it grows by the stinger", insert)].spacing(4).into()
}

/// A quiet line, as the panel's notes.
fn quiet(s: String) -> iced::widget::Text<'static> {
    text(s).size(13).style(text::secondary)
}

#[cfg(test)]
mod tests {
    /// The user (2026-11-23): a saved stinger could only go on a join by
    /// a click on its template, and not in between at all.
    #[test]
    fn a_saved_stinger_goes_on_the_join_or_in_between() {
        use super::super::{Message, tests::app};
        use super::StingerMsg;
        let mut app = app();
        let flash = crate::stinger::Stinger { file: "nowhere/pack.mp4".into(), start: 1.0, end: 1.8, cut_at: 0.4, blend: crate::layers::Blend::Screen, level: 0.0, sound: true, muted: false };
        app.stinger_templates = vec![("flash".into(), flash.clone())];
        app.join = Some(app.edit.cuts[1].id);
        let before = app.edit.duration();
        let _ = app.update(Message::Stinger(StingerMsg::Saved(0, false)));
        assert_eq!((app.edit.cuts[1].stinger.as_ref(), app.edit.duration()), (Some(&flash), before), "over the join");
        assert!(app.edit.undo());
        let _ = app.update(Message::Stinger(StingerMsg::Saved(0, true)));
        assert_eq!(app.edit.cuts.len(), 3, "in between, a cut of its own");
        assert!((app.edit.duration() - before - 0.8).abs() < 1e-9, "the edit grows by it");
        let _ = app.update(Message::Stinger(StingerMsg::Saved(7, false)));
        // Longer than the cut before at its cut point: moved to fit, said.
        assert!(app.edit.undo() && app.edit.cuts.len() == 2);
        app.stinger_templates[0].1.cut_at = 0.7;
        app.edit.cuts[0].end = 0.5;
        let _ = app.update(Message::Stinger(StingerMsg::Saved(0, false)));
        assert!(app.edit.cuts[1].stinger.as_ref().is_some_and(|s| (s.cut_at - 0.5).abs() < 1e-9));
        assert!(app.save_status.as_deref().is_some_and(|s| s.contains("moved from 0.70 s to 0.50 s")), "{:?}", app.save_status);
    }

    /// The user (2026-11-26): a stinger on the lane couldn't be picked
    /// and deleted. A click on it picks its join on the Stingers tab; Del
    /// (or the menu's Remove) takes it off, one undo step.
    #[test]
    fn a_stinger_on_the_lane_is_picked_and_removed() {
        use super::super::{Message, tests::app};
        use crate::model::selection::Selection;
        let mut app = app();
        app.edit.cuts[1].stinger = Some(crate::stinger::Stinger { file: "nowhere/pack.mp4".into(), start: 1.0, end: 1.8, cut_at: 0.4, blend: crate::layers::Blend::Screen, level: 0.0, sound: true, muted: false });
        let _ = app.update(Message::TransitionZone(1, None));
        assert_eq!((app.selection, app.transitions_tab), (Selection::join_at(&app.edit, 1), super::super::transitions_panel::Kind::Stingers));
        // With cuts Ctrl-picked before: they stay.
        let (a, b) = (app.edit.cuts[0].id, app.edit.cuts[1].id);
        (app.picked_with, app.also) = (Selection::Cut(a), vec![b]);
        let _ = app.update(Message::RemoveTransition(app.selection));
        assert!(app.edit.cuts[1].stinger.is_none() && app.toast.is_some() && app.edit.cuts.len() == 2);
        assert!(app.edit.undo() && app.edit.cuts[1].stinger.is_some());
    }

    /// The user (2026-11-23): a right-click on a stinger mutes its sound
    /// on that join; the menu closes; Ctrl+Z brings it back.
    #[test]
    fn a_stingers_sound_is_muted_on_its_join() {
        use super::super::{Message, tests::app};
        use super::StingerMsg;
        let mut app = app();
        let flash = crate::stinger::Stinger { file: "nowhere/pack.mp4".into(), start: 1.0, end: 1.8, cut_at: 0.4, blend: crate::layers::Blend::Screen, level: 0.0, sound: true, muted: false };
        app.edit.cuts[1].stinger = Some(flash);
        app.sound_menu = Some((super::super::sound_ui::Menu::Transition(1, None), iced::Point::ORIGIN));
        let _ = app.update(Message::Stinger(StingerMsg::Mute(1, true)));
        assert!(app.edit.cuts[1].stinger.as_ref().is_some_and(|s| s.muted) && app.sound_menu.is_none());
        assert!(app.edit.undo() && !app.edit.cuts[1].stinger.as_ref().unwrap().muted);
    }

    #[test]
    fn a_new_stingers_cut_point_is_its_middle() {
        assert_eq!(super::first_cut_point(2.0), 1.0);
    }
}
