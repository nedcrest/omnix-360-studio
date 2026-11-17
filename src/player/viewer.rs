//! Omnix's player for another program's window: Dailix's contact sheet
//! plays clips with it (Dailix, a repo of its own). A small surface over the
//! player the edit and the bin use: a clip read (`load`, blocking: run it
//! off the UI thread), played, paused, sought and scrubbed (from the quick
//! copy, gap 63, made on load), and its newest frame drawn by Omnix's GPU
//! pipeline as a `shader` widget in the host's own message type.
//!
//! The pipeline holds one picture at a time (and a crossfade's second):
//! show one `Picture` per window.

use super::gpu::{self, Rig, Shown};
use super::media::{Media, Options};
use super::playback::Playback;
use crate::stitch::M3;
use crate::view::{Camera, Projection, View};
use iced::widget::shader;
use iced::{Rectangle, mouse};
use std::path::Path;
use std::sync::Arc;

/// A clip read, ready to play: made by `load`, off the UI thread.
pub struct Loaded(Media);

/// Reads the clip at `path` for playing (its decoder probed, its quick
/// copy for scrubbing started). Blocking: ffprobe, and an Osmo 360 clip's
/// telemetry.
pub fn load(path: &Path) -> anyhow::Result<Loaded> {
    let media = Media::load(path.to_owned(), &Options::default(), &|_| {})?;
    if let Some(flat) = media.flat {
        super::scrub::make(media.input.clone(), flat, media.hw);
    }
    Ok(Loaded(media))
}

/// What the clip at `path` is, as lines (its kind first): length,
/// picture, frame rate, codecs, when recorded, size and bitrate, as
/// Omnix's Info panel shows them. Blocking (ffprobe).
pub fn describe(path: &Path) -> anyhow::Result<Vec<(String, String)>> {
    let file = super::info::read(path, false)?;
    Ok(std::iter::once(("Kind".to_owned(), file.kind.to_owned())).chain(file.rows.into_iter().map(|(k, v)| (k.to_owned(), v))).collect())
}

/// One frame of the clip at `path`, `t` seconds in, `width` wide, as
/// JPEG bytes (a poster); ffmpeg found as Omnix finds it. Blocking.
pub fn jpeg_frame(path: &Path, t: f64, width: u32) -> Option<Vec<u8>> {
    crate::ffmpeg::jpeg_frame(path, t, width)
}

/// A clip playing (or paused) and its newest frame.
pub struct Viewer {
    playback: Playback,
    shown: Option<Arc<Shown>>,
}

impl Viewer {
    /// Paused at the clip's start.
    pub fn new(loaded: Loaded) -> Viewer {
        let mut playback = Playback::new(loaded.0, 1.0, true);
        playback.jump(0.0, false);
        Viewer { playback, shown: None }
    }

    pub fn duration(&self) -> f64 {
        self.playback.media.duration
    }
    /// Where it is, in seconds into the clip.
    pub fn position(&self) -> f64 {
        self.playback.position()
    }
    pub fn playing(&self) -> bool {
        self.playback.playing
    }

    /// Plays or pauses; from its end, plays from the start.
    pub fn toggle(&mut self) {
        let p = &mut self.playback;
        if p.playing {
            p.pause();
        } else if p.ended || p.position() >= p.media.duration - 1.5 / p.media.fps {
            p.jump(0.0, true);
        } else {
            p.play();
        }
    }
    /// To `t`, playing on if it was.
    pub fn jump(&mut self, t: f64) {
        let playing = self.playback.playing;
        self.playback.jump(t, playing);
    }
    /// A frame at `t` while a strip is dragged; `scrub_end` when let go.
    pub fn scrub(&mut self, t: f64) {
        self.playback.scrub(t);
    }
    pub fn scrub_end(&mut self) {
        self.playback.scrub_end();
    }
    /// Its sound from `audio` (none: the clip's own), `gain_db` louder,
    /// on from where it is: a clip's voices compared at one loudness.
    pub fn hear(&mut self, audio: Option<&Path>, gain_db: f64) {
        let filter = (gain_db.abs() > 0.05).then(|| format!("volume={gain_db:.2}dB"));
        self.playback.hear(audio.map(Path::to_path_buf), filter);
    }

    /// One frame on (`frames` > 0) or back.
    pub fn step(&mut self, frames: f64) {
        self.playback.step(frames);
    }

    /// Whether it needs a tick each screen frame (playing, seeking).
    pub fn busy(&self) -> bool {
        self.playback.busy()
    }

    /// Takes the newest decoded frame: call every screen frame while busy.
    pub fn tick(&mut self) {
        if let Some((frame, fix)) = self.playback.tick() {
            self.shown = Some(Arc::new(Shown::new(frame, fix)));
        }
    }

    /// The picture's shape, width over height.
    pub fn aspect(&self) -> f32 {
        aspect(&self.playback)
    }

    /// The frame to draw (a `shader` widget), once one is decoded.
    pub fn picture(&self) -> Option<Picture> {
        picture(&self.playback, self.shown.clone()?, true)
    }
}

