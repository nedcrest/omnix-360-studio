//! The Export panel: what the export makes (resolution, format, one file
//! or a file per cut) and the button that starts it, docked at the right
//! of the view like the Effects panel, so the top bar keeps only the
//! button that opens it.

use super::{App, Aspect, EXPORT, Message, labelled_button, tip};
use crate::ffmpeg::Format;
use iced::widget::{checkbox, column, container, pick_list, radio, row, rule, scrollable, space, text, tooltip};
use iced::{Element, Length};

const WIDTH: f32 = 300.0;

/// A loudness target for the Export panel's list: as mixed, or a
/// platform's (`loudness::TARGETS`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Loudness(pub Option<f64>);

impl Loudness {
    fn all() -> Vec<Loudness> {
        std::iter::once(Loudness(None)).chain(crate::loudness::TARGETS.iter().map(|&(_, t)| Loudness(Some(t)))).collect()
    }
}

impl std::fmt::Display for Loudness {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self.0 {
            None => f.write_str("As mixed"),
            Some(t) => {
                let name = crate::loudness::TARGETS.iter().find(|&&(_, v)| v == t).map_or("", |&(n, _)| n);
                write!(f, "{t:.0} LUFS · {name}")
            }
        }
    }
}

/// How far an option's note and sub-options sit in, to line up with its
/// label after the radio button or checkbox.
const INDENT: f32 = 26.0;

/// Small dimmed text under an option, saying what it does.
impl App {
    pub(super) fn export_panel(&self) -> Element<'_, Message> {
        let (shape, about_shape) = match self.aspect() {
            Aspect::Ratio(w, h) => (crate::view::Aspect(w.into(), h.into()), "In the aspect's shape (top bar)"),
            Aspect::Free => (crate::view::Aspect(16, 9), "16:9, as the aspect (top bar) is Free"),
        };
        let [w, h] = shape.size(self.resolution.short_side());
        let what = if self.export_clips {
            format!("{} clips, {w} × {h}", self.edit.cuts.len())
        } else {
            format!("{w} × {h}, {}", dailix_sheet::clock(self.edit.duration(), 2))
        };
        let format = |f: Format, name: &'static str, about: &'static str| {
            tip(radio(name, f, Some(self.export_format), Message::ExportFormat), text(about), tooltip::Position::Left)
        };
        let clips = column![
            tip(
                checkbox(self.export_clips).label("A file per cut").on_toggle(Message::ExportClips),
                text("For another editor: \"<project> - 001\" and on, into a folder you pick; each clip on Music, SFX, SFX 2 and Voice as a WAV beside them, unfaded"),
                tooltip::Position::Left,
            ),
        ]
        .push(self.export_clips.then(|| {
            row![
                space().width(INDENT),
                tip(
                    checkbox(self.export_graded).label("Graded").on_toggle(Message::ExportGraded),
                    text("Apply the cuts' LUTs and colour effects to the clips too; left off, they're as shot (D-Log M stays log), to grade in the other editor"),
                    tooltip::Position::Left,
                ),
            ]
        }))
        .spacing(6);
        let go = (!self.edit.cuts.is_empty() && self.exporting.is_none()).then_some(Message::Export);
        let body = column![
            text("Export").size(18),
            column![
                text("Resolution"),
                tip(pick_list(&crate::Resolution::ALL[..], Some(self.resolution), Message::Resolution).width(Length::Fill), text("Pixels on the picture's short side"), tooltip::Position::Left),
            ]
            .spacing(4),
            column![
                text("Format"),
                format(Format::Mp4, "MP4", "H.264 and AAC: plays anywhere, small"),
                format(Format::Resolve, "DaVinci Resolve", "10-bit DNxHR HQX with PCM sound in .mov, which Resolve's free Linux version reads, with room to grade. Large: about 28 MB a second at 1080p"),
            ]
            .spacing(6),
            column![text("Clips"), clips].spacing(6),
            column![
                text("Loudness"),
                tip(
                    pick_list(Loudness::all(), Some(Loudness(self.export_loudness)), Message::ExportLoudness).text_size(13).width(Length::Fill),
                    text("The whole film's sound measured after the export and turned up or down to this, peaks held under −1.2 dBFS (the limiter's 0.87); the picture isn't touched. A file per cut is left as mixed"),
                    tooltip::Position::Left,
                ),
            ]
            .spacing(4),
            rule::horizontal(1),
            tip(text(what), text(about_shape), tooltip::Position::Left),
            labelled_button(EXPORT, if self.export_clips { "Export clips…" } else { "Export…" }, go),
        ]
        .spacing(14)
        .padding(12);
        // Its progress here too, under the button it was started with.
        let body = match self.export_progress(Length::Fill) {
            Some(progress) => body.push(progress),
            None => body,
        };
        container(scrollable(body)).width(WIDTH).height(Length::Fill).into()
    }
}
