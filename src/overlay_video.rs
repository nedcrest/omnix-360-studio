//! A video on the overlay lane (gap 4): its frames, decoded as the edit
//! goes, to draw where a picture would be. One feed per item: ffmpeg
//! decodes forward from where it's asked; a step back, or a jump of more
//! than a second ahead, starts it again there. Past the file's end its
//! last frame holds.

use crate::ffmpeg::{self, Hwaccel};
use crate::overlay::Picture;
use anyhow::{Context, Result};
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// How far ahead a feed reads on rather than starting again: decoding a
/// second of frames costs less than a new decoder.
const READ_ON: f64 = 1.0;

pub struct VideoFeed {
    input: PathBuf,
    flat: ffmpeg::Flat,
    size: (u32, u32),
    fps: f64,
    decoder: Option<ffmpeg::Decoder>,
    /// The time (its own) of the next frame the decoder gives.
    next: f64,
    /// The frame shown last, and its time.
    current: Option<(f64, Arc<Picture>)>,
}

/// `(w, h)` scaled to fit inside `most` (each side), even, never larger.
pub fn fit((w, h): (u32, u32), (mw, mh): (u32, u32)) -> (u32, u32) {
    let k = (mw as f64 / w.max(1) as f64).min(mh as f64 / h.max(1) as f64).min(1.0);
    let even = |v: f64| ((v / 2.0).round() as u32 * 2).max(2);
    (even(w as f64 * k), even(h as f64 * k))
}

impl VideoFeed {
    /// A feed of `input` at `fps`, its frames no bigger than `most`.
    pub fn new(input: &Path, most: (u32, u32), fps: f64) -> Result<Self> {
        let flat = ffmpeg::flat(input)?.with_context(|| format!("{}: a 360 video can't go on the overlay lane", input.display()))?;
        let size = fit(flat.size(), most);
        Ok(VideoFeed { input: input.to_owned(), flat, size, fps: fps.max(1.0), decoder: None, next: 0.0, current: None })
    }

    /// Its frame at `t`, its own time.
    pub fn frame_at(&mut self, t: f64) -> Result<Arc<Picture>> {
        let step = 1.0 / self.fps;
        if let Some((at, p)) = &self.current
            && (t - at).abs() < step / 2.0
        {
            return Ok(p.clone());
        }
        if self.decoder.is_none() || t < self.next - step / 2.0 || t > self.next + READ_ON {
            let out = self.flat.out(Some(self.size), Some(self.fps));
            self.decoder = Some(ffmpeg::Decoder::with(&self.input, self.flat.track, t.max(0.0), Hwaccel::Software, (self.size.0 as usize, self.size.1 as usize), out)?);
            self.next = t.max(0.0);
        }
        let decoder = self.decoder.as_mut().expect("started above");
        loop {
            let Some(frame) = decoder.next()? else {
                // Past its end: its last frame holds (black if it had none).
                return Ok(self.current.as_ref().map_or_else(|| Arc::new(black(self.size)), |(_, p)| p.clone()));
            };
            let at = self.next;
            self.next += step;
            if at + step / 2.0 >= t {
                let p = Arc::new(picture_of(&frame));
                self.current = Some((at, p.clone()));
                return Ok(p);
            }
        }
    }
}

/// A feed on a thread of its own, for the player: asked for its frame at
/// a time, it decodes off the window's thread, the latest ask winning;
/// the window draws whatever came last. Stopped when dropped.
pub struct Live {
    want: Arc<(std::sync::Mutex<Option<f64>>, std::sync::Condvar)>,
    got: Arc<std::sync::Mutex<Option<Got>>>,
    stop: Arc<std::sync::atomic::AtomicBool>,
    /// Asked and not answered yet (the ask taken counts till its frame).
    pending: Arc<std::sync::atomic::AtomicBool>,
}

/// The player's live feeds, by item, its file and its dress.
pub type Feeds = std::collections::HashMap<(crate::project::Id, PathBuf, Option<crate::dress::Kind>), Live>;

