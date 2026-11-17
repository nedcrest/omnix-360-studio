# Bring in outside material

A song, a sound effect, a meme, a logo: what you didn't film yourself.
Dailix puts each into its folder of the trip, where Omnix's bin shows
it, and notes where it came from and on what terms in that folder's
`LICENSES.md`. Half a year later you'll know whether you may publish it.

## By link

Video, music and sound effects are read with **yt-dlp**, a program of
its own (the [install page](install.md) says how to get it). Pictures
by link need nothing more.

1. On the trip's page, select **Outside material**. Its own view
   opens; **‹** goes back to the trip.

![The trip page's Outside material card: what can come in, 4 files in the trip, 2 licences to check.](img/dailix-outside-card.png)

2. Paste the link into the field under **By link**.
3. Choose what it is: **Video**, **Music**, **Sound effect** or
   **Picture**.
4. To take only a stretch of it, type **from** and **to**: `0:12`,
   `1:02:03` or seconds. To name the file yourself, type a **name**;
   otherwise the source's title is used.
5. Select **Fetch**.

![The Outside material view: the link with Fetch, its kind, from, to and name; the place to drop files; a column for each kind; a film open in the player at the right.](img/dailix-outside.png)

The top bar says how far it is. When it's done, a line under the bar
names the new file.

![The top bar while it fetches: «fetching 0%».](img/dailix-fetching.png)

Sounds come in as FLAC and videos as MP4 at most 1080p (or as the
source keeps them). A stretch is cut at its exact frames. Pictures
become PNG.

## By dropping files

Drag files from the file manager onto **Or drop files here** in the
Outside material view. Each goes into
its folder by its kind: a video, a picture (as PNG), or a sound. A sound
up to 30 seconds long is a sound effect; a longer one is music.

The file is copied. A file with the same name in that folder is never
written over: the new one becomes `name-2`.

## Look and listen

Select a file in its column: it opens at the right.

- A video plays in the player. **▶** or **Space** plays and pauses it;
  drag the bar to go through it.
- A sound shows as its waveform. **▶** or **Space** plays and pauses
  it; select a place on the waveform, or drag along it, to go there.
- A picture shows as it is.

**✕** closes it. A file shows in the column of what it is: a picture
someone put in the videos' folder is with the pictures.

![A song in the player: its waveform, the pause button, 0:01.5 of 2:49.5; the song framed in the Music column.](img/dailix-outside-sound.png)

## The licences

Each folder's `LICENSES.md` gets a line for each new file: its name,
where it came from and when, its licence and whom to credit. When the
source says its licence and author (YouTube and Wikimedia Commons often
do), they are filled in. Otherwise they read **⚠ to check**.

The view lists each kind's files with their licence and author, or
**⚠ licence to check**; a file with no line at all counts as one to
check too. The card on the trip's page says how many are left. Select a
kind's heading to open its folder, and fill the line in by hand.

A dropped file's line names only the file, never where it was on your
computer.

## From the command line

```sh
dailix fetch <trip> <link> --kind sfx --from 0:12 --to 0:19 --name boom
dailix take <trip> logo.webp song.mp3
```

[Commands: Dailix](commands-dailix.md) lists their options.
