# Export a film

Export makes a video file of the edit, with its sound: every cut framed
and graded, the titles, overlays and transitions, and the mix of all the
sound lanes. The tutorial's [Export and save](tutorial-2-omnix.md#export-and-save)
shows the short way; this page is the **Export** panel in full.

## Export the whole film

1. Press **Ctrl+E**, or select **Export** in the top bar. The **Export**
   panel opens at the right of the picture.
2. Under **Resolution**, choose a size: **720p**, **1080p**, **1440p** or
   **2160p**.
3. Under **Format**, select **MP4** or **DaVinci Resolve**.
4. Under **Loudness**, choose a target, or **As mixed**.
5. Select **Export…**.
6. In the dialog, choose the file's place and name, and select **Save**.

![The Export panel: Resolution 1080p, Format MP4 or DaVinci Resolve, A file per cut off, Loudness As mixed, «1920 × 1080, 0:22.00».](img/omnix-export-panel.png)

The line above the button says what comes out: its size in pixels and
its length. The panel keeps your choices for the next export. **Ctrl+E**
again closes it.

### Size and shape

The resolution is the number of pixels on the picture's short side. The
shape is the **Aspect** in the top bar: at 1080p, 16:9 makes 1920 × 1080,
9:16 makes 1080 × 1920, and 1:1 makes 1080 × 1080. An edit whose aspect
is **Free** exports as 16:9.

### Format

| Format | What it is | For |
|---|---|---|
| **MP4** | H.264 picture and AAC sound. Small. | Sharing, phones, the web: plays anywhere. |
| **DaVinci Resolve** | 10-bit DNxHR HQX picture and PCM sound, in a `.mov`. Large: about 28 MB a second at 1080p. | Grading further in DaVinci Resolve (its free Linux version reads it). |

### Frame rate

There is no frame rate to choose. The film runs at the rate of its first
360 clip, or of its first video if it has none, or at 30 frames a second.
Clips filmed at another rate are converted to it, so they keep their
speed and their sound stays in step. A clip filmed at 100 frames a second
plays at its normal speed; to slow it down, see
[Change a clip's speed](speed.md).

### Loudness

How loud the whole film sounds, as streaming sites measure it (in LUFS).
The choices:

| In the list | For |
|---|---|
| **As mixed** | The sound as you hear it in Omnix, not changed. |
| **-14 LUFS · YouTube, Spotify, TikTok, Instagram** | Most films you put online. |
| **-16 LUFS · Apple, podcasts** | Apple's platforms, podcasts. |
| **-23 LUFS · Broadcast (EBU R128)** | Television. |
| **-11 LUFS · Louder (social, −11)** | Short videos that should sound loud. |

With a target, the sound of the finished film is measured once its
picture is done, and turned up or down to the target; its peaks are held
under −1.2 dBFS. The picture isn't touched. To check the mix before you
export, turn on **Mix check** in the row under the picture.

## Where the file goes

For an edit in a trip, the dialog opens in the edit's own `export`
folder (`videos/<edit>/export/`), and offers a name such as
`<edit>_1080p.mp4`. For an edit outside a trip, it opens beside the edit
file. You can choose any other place.

## Follow or stop an export

While it works, **Exporting** and how far it has got (**Exporting 42%**)
show in two places: under the button in the panel, and in the top bar in
place of **Aspect** and **Export**.


You can go on working meanwhile. The export makes the edit as it was when
you started it: changes you make now are not in this file.

- **To stop it**: select the stop button beside the bar (**Stop the
  export**). The unfinished file is removed, and the top bar says
  **Export cancelled**.
- **When it's done**: the top bar says **Exported** and the file's name.
- **If it fails**: a red line at the bottom of the window starts with
  **Export failed:** and says why.

If you close Omnix while it exports, it asks first (**Still working**).
**Stop and quit** stops the export, removes the unfinished file and then
closes.

## A file per cut, for another editor

To finish the film in another editor, such as DaVinci Resolve, export
each cut as a file of its own:

1. In the **Export** panel, under **Clips**, select **A file per cut**.
2. To give the clips their LUTs and colour effects, select **Graded**
   too. Left off, the clips are as filmed (a D-Log M clip stays log), to
   grade in the other editor.
3. Choose the **Resolution** and **Format**.
4. Select **Export clips…**.
5. In the dialog, choose a folder.

![The Export panel with A file per cut ticked and Graded under it, «4 clips, 1920 × 1080» above the Export clips… button.](img/omnix-export-clips.png)

What lands in the folder:

- each cut as `<edit> - 001.mp4`, `<edit> - 002.mp4` and on, in the
  order of the film, with the cut's own sound;
- each clip on the sound lanes as a WAV beside them, from its file at
  its own level, with no fades: `<edit> - music 001.wav`,
  `<edit> - sfx 001.wav`, `<edit> - sfx2 001.wav`, `<edit> - voice 001.wav`.

The cuts come without titles, overlays, transitions or fades: the other
editor adds its own. The loudness target doesn't apply to them.

## A 360 clip

A 360 clip exports as you framed it: the view you set at each moment
(its keyframes), in its projection (**Perspective**, **Little planet** or
**Equirect**), steadied as **Stabilisation** says and with **Rolling
shutter** as set in Settings.

It never exports as a 360 video. An **Equirect** view at the **2:1**
aspect makes a picture of the whole sphere, but the file isn't marked as
360, so players and video sites show it as a flat picture.

## Good to know

- **Export** is greyed out while the **Video** lane is empty: a song
  alone can't be exported.
- To fade the film in from black and out to black, use **Fade in** and
  **Fade out** in the **Transitions** panel.
- Omnix exports on the graphics card. Without a usable one, it works on
  the processor instead, about four times slower.

## From the command line

`omnix export` makes the same file from a saved edit, without the window:

```sh
omnix export videos/<edit>/edit.json -o film.mp4 --resolution 1080p --loudness -14
omnix export videos/<edit>/edit.json --format resolve -o film.mov
omnix export videos/<edit>/edit.json --clips --handles 1 --graded -o for-resolve
```

`--clips` writes a file per cut into the folder given with `-o`;
`--handles` adds that many seconds of footage either side of each cut,
for the other editor's transitions (the window has no handles). Without
`-o`, the film is written as `clip.mp4` in the current folder.
`--draft` makes a quick, soft draft from a 360 clip's low-resolution
copy. [Commands: Omnix](commands-omnix.md#omnix-export) lists every
option.
