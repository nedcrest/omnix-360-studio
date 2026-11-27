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
    /// The bin's Stingers tab opened (from the panel's «Cut a new one»).
    OpenPacks,
    /// Put on the picked join although it's longer than the cuts beside
    /// it (answered «Let it run over»), or trimmed to them («Trim it»).
    PutOver(Box<Stinger>),
    PutTrimmed(Box<Stinger>),
    /// The question answered no.
    Kept,
    /// The saved stingers' list narrowed by what's typed; one picked in it.
    Filter(String),
    Pick(String),
    /// The Transitions panel in two columns, or narrow (gap 130).
    Wide(bool),
    /// The saved stingers of one pack shown (its name), or all.
    Pack(Option<String>),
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
                // On the Stingers tab: its player cuts stingers.
                let tab = self.update(Message::BinView(super::bin_view::BinMsg::Tab(Some(super::bin::BinTab::Stingers))));
                return Task::batch([open, tab, self.update(Message::BinView(super::bin_view::BinMsg::Show(path, super::bin::Kind::Clip)))]);
            }
            StingerMsg::PutOn | StingerMsg::Insert => return self.stinger_from_source(matches!(msg, StingerMsg::Insert)),
            StingerMsg::Name(s) => self.stinger_name = s,
            StingerMsg::PutOver(s) => {
                if let Some(cut) = self.join_index().map(|i| self.edit.cuts[i].id) {
                    self.op(Op::Cut(CutOp::StingerOver { cut, stinger: *s }));
                }
            }
            StingerMsg::PutTrimmed(s) => {
                if let Some(cut) = self.join_index().map(|i| self.edit.cuts[i].id) {
                    self.op(Op::Cut(CutOp::Stinger { cut, stinger: Some(*s) }));
                }
            }
            StingerMsg::Kept => {}
            StingerMsg::Filter(s) => self.stinger_filter = s,
            StingerMsg::Pick(name) => self.stinger_pick = Some(name),
            StingerMsg::Wide(on) => self.transitions_wide = on,
            StingerMsg::Pack(p) => self.stinger_pack = p,
            StingerMsg::OpenPacks => {
                let open = if self.bin.view { Task::none() } else { self.on_bin_view(super::bin_view::BinMsg::Toggle) };
                return Task::batch([open, self.on_bin_view(super::bin_view::BinMsg::Tab(Some(super::bin::BinTab::Stingers)))]);
            }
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
                    return self.put_stinger(s.clone(), insert);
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
    fn stinger_from_source(&mut self, insert: bool) -> Task<Message> {
        match self.source_stinger() {
            Some(s) => self.put_stinger(s, insert),
            None => Task::none(),
        }
    }

    /// The bin player's clip and span as a stinger, screen, its cut point
    /// in its middle.
    fn source_stinger(&self) -> Option<Stinger> {
        let s = self.bin.source.as_ref()?;
        let p = &s.clip.as_ref()?.playback;
        let picked = s.picked.and_then(|i| s.marks.get(i)).map(|m| (m.start, m.end));
        let (start, end) = super::bin_player::marked_span(picked, s.mark_in, p.position())?;
        let sound = p.media.own_audio;
        // Its cut point where «◆ Cut point here» set it inside the span,
        // else the middle.
        let cut_at = s.cut_mark.filter(|t| (start..=end).contains(t)).map_or_else(|| first_cut_point(end - start), |t| t - start);
        Some(Stinger { file: s.path.clone(), start, end, cut_at, blend: Blend::Screen, level: 0.0, sound, muted: false })
    }

    /// `stinger` on the join picked, or put in between its cuts.
    fn put_stinger(&mut self, stinger: Stinger, insert: bool) -> Task<Message> {
        let Some(i) = self.join_index() else { return Task::none() };
        let wanted = stinger.len();
        // Past a cut beside the join, on either side: asked (the user,
        // 2026-11-27, not trimmed unasked) — trimmed to the cuts, its cut
        // point on the join, or let run over the joins next to it (red).
        let (before, after) = (self.edit.cuts[i - 1].edit_len(), self.edit.cuts[i].edit_len());
        if !insert && let Err(why) = crate::stinger::fits(before, after, stinger.cut_at, stinger.len()) {
            let trimmed = crate::stinger::trimmed(&stinger, before, after);
            return self.ask(super::ask::Ask {
                title: "The stinger runs over".to_owned(),
                text: format!("It's {:.2} s and {why}.", stinger.len()),
                answers: vec![
                    (format!("Trim it to {:.2} s", trimmed.len()), Message::Stinger(StingerMsg::PutTrimmed(Box::new(trimmed)))),
                    ("Let it run over".to_owned(), Message::Stinger(StingerMsg::PutOver(Box::new(stinger)))),
                ],
                cancel: Message::Stinger(StingerMsg::Kept),
                field: None,
            });
        }
        let op = if insert { CutOp::InsertStinger { at: crate::project::offsets(&self.edit.cuts)[i], stinger } } else { CutOp::Stinger { cut: self.edit.cuts[i].id, stinger: Some(stinger) } };
        self.op(Op::Cut(op));
        // Its cut point moved to fit (gap 130): said, not silent.
        // Trimmed to fit (its cut point kept on the join): said.
        if let Some(len) = self.edit.cuts.get(i).and_then(|c| c.stinger.as_ref()).map(Stinger::len).filter(|len| !insert && (wanted - len).abs() > 1e-9) {
            self.save_status = Some(format!("Trimmed from {wanted:.2} s to {len:.2} s to fit the cuts beside the join; its cut point stays on it"));
        }
        Task::none()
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
    /// a new one cut from the bin's player. Wide, the join's at the left,
    /// the library at the right.
    pub(super) fn stingers_body(&self, i: usize) -> Element<'_, Message> {
        use super::transitions_panel::{framed, note};
        let mut join = column![].spacing(12);
        match &self.edit.cuts[i].stinger {
            Some(s) => join = join.push(framed("On this join", self.stinger_settings(s))).push(framed("Its sound", self.stinger_sound(s))),
            None => join = join.push(framed("On this join", note("None: put a saved one on, or cut a new one."))),
        }
        let saved = (!self.stinger_templates.is_empty()).then(|| framed("Put a saved one", self.saved_stingers()));
        let new = framed("Cut a new one", self.new_stinger());
        if self.transitions_wide {
            let library = column![].push(saved).push(new).spacing(12);
            return row![join.width(Length::FillPortion(1)), library.width(Length::FillPortion(1))].spacing(12).into();
        }
        join.push(saved).push(new).into()
    }

    /// The packs the saved stingers come from, as tabs: All, then each.
    fn pack_tabs(&self) -> Element<'_, Message> {
        let mut packs: Vec<String> = self.stinger_templates.iter().map(|(_, s)| pack_of(s)).collect();
        packs.sort();
        packs.dedup();
        let tab = |label: String, p: Option<String>| -> Element<'_, Message> {
            let on = self.stinger_pack == p;
            button(text(label).size(12)).padding([3, 8]).style(super::transitions_panel::choice(on)).on_press(Message::Stinger(StingerMsg::Pack(p))).into()
        };
        row(std::iter::once(tab("All".to_owned(), None)).chain(packs.into_iter().map(|p| tab(p.clone(), Some(p))))).spacing(4).wrap().into()
    }

    /// The bin player's stinger tools (gap 130, `STINGER-UI.md` §4): its
    /// span's buttons, each with its key; what it is; its name to save it
    /// by; its two ways onto the picked join.
    pub(super) fn stinger_tools(&self) -> Element<'_, Message> {
        let to = |m: StingerMsg| Message::Stinger(m);
        let src = |m: super::bin_player::SourceMsg| Message::BinPlayer(m);
        let small = |label: &'static str, hint: &'static str, msg: Option<Message>| tip(button(text(label).size(12)).padding([3, 8]).style(button::secondary).on_press_maybe(msg), text(hint), tooltip::Position::Bottom);
        let span = self.source_stinger();
        let bar = row![
            small("⇤ Start (I)", "The stinger starts here", Some(src(super::bin_player::SourceMsg::In(true)))),
            small("End (O) ⇥", "The stinger ends here", Some(src(super::bin_player::SourceMsg::Out(true)))),
            small("◆ Cut point here", "Where the picture under it switches from the cut before to the cut after: its brightest frame, say", span.is_some().then(|| src(super::bin_player::SourceMsg::CutPoint))),
            small("Clear (Alt+I)", "Forget the start and the span picked", Some(src(super::bin_player::SourceMsg::In(false)))),
        ]
        .spacing(6)
        .wrap();
        let said = match &span {
            Some(s) => format!("{:.2}–{:.2} s · {:.2} s long · cut point {:.2} s in", s.start, s.end, s.len(), s.cut_at),
            None => "Mark its start (I) and its end (O)".to_owned(),
        };
        let name = iced::widget::text_input("Its name", &self.stinger_name).size(13).on_input(|s| Message::Stinger(StingerMsg::Name(s))).on_submit(to(StingerMsg::SaveNew)).width(Length::Fill);
        let ready = span.is_some() && !self.stinger_name.trim().is_empty();
        let save = tip(button(text("Save as a stinger").size(13)).style(button::primary).on_press_maybe(ready.then(|| to(StingerMsg::SaveNew))), text("Kept in the library: on any join, in any edit (Stingers tab, Transitions panel)"), tooltip::Position::Top);
        let joined = span.is_some() && self.join_index().is_some();
        let ways = put_buttons(joined.then(|| to(StingerMsg::PutOn)), joined.then(|| to(StingerMsg::Insert)));
        let card = column![text("Stinger").size(14), bar, quiet(said), row![name, save].spacing(6), ways].spacing(8);
        iced::widget::container(card).padding(10).width(Length::Fill).style(super::transitions_panel::frame_style).into()
    }

    /// A new stinger: cut in the bin, where its pack plays (gap 130:
    /// cutting moved there, the panel keeps the join's own); a pack from
    /// the stingers' folder, or any video.
    fn new_stinger(&self) -> Element<'_, Message> {
        let to = |m: StingerMsg| Message::Stinger(m);
        let open = tip(button(text("Open the stinger packs").size(13)).style(button::secondary).on_press(to(StingerMsg::OpenPacks)), text("The bin's Stingers tab: open a pack, mark a stinger in its player, save it or put it here"), tooltip::Position::Top);
        let choose = tip(button(text("Choose a video…").size(13)).style(button::secondary).on_press(to(StingerMsg::Choose)), text("Any video, cut into a stinger the same way"), tooltip::Position::Top);
        row![open, choose].spacing(6).wrap().into()
    }

    /// The saved stingers as a list of one line each — name, length,
    /// pack — narrowed by a search once there are more than a few, kept
    /// to its own height; a click picks one, and the one pair of ways
    /// under it puts the picked one on (the user, 2026-11-27: with 20 or
    /// 30, a card each with two buttons was an endless column).
    fn saved_stingers(&self) -> Element<'_, Message> {
        let to = |m: StingerMsg| Message::Stinger(m);
        // Wide, the packs are tabs over the list (the user, 2026-11-27:
        // related things grouped); narrow, the search alone.
        let pack = self.stinger_pack.as_deref().filter(|_| self.transitions_wide);
        let shown: Vec<_> = visible_stingers(&self.stinger_templates, &self.stinger_filter).into_iter().filter(|(_, _, s)| pack.is_none_or(|p| pack_of(s) == p)).collect();
        let picked = self.stinger_pick.as_deref();
        let line = |(_, name, s): (usize, &'_ str, &'_ Stinger)| -> Element<'_, Message> {
            let pack = s.file.file_stem().unwrap_or_default().to_string_lossy().into_owned();
            let on = picked == Some(name);
            let body = row![text("✦").size(13).color(super::timeline::TRANSITION), text(name.to_owned()).size(13).width(Length::Fill), text(format!("{:.1} s", s.len())).size(12), text(pack).size(11).style(text::secondary).width(Length::FillPortion(1))].spacing(8).align_y(iced::Alignment::Center);
            button(body).padding([4, 6]).width(Length::Fill).style(super::transitions_panel::choice(on)).on_press(to(StingerMsg::Pick(name.to_owned()))).into()
        };
        // As tall as its lines, up to a limit: no empty well under three.
        let most = if self.transitions_wide { 420.0 } else { 220.0 };
        let list = iced::widget::container(iced::widget::scrollable(column(shown.into_iter().map(line)).spacing(2))).max_height(most);
        let k = picked.and_then(|p| self.stinger_templates.iter().position(|(n, _)| n == p));
        let ways = put_buttons(k.map(|k| to(StingerMsg::Saved(k, false))), k.map(|k| to(StingerMsg::Saved(k, true))));
        // The picked one out of the library (asked first, with the joins
        // it's on): its own place to go, the general Templates section
        // no longer lists stingers (the user, 2026-11-27).
        let remove = tip(
            button(text("Remove from the library…").size(12)).style(super::transitions_panel::action).on_press_maybe(picked.map(|p| Message::Template(super::transition_templates::TemplateMsg::Remove(p.to_owned())))),
            text("The saved stinger picked above; joins it's on keep their copy unless you say"),
            tooltip::Position::Top,
        );
        let ways = column![ways, remove].spacing(4);
        let mut col = column![].spacing(8);
        if self.transitions_wide {
            col = col.push(self.pack_tabs());
        }
        if self.stinger_templates.len() > 6 {
            col = col.push(iced::widget::text_input("Find by name or pack", &self.stinger_filter).size(13).on_input(|s| Message::Stinger(StingerMsg::Filter(s))));
        }
        col.push(list).push(ways).into()
    }

    /// The join's stinger: its file and span, its cut point, its blend;
    /// off.
    fn stinger_settings<'a>(&'a self, s: &'a Stinger) -> Element<'a, Message> {
        let to = |m: StingerMsg| Message::Stinger(m);
        let name = s.file.file_stem().unwrap_or_default().to_string_lossy().into_owned();
        let blends = row(Blend::ALL.map(|b| button(text(b.name()).size(12)).padding([3, 8]).style(super::transitions_panel::choice(b == s.blend)).on_press(to(StingerMsg::Blend(b))).into())).spacing(4);
        let at_playhead = tip(button(text("At the player's playhead").size(12)).style(button::text).on_press(to(StingerMsg::CutAtPlayhead)), text("Where the bin's player stands in this video: its brightest frame, say"), tooltip::Position::Top);
        let frames = (s.cut_at * self.frame_len().recip()).round();
        // One the cuts beside it no longer hold (trimmed or split since):
        // said here, red on the lane.
        let fit = self.join_index().and_then(|i| crate::stinger::fits(self.edit.cuts[i - 1].edit_len(), self.edit.cuts[i].edit_len(), s.cut_at, s.len()).err());
        let warn: Element<'a, Message> = match fit {
            Some(why) => text(format!("⚠ It runs over the joins beside it: {why}. To keep it to this join, move its cut point, lengthen the cuts, or put it on again trimmed.")).size(12).style(text::danger).into(),
            None => iced::widget::space().height(0).into(),
        };
        column![
            warn,
            row![text("✦").size(15).color(super::timeline::TRANSITION), text(format!("{name}  ·  {:.2} s", s.len())).size(15)].spacing(6),
            quiet(format!("{:.2}-{:.2} s of its file", s.start, s.end)),
            tip(text(format!("Cut point: {:.2} s in (frame {frames:.0})", s.cut_at)).size(13), text("Where the picture under it switches from the cut before to the cut after"), tooltip::Position::Left),
            slider(0.0..=s.len().max(0.01), s.cut_at, |t| Message::Stinger(StingerMsg::CutAt(t))).step(0.01).on_release(to(StingerMsg::Done)),
            at_playhead,
            text("Blend").size(13),
            blends,
            button(text("Take it off").size(13)).style(super::transitions_panel::action).width(Length::Shrink).on_press(to(StingerMsg::TakeOff)),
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
        // On or off as a switch, not a line of text that reads as a label
        // (the review, 2026-11-27); the level only while it's heard.
        let join = self.join_index();
        let heard = iced::widget::toggler(!s.muted).label("Heard on this join").text_size(13).on_toggle_maybe(join.map(|i| move |on: bool| Message::Stinger(StingerMsg::Mute(i, !on))));
        let level = slider(crate::stinger::LEVEL.0..=crate::stinger::LEVEL.1, s.level, |v| Message::Stinger(StingerMsg::Level(v))).step(0.5).on_release(to(StingerMsg::Done));
        let mut col = column![
            heard,
            text(if s.muted { "Muted here; heard where else it's put".to_owned() } else { format!("Level: {:+.1} dB", s.level) }).size(13).style(if s.muted { text::secondary } else { text::default }),
        ];
        if !s.muted {
            col = col.push(level);
        }
        col
        .spacing(6)
        .into()
    }
}

