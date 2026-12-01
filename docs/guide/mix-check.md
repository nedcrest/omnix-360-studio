# Check the mix

Before you export, the **Mix check** listens to the whole edit the way
the export will make it and says what a listener would hear as a fault:
music too loud under someone speaking, a sound effect that drowns the
voice, one clip of speech much quieter than the rest, peaks that may
distort, sound running past the film's end. Each finding points at the
clip to fix.

## Run the check

1. In the row under the picture, switch **Mix check** on (in a narrow
   window: the switch with the meter's bars).
2. Wait while it says **Measuring the sound…**: each sound lane is
   rendered once, then the whole film. A long edit takes a while.

The check takes the picture's place. At its top: the target it checks
against (**Against −14 LUFS**), then the whole film's loudness and its
loudest peak (**Film −17.2 LUFS · peak −0.6 dBFS**).

![The Mix check in the picture's place: the lanes as blocks as tall as they are loud, a song outlined in red under the voice, the findings listed below.](img/omnix-mix-check-view.png)

## Read it

- **The blocks**: a row per lane that has sound (**Clip sound**, then
  **Music**, **SFX**, **SFX 2**, **Voice**), in the lanes' colours.
  Each clip is a block as tall as it is loud, its loudness in LUFS over
  it where there's room.
- **Where people speak**: a faint band down every lane. That's where
  the music has to stay under the voice.
- **What breaks a rule**: its block outlined, and a mark on the check's
  ruler: red for one to fix, yellow for a hint.
- **The findings**, under the blocks, in edit order: **●** to fix,
  **○** a hint, each with where it starts and what to do. With nothing
  found it says **Nothing to fix by these rules.**

What it checks:

| Finding | The rule |
|---|---|
| The film is … LU under (or over) the target | the whole film within 1 LU of the target |
| Peaks reach … dBFS | the loudest sample under −1 dBFS |
| Speech … LU quieter (or louder) than the rest | each stretch of speech within 4 LU of the typical one |
| Music only … dB under the voice | the music at least 15 dB under the voice while it speaks |
| Sound effect … dB over the speech, or … under it: it may be lost | a sound effect no more than 6 dB over the speech's loud moments, and no more than 25 dB under them |
| Runs … s past the film's end | no sound clip after the last picture |

Speech is what Omnix knows to be speech: cleaned voices, takes on the
**Voice** lane, and clips whose sound's menu has **Its own sound is
speech** ticked (see [How it fits together](explanation.md#a-clips-voice)).

The target is the **Loudness** chosen in the Export panel; with **As
mixed** there, −14 LUFS (YouTube and most phones).

## Fix what it found

1. Select a finding in the list, a block, or a mark on the check's
   ruler. The clip is selected on the timeline and the playhead goes
   to it.
2. Fix it on the timeline: what the finding says to do is usually one
   menu item away (right-click the clip):
   - music under a voice: **Lower the music under speech** (see
     [Lower the music under speech](duck-normalise.md));
   - quiet speech: **Normalize…**, or drag its level tag up;
   - a loud sound effect: drag its level tag down;
   - past the film's end: **Trim to the film's end** on the lane's
     menu (right-click its name).
3. Select **Measure again**. The check doesn't follow the edit by
   itself: what it shows is the mix as it was when it measured.
4. Switch **Mix check** off to see the picture again.

A finding about the whole film (its loudness, its peaks) has no clip to
go to. The loudness is the export's job: choose a **Loudness** in the
Export panel and the film is brought to it. The peaks are held under
−1 dBFS when it does.

The findings stay marked along the foot of the timeline's ruler after
the check is switched off, so you can find them while you fix them.

![The timeline after the check: red marks along the ruler over the song's stretch under the voice and past the film's end.](img/omnix-mix-check-ruler.png)

## From the command line

```sh
omnix mixcheck edit.json                 # each clip's loudness, the speech, the findings
omnix mixcheck edit.json --target -16    # against another target
omnix mixcheck edit.json --every 5       # also the film's loudness every 5 s
```

See [`omnix mixcheck`](commands-omnix.md#omnix-mixcheck).
