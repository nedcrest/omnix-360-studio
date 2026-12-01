# If something goes wrong

Each problem below starts with what you see, then why it happens and what
to do. Omnix shows its errors as a red line at the bottom of the window
(on the start screen, under the buttons); Dailix as a red line under its
top bar, closed with its **✕**.

## A clip won't open, and the error mentions ffprobe or ffmpeg

**What you see**: opening a clip fails with an error that says
`running ffprobe` (or `running ffmpeg`), often followed by `No such file
or directory`. Dailix can't read videos or make their posters.

**Why**: both programs read and write video through **ffmpeg** and
**ffprobe**, two programs of their own, and can't find them. Each looks
first beside itself (in a folder `ffmpeg` next to `omnix`, or right next
to it), then on your `PATH`.

**What to do**: install ffmpeg (on Debian or Ubuntu,
`sudo apt install ffmpeg`), then open the clip again. The release's
`install.sh` checks for both and says `Missing:` and their names if they
aren't there.

## Something fails with ffmpeg's own words in the error

**What you see**: clips open, but an export, a voice or a fetched file
fails, and the error quotes ffmpeg (an option or filter it doesn't know,
say).

**Why**: neither program checks which version of ffmpeg you have. An old
one, from an older distribution, may lack something they ask of it.

**What to do**: check the version with `ffmpeg -version` and install a
newer one. To use a newer build without replacing the system's, put
`ffmpeg` and `ffprobe` in a folder named `ffmpeg` beside `omnix`.

## Playing is slow and the export takes long: no graphics card in use

**What you see**: 360 clips play in jerks; exporting takes far longer
than the film lasts. While **Framing** is on, the top bar shows an icon
that says **Decoding in software: no GPU decoder worked here**.

**Why**: Omnix decodes video and draws the 360 picture on the graphics
card, through Vulkan. Where no decoder on the card works, it decodes on
the processor instead; where no card can be used at all, the export draws
on the processor too, about four times slower.

**What to do**:

1. Install your card's Vulkan driver (on Debian or Ubuntu, Mesa's
   `mesa-vulkan-drivers`, or your vendor's driver), and restart Omnix.
2. While **Framing** is on, hold the pointer over the icon in the top
   bar: it names the decoder in use (**Vulkan Video**, **VA-API** or
   **CUDA**) or says it decodes in software.
3. If one decoder gives a broken picture, start Omnix with another, for
   example `omnix play --hwaccel vaapi`, or `--hwaccel software`.

## A clip's file moved: the edit opens with cuts missing

**What you see**: opening an edit, a red line says what was left out:
**Left out cuts of missing clips:**, **Left out missing Music:** (or
SFX, Voice), **Left out missing overlays:**, or **Missing sound files,
playing the clips' own:**, each followed by the files' paths.

**Why**: those files are no longer where the edit says. The edit opens
without them rather than not at all. A file inside the trip is kept by
its place in the trip, so moving or renaming the **whole** trip folder
is fine; a file moved within it, or from outside it, is lost to the edit.

**What to do**:

1. Don't save: the edit would be saved without them. Omnix counts the
   edit as changed, and asks before closing.
2. Close the edit without saving.
3. Put the files back at the paths the red line names.
4. Open the edit again.

## Playback stutters

**What you see**: the picture jerks or freezes while playing, or dragging
the playhead is slow.

**Why and what to do**, by kind of clip:

- **A 360 clip**: turn **Framing** on. In the top bar's **360 view**
  group, set **Source** to **Proxy (LRF)**, the camera's small copy,
  quick to decode. Turn **Full res** off too, so a paused frame isn't
  decoded from the full-size file.
- **10-bit**: in **Settings** > **Picture**, **10-bit** off moves half
  the data. It applies from the next clip or seek.
- **An ordinary video, opened for the first time**: Omnix makes a small
  quick copy of it in the background, for dragging the playhead. Until
  it's made, dragging is slow; after that, and on every later opening, it
  is quick.