/// A frame made: its time, its id, the picture.
type Got = (f64, u64, Arc<Picture>);

/// Tells frames apart for the GPU: each new one is uploaded once.
static NEXT_FRAME: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1 << 40);

impl Live {
    /// `input`'s frames no bigger than `most`, at `fps`, dressed as `kind`
    /// says if it does.
    pub fn start(input: PathBuf, most: (u32, u32), fps: f64, kind: Option<crate::dress::Kind>) -> Live {
        let live = Live { want: Default::default(), got: Default::default(), stop: Default::default(), pending: Default::default() };
        let (want, got, stop, pending) = (live.want.clone(), live.got.clone(), live.stop.clone(), live.pending.clone());
        std::thread::spawn(move || {
            let mut feed = match VideoFeed::new(&input, most, fps) {
                Ok(f) => f,
                Err(e) => return eprintln!("{}: {e:#}", input.display()),
            };
            loop {
                let t = {
                    let (lock, ready) = &*want;
                    let mut asked = lock.lock().unwrap();
                    while asked.is_none() && !stop.load(std::sync::atomic::Ordering::Relaxed) {
                        asked = ready.wait(asked).unwrap();
                    }
                    if stop.load(std::sync::atomic::Ordering::Relaxed) {
                        return;
                    }
                    asked.take().expect("waited for it")
                };
                match feed.frame_at(t) {
                    Ok(p) => {
                        let p = kind.map_or(p.clone(), |k| Arc::new(crate::dress::dress(&p, k)));
                        let id = NEXT_FRAME.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        *got.lock().unwrap() = Some((t, id, p));
                        if want.0.lock().unwrap().is_none() {
                            pending.store(false, std::sync::atomic::Ordering::Relaxed);
                        }
                    }
                    Err(e) => {
                        pending.store(false, std::sync::atomic::Ordering::Relaxed);
                        return eprintln!("{}: {e:#}", input.display());
                    }
                }
            }
        });
        live
    }

    /// Asks for its frame at `t` (its own time), unless that's the one it has.
    pub fn ask(&self, t: f64, fps: f64) {
        if self.got.lock().unwrap().as_ref().is_some_and(|(at, _, _)| (at - t).abs() < 0.5 / fps.max(1.0)) {
            return;
        }
        let (lock, ready) = &*self.want;
        *lock.lock().unwrap() = Some(t);
        self.pending.store(true, std::sync::atomic::Ordering::Relaxed);
        ready.notify_one();
    }

    /// Whether an ask waits for its frame (the window keeps drawing till
    /// it's in).
    pub fn waiting(&self) -> bool {
        self.pending.load(std::sync::atomic::Ordering::Relaxed)
    }

    /// The last frame it made, and its id.
    pub fn latest(&self) -> Option<(u64, Arc<Picture>)> {
        self.got.lock().unwrap().as_ref().map(|(_, id, p)| (*id, p.clone()))
    }
}

impl Drop for Live {
    fn drop(&mut self) {
        self.stop.store(true, std::sync::atomic::Ordering::Relaxed);
        self.want.1.notify_one();
    }
}

/// An RGB frame as an overlay's picture, opaque.
fn picture_of(frame: &crate::stitch::Frame) -> Picture {
    let px = frame.width * frame.height;
    let mut rgba = Vec::with_capacity(px * 4);
    for p in frame.rgb.as_chunks::<3>().0.iter().take(px) {
        rgba.extend_from_slice(&[p[0], p[1], p[2], 255]);
    }
    Picture { width: frame.width, height: frame.height, rgba, natural: None, order: None }
}

