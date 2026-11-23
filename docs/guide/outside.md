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

2. On the left, choose what it is: **Video**, **Music**, **Sound
   effect**, **Picture** or **Stinger pack**. The middle shows that
   kind's files, and a link fetches into it.
3. Paste the link into the field at the top. For a video or a stinger
   pack, **Quality** shows a moment later: the heights it comes in, the
   largest picked. Pick a smaller one for a smaller file.
4. To take only a stretch of it, open **▸ Only a part · a name** and
   type **From** and **to**: `0:12`, `1:02:03` or seconds. To name the
   file yourself, type a **Name**; otherwise the source's title is used.
5. Select **Fetch**.

![The Outside material view: the kinds on the left, Video chosen; a link typed with Fetch beside it, «Only a part · a name» open with From 0:12 to 0:19.](img/dailix-outside.png)

The top bar says how far it is. When it's done, a line under the bar
names the new file.

![The top bar while it fetches: «fetching 0%».](img/dailix-fetching.png)

Sounds come in as FLAC, videos and stinger packs as MP4 at the quality
picked (or as the source keeps them). A stretch is cut at its exact frames. Pictures
become PNG.

## By dropping files

Drag files from the file manager anywhere onto the Outside material
view. Each goes into its folder by its kind: a video, a picture (as
PNG), or a sound. A sound up to 30 seconds long is a sound effect; a
longer one is music. A video dropped while **Stinger pack** is chosen
goes to the stinger packs.

The file is copied. A file with the same name in that folder is never
written over: the new one becomes `name-2`.

## Look and listen

Select a file in the middle: it opens at the right.

- A video plays in the player. **▶** or **Space** plays and pauses it;
  drag the bar to go through it.
- A sound shows as its waveform. **▶** or **Space** plays and pauses
  it; select a place on the waveform, or drag along it, to go there.
- A picture shows as it is.

**✕** closes it, as does choosing another kind. A file shows under the
kind of what it is: a picture someone put in the videos' folder is
with the pictures.

![Music chosen on the left; a song framed in the middle and open at the right: its waveform, 0:00.0 of 0:40.0, its licence and credit fields empty.](img/dailix-outside-sound.png)

## The licences

Each folder's `LICENSES.md` gets a line for each new file: its name,
where it came from and when, its licence and whom to credit. When the
source says its licence and author (YouTube and Wikimedia Commons often
do), they are filled in. Otherwise they read **⚠ to check**.

The view lists each kind's files with their licence and author, or
**⚠ licence to check**; a file with no line at all counts as one to
check too. Each kind on the left and the card on the trip's page say
how many are left.

To fill one in, select the file: under its player, type its
**Licence** and **Credit** (whom to name in the film's credits) and
select **Save** or press Enter. Its line in `LICENSES.md` is written
and the ⚠ goes. **Show the folder** opens the kind's folder, to see the
file itself.

A dropped file's line names only the file, never where it was on your
computer.

## From the command line

```sh
dailix fetch <trip> <link> --kind sfx --from 0:12 --to 0:19 --name boom
dailix fetch <trip> <link> --qualities          # the heights it comes in
dailix fetch <trip> <link> --height 1080
dailix take <trip> logo.webp song.mp3
```

[Commands: Dailix](commands-dailix.md) lists their options.