/// A stinger's pack, as its tab names it: its file's name without ending.
pub fn pack_of(s: &Stinger) -> String {
    s.file.file_stem().unwrap_or_default().to_string_lossy().into_owned()
}

/// The saved stingers whose name or pack has `filter` in it (any case),
/// by name, with their place in `all`.
pub fn visible_stingers<'a>(all: &'a [(String, Stinger)], filter: &str) -> Vec<(usize, &'a str, &'a Stinger)> {
    let want = filter.trim().to_lowercase();
    let mut shown: Vec<(usize, &str, &Stinger)> = all
        .iter()
        .enumerate()
        .filter(|(_, (name, s))| want.is_empty() || name.to_lowercase().contains(&want) || s.file.to_string_lossy().to_lowercase().contains(&want))
        .map(|(k, (name, s))| (k, name.as_str(), s))
        .collect();
    shown.sort_by_key(|a| a.1.to_lowercase());
    shown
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
    let way = |label: &'static str, msg: Option<Message>| button(text(label).size(13)).width(Length::Fill).style(super::transitions_panel::action).on_press_maybe(msg);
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
        // Longer than the cut before at its cut point: asked; trimmed
        // there on «Trim it», its cut point on the join, said.
        assert!(app.edit.undo() && app.edit.cuts.len() == 2);
        app.stinger_templates[0].1.cut_at = 0.7;
        app.edit.cuts[0].end = 0.5;
        let _ = app.update(Message::Stinger(StingerMsg::Saved(0, false)));
        assert!(app.edit.cuts[1].stinger.is_none() && app.asking.is_some(), "asked, not trimmed unasked");
        app.asking = None;
        let trimmed = crate::stinger::trimmed(&app.stinger_templates[0].1, 0.5, 2.0);
        let _ = app.update(Message::Stinger(StingerMsg::PutTrimmed(Box::new(trimmed))));
        assert!(app.edit.cuts[1].stinger.as_ref().is_some_and(|s| (s.cut_at - 0.5).abs() < 1e-9 && (s.start - 1.2).abs() < 1e-9), "{:?}", app.edit.cuts[1].stinger);
        // Longer than both cuts: asked first, put on the yes (the user,
        // 2026-11-27).
        assert!(app.edit.undo());
        let long = crate::stinger::Stinger { end: 5.0, ..app.stinger_templates[0].1.clone() };
        app.stinger_templates[0].1 = long.clone();
        let _ = app.update(Message::Stinger(StingerMsg::Saved(0, false)));
        assert!(app.edit.cuts[1].stinger.is_none() && app.asking.is_some(), "asked, not put");
        app.asking = None;
        let _ = app.update(Message::Stinger(StingerMsg::PutOver(Box::new(long))));
        assert_eq!(app.edit.cuts[1].stinger.as_ref().map(|s| s.end), Some(5.0));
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

    /// The user (2026-11-27): 20 or 30 saved stingers stay findable —
    /// by name or pack, in order; a pack is its file's name.
    #[test]
    fn saved_stingers_are_found_by_name_or_pack() {
        let st = |file: &str| crate::stinger::Stinger { file: file.into(), start: 0.0, end: 1.0, cut_at: 0.5, blend: Default::default(), level: 0.0, sound: true, muted: false };
        let all = vec![("Warm leak".to_owned(), st("/p/leaks-4k.mp4")), ("burn".to_owned(), st("/p/film.mp4")), ("Amber".to_owned(), st("/p/leaks-4k.mp4"))];
        let names = |f: &str| super::visible_stingers(&all, f).into_iter().map(|(_, n, _)| n.to_owned()).collect::<Vec<_>>();
        assert_eq!(names(""), ["Amber", "burn", "Warm leak"], "by name, any case");
        assert_eq!(names("LEAKS"), ["Amber", "Warm leak"], "by its pack");
        assert_eq!(names("warm"), ["Warm leak"]);
        assert_eq!(super::visible_stingers(&all, "burn")[0].0, 1, "its place in the list");
        assert_eq!(super::pack_of(&all[0].1), "leaks-4k");
    }

    #[test]
    fn a_new_stingers_cut_point_is_its_middle() {
        assert_eq!(super::first_cut_point(2.0), 1.0);
    }
}