/// A clip's shape, width over height: an ordinary video's own (turned if
/// the camera was), a 360 clip's view 16:9. Here and in the bin's player.
pub(super) fn aspect(playback: &Playback) -> f32 {
    playback.media.flat.map_or(16.0 / 9.0, |f| {
        let (w, h) = f.size();
        w as f32 / h.max(1) as f32
    })
}

/// A clip's frame as a viewer shows it: an ordinary video whole, a 360
/// clip looking ahead.
pub(super) fn picture(playback: &Playback, shown: Arc<Shown>, rolling_shutter: bool) -> Option<Picture> {
    let view = if playback.media.flat.is_some() { View::home(Projection::Perspective) } else { View::default() };
    Some(Picture { rig: playback.media.rig.clone(), shown, camera: view.camera(), rig_from_view: playback.rig_from_view(rolling_shutter) })
}

/// A frame drawn by Omnix's GPU pipeline; it takes no input.
#[derive(Clone)]
pub struct Picture {
    rig: Arc<Rig>,
    shown: Arc<Shown>,
    camera: Camera,
    rig_from_view: Vec<M3>,
}

impl<M> shader::Program<M> for Picture {
    type State = ();
    type Primitive = gpu::Primitive;

    fn draw(&self, _: &(), _: mouse::Cursor, _: Rectangle) -> gpu::Primitive {
        gpu::Primitive { rig: self.rig.clone(), shown: self.shown.clone(), camera: self.camera, rig_from_view: self.rig_from_view.clone(), incoming: None, edge: None, style: None, overlays: Vec::new(), scope: None }
    }
}

/// A sound read for playing in another program's window (Dailix's
/// outside material, gap 100): its length and the picture of its
/// loudness. Made by `load_sound`, off the UI thread (blocking: ffprobe
/// and a decode for the waveform).
pub struct SoundLoaded {
    path: std::path::PathBuf,
    wave: crate::waveform::Waveform,
}

/// Reads the sound at `path` for playing.
pub fn load_sound(path: &Path) -> anyhow::Result<SoundLoaded> {
    let wave = crate::waveform::Waveform::read(path, false)?;
    Ok(SoundLoaded { path: path.to_owned(), wave })
}

/// A sound playing through Omnix's audio output, paused, sought: its
/// clock is where it was started from plus what the device has played.
pub struct Sound {
    path: std::path::PathBuf,
    wave: crate::waveform::Waveform,
    /// Playing: the device's stream and where in the sound it began.
    audio: Option<(super::audio::Audio, f64)>,
    /// Paused: where it stands.
    held: f64,
}

/// Where a sound stands: from where it began plus what was heard, while
/// it plays; where it was held, paused; within its length.
fn sound_at(playing: Option<(f64, f64)>, held: f64, duration: f64) -> f64 {
    playing.map_or(held, |(from, heard)| from + heard).clamp(0.0, duration.max(0.0))
}

impl Sound {
    pub fn new(loaded: SoundLoaded) -> Sound {
        Sound { path: loaded.path, wave: loaded.wave, audio: None, held: 0.0 }
    }

    pub fn duration(&self) -> f64 {
        self.wave.duration
    }

    pub fn position(&self) -> f64 {
        sound_at(self.audio.as_ref().map(|(a, from)| (*from, a.elapsed())), self.held, self.duration())
    }

    pub fn playing(&self) -> bool {
        self.audio.is_some()
    }

    /// Its loudness, 0 to 1, evenly over its length, for drawing.
    pub fn peaks(&self) -> &[f32] {
        &self.wave.peaks
    }

    /// Plays from where it stands (from the start once at its end), or
    /// pauses there. What went wrong opening the sound, said.
    pub fn toggle(&mut self) -> Result<(), String> {
        if self.audio.is_some() {
            self.held = self.position();
            self.audio = None;
            return Ok(());
        }
        // Pressed at its end: from the start again (only the press does;
        // a seek near the end plays from there).
        if self.held >= self.duration() - 0.05 {
            self.held = 0.0;
        }
        self.resume()
    }

    /// Plays from where it stands (a drag let go, playing on).
    pub fn resume(&mut self) -> Result<(), String> {
        if self.audio.is_none() {
            let audio = super::audio::Audio::start(&self.path, self.held, 1.0, None).map_err(|e| format!("{e:#}"))?;
            self.audio = Some((audio, self.held));
        }
        Ok(())
    }

    /// To `t` seconds: playing on from there if it was playing.
    pub fn seek(&mut self, t: f64) -> Result<(), String> {
        let playing = self.audio.take().is_some();
        self.held = t.clamp(0.0, self.duration());
        if playing { self.resume() } else { Ok(()) }
    }

    /// Call every screen frame while playing: stops at the end.
    pub fn tick(&mut self) {
        if self.audio.is_some() && self.position() >= self.duration() - 1e-3 {
            self.audio = None;
            self.held = self.duration();
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_sounds_clock_runs_from_where_it_began_and_stays_within_it() {
        assert_eq!(super::sound_at(Some((2.0, 1.5)), 0.0, 10.0), 3.5);
        assert_eq!(super::sound_at(None, 4.0, 10.0), 4.0);
        assert_eq!(super::sound_at(Some((9.0, 3.0)), 0.0, 10.0), 10.0);
    }
}