- **Any clip, opened for the first time**: Omnix reads it through once
  and keeps what it learns in its cache, so it opens at once the next
  time. To do that ahead of time for a folder of 360 clips, run
  `omnix cache add <folder>`.

## The sound jumps or is out of step

- **While playing, the sound jumps back or repeats**: the picture fell
  more than half a second behind, and the sound started again from the
  picture rather than run ahead of it. Make playback lighter, as under
  [Playback stutters](#playback-stutters).
- **A voice-over you recorded is a little late or early**: Omnix moves
  each take by the usual delay of the sound out to your ears and back in
  from the microphone (0.04 s; 0.25 s for a Bluetooth headset). Your own
  setup may differ: drag the take along the **Voice** lane until it fits.
  A Bluetooth microphone also records at phone quality; the recorder
  warns of it.

## Omnix closed by itself

**What you see**: the window disappears while you work.

**Why**: a fault in Omnix. Each one is written, with the time, the
version and where it happened, to a file `crash.log` in Omnix's cache
folder:

| System | `crash.log` is in |
|---|---|
| Linux | `~/.cache/omnix/` (or `$XDG_CACHE_HOME/omnix/`) |
| macOS | `~/Library/Caches/omnix/` |
| Windows | `%LOCALAPPDATA%\omnix\` |

It stays there when the cache is moved (`omnix cache move`) or cleared
(`omnix cache clear`).

**What to do**: open Omnix again and your edit. Changes made since the
last save are lost: save often (**Ctrl+S**). Then report it, with the
crash's entry from `crash.log` (see [Report a problem](#report-a-problem)).

Dailix keeps no such log, but writes your marking to the trip as you go.
If it closes by itself, start it again from a terminal (`dailix`) and do
the same thing: what it prints says why.

## Dailix can't open Omnix

**What you see**: after **→ Omnix**, the red line says the edit was **not
opened: omnix wasn't found (OMNIX_BIN)**. The edit itself is made, and
listed under **Edits** on the trip's page.

**Why**: Dailix looks for Omnix, in this order: the file named by
`OMNIX_BIN`; in its own folder; beside its AppImage, as
`Omnix-x86_64.AppImage`; on your `PATH`; then as a build in a repository
`omnix-360-studio` beside Dailix's. It found none.

**What to do**: install Omnix as on [Install and first run](install.md):
both with `install.sh`, or both AppImages in one folder under their
release names. Or set `OMNIX_BIN` to the `omnix` program. Then select the
edit under **Edits** to open it.

Omnix's **New trip in Dailix…** finds Dailix the same way; if it can't,
it says **dailix wasn't found (DAILIX_BIN)**.

## Making a voice fails

**What you see**: after **Make** in a clip's **Voice** section, the red
line says **deep-filter isn't here**.

**Why**: the **dnn** recipes use DeepFilterNet's `deep-filter`, a program
of its own, which isn't installed.

**What to do**: put `deep-filter` on your `PATH` or in
`~/.config/dailix/tools`, or use the **eq** recipe, which needs only
ffmpeg. See [Clean a voice and choose it](voices.md).

## The cache takes too much room

**What you see**: the disk fills up; `~/.cache/omnix` is large.

**Why**: the cache keeps, for every clip Omnix has opened, its motion
data, thumbnails, waveforms and quick copies. It can always be made
again: clearing it loses nothing but time.

**What to do**, from a terminal:

```sh
omnix cache                         # where it is and how big
omnix cache clear --older-than 30   # entries no clip used for 30 days
omnix cache clear                   # all of it
omnix cache move /mnt/big/omnix     # keep it on another disk from now on
```

## Report a problem

Report it on [Omnix's issues
page](https://github.com/nedcrest/omnix-360-studio/issues), for Dailix
too. Say what you did, what you expected and what happened; add the
version (`omnix --version`, `dailix --version`), your system and graphics
card, the red line's words, and for a crash its entry from `crash.log`.