fn black((w, h): (u32, u32)) -> Picture {
    Picture { width: w as usize, height: h as usize, rgba: [0, 0, 0, 255].repeat((w * h) as usize), natural: None, order: None }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_video_fits_the_frame_without_growing() {
        assert_eq!(fit((3840, 2160), (1920, 1080)), (1920, 1080));
        assert_eq!(fit((1080, 1920), (1920, 1080)), (608, 1080));
        assert_eq!(fit((640, 360), (1920, 1080)), (640, 360));
    }

    /// A second of red, then a second of blue, 64×36 at 10 fps.
    pub(crate) fn red_then_blue(dir: &Path) -> PathBuf {
        let path = dir.join("red-blue.mp4");
        let status = ffmpeg::tool("ffmpeg")
            .args(["-v", "error", "-y", "-f", "lavfi", "-i", "color=red:s=64x36:r=10:d=1", "-f", "lavfi", "-i", "color=blue:s=64x36:r=10:d=1"])
            .args(["-filter_complex", "[0][1]concat=n=2:v=1[v]", "-map", "[v]", "-pix_fmt", "yuv420p", "-c:v", "libx264"])
            .arg(&path)
            .status()
            .unwrap();
        assert!(status.success());
        path
    }

    #[test]
    fn a_feed_gives_the_frame_at_its_time_forward_back_and_past_its_end() {
        let dir = std::env::temp_dir().join(format!("omnix-overlay-video-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let video = red_then_blue(&dir);
        let mut feed = VideoFeed::new(&video, (1920, 1080), 10.0).unwrap();
        let colour = |p: &Picture| [p.rgba[0], p.rgba[1], p.rgba[2]];
        let red = |c: [u8; 3]| c[0] > 200 && c[2] < 60;
        let blue = |c: [u8; 3]| c[2] > 200 && c[0] < 60;
        assert!(red(colour(&feed.frame_at(0.3).unwrap())));
        assert!(blue(colour(&feed.frame_at(1.5).unwrap())), "read on");
        assert!(red(colour(&feed.frame_at(0.2).unwrap())), "a step back starts again");
        assert!(blue(colour(&feed.frame_at(1.8).unwrap())), "a jump ahead");
        let last = feed.frame_at(5.0).unwrap();
        assert!(blue(colour(&last)) && (last.width, last.height) == (64, 36), "its last frame holds");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_live_feed_answers_its_latest_ask_off_the_thread() {
        let dir = std::env::temp_dir().join(format!("omnix-overlay-video-live-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let live = Live::start(red_then_blue(&dir), (64, 36), 10.0, None);
        live.ask(1.5, 10.0);
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        while live.waiting() && std::time::Instant::now() < deadline {
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        let (id, p) = live.latest().expect("a frame came");
        assert!(p.rgba[2] > 200 && !live.waiting(), "blue, at 1.5 s");
        live.ask(1.5, 10.0);
        assert!(!live.waiting() && live.latest().unwrap().0 == id, "the frame it has isn't asked for again");
        drop(live);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn the_exports_overlays_draw_a_video_items_frame_at_its_own_time() {
        use crate::overlay::{Item, Lane, Overlays};
        let dir = std::env::temp_dir().join(format!("omnix-overlay-video-burn-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let video = red_then_blue(&dir);
        // At edit time 10, its own 0.5-2.0: red till 10.5, blue after.
        let item = Item { id: 1, input: video, text: None, at: 10.0, start: 0.5, end: 2.0, motion: vec![], effects: vec![], bars: None, automation: vec![], kind: None, style: None, group: None };
        let lane = Lane { items: vec![item], ..Default::default() };
        let overlays = Overlays::at_rate(vec![&lane], (64, 36), 10.0, Default::default(), 30.0).unwrap();
        let centre = |t: f64| {
            let mut f = crate::stitch::Frame { width: 64, height: 36, rgb: vec![0; 64 * 36 * 3], deep: false };
            overlays.draw(&mut f, t);
            let i = (18 * 64 + 32) * 3;
            [f.rgb[i], f.rgb[i + 1], f.rgb[i + 2]]
        };
        assert!(centre(10.2)[0] > 200, "red: its own 0.7 s");
        assert!(centre(11.0)[2] > 200, "blue: its own 1.5 s");
        assert_eq!(centre(9.0), [0, 0, 0], "not yet on");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
