# Lower the music under speech, even out levels

Two jobs that would otherwise mean drawing levels by hand:

- **Lowering the music under speech** (ducking): the music dips
  wherever someone speaks and comes back up after, so every word is
  heard.
- **Normalising**: each clip measured and given the level that brings it
  to the same loudness, so a quiet clip and a loud one sound alike;
  **evening out** also lifts the quiet stretches inside a clip.

Both work from the clip's original sound: doing one again replaces what
it did before, it never adds to it (see [Sound from the
original](explanation.md#sound-from-the-original)).

## Lower the music under speech

1. Select the speaker button at the right end of the row under the
   picture: the **Audio** panel opens.
2. Under **Music under speech**, drag the slider to how far down the
   music goes (3 to 30 dB; 18 to start).
3. Select **Lower the music under speech**.

The same is on a song's right-click menu and on the **Music** lane's
menu (right-click its name): **Lower the music under speech (−18 dB)**,
at the depth the slider has.

![The Audio panel's Music under speech at −18 dB; the song on the Music lane dipping under each stretch of the voice on the Voice lane.](img/omnix-duck.png)

Each song gets volume points on its own line: down 0.3 s before the
speech, so the first word is clear, back up over 0.6 s after it. Pauses
shorter than 0.8 s stay down, so the music doesn't pump between
sentences. They're ordinary points: drag one to change it, as on any
[volume line](volume.md). **Ctrl+Z** takes the whole lowering back.

Pressing it again, with another depth or after adding a take, replaces
the lowering; points you moved by hand keep your change.

Where the speech is, Omnix knows from:

- the cleaned voices chosen for the clips (see [A clip's
  voice](explanation.md#a-clips-voice));
- the takes on the **Voice** lane;
- clips whose sound is marked as speech: right-click the clip's sound on
  **Clip sound** and select **Its own sound is speech**.

A muted clip or take doesn't count. With none of these, Omnix says there
is no speech to lower the music under, and nothing changes.

## Normalise

1. Right-click a clip's sound on **Clip sound** (or a sound clip on
   **Music**, **SFX** or **Voice**) and select **Normalize…**.
2. In the **Normalize sound** dialog, choose what: **All cuts**, this
   one, or **Every clip on** its lane.
3. Leave **Even out quiet and loud stretches** ticked (it is at first):
   it lifts quiet words without pushing the loud ones into distortion.
4. Select **Start**.

Each clip is measured in turn, with a bar and **Cancel**; then a line
says what changed («4 clips done. Levels from +3.2 to +11.8 dB.»).
Select **Close**. The whole run is one step for **Ctrl+Z**; a stopped run
keeps what it finished.

![The Normalize sound dialog: All cuts or Cut 2 chosen, Even out quiet and loud stretches ticked, speech to −16 LUFS, Cancel and Start.](img/omnix-normalize.png)

Other ways to open it: **Normalize every cut (…)…** on the **Clip
sound** lane's menu, **Normalize every clip on Voice…** (or Music, SFX)
on a sound lane's menu (right-click its name), **Normalize sound…** at
the foot of the **Audio** panel (the selected cut, or all of them).

Each clip is brought to −16 LUFS, the loudness of clear speech, by at
most 24 dB either way. A clip with no sound is left as it was.

### Even out one clip

On a sound's right-click menu, under **Clean up**, **Even out quiet and
loud** switches the evening on or off for that clip alone; it's measured
again, and given its level, at once.

## Lower one sound for a voice-over

Sometimes one clip should step back, not the whole song: a clip's own
sound under a voice-over, say. Right-click it and select **Lower for
voice-over (-12 dB)**: 12 dB under its normal level, whatever its level
was. **Back to normal level** (shown once it's lowered) puts it back.

## Good to know

- Normalising sets the clip's level: a level you dragged by hand on
  its level tag is replaced. Lowering for a voice-over starts from the
  normal level too, so pressing it twice lowers it once.
- A song normalised comes out as loud as speech. Lower the song, or
  the **Music** lane, afterwards, or lower it under speech.
- **Back to the original** on a sound's menu takes everything off it:
  its level, evening, points (and so its lowering under speech), fades
  and mute.
- How loud the whole film is, is the export's **Loudness** setting, not
  this; the [Mix check](mix-check.md) shows whether the levels work
  together.

## From the command line

```sh
omnix duck edit.json --depth 18 -o edit.json       # lower the music under speech
omnix normalize edit.json --even -o edit.json      # every cut, evened out
omnix normalize edit.json --track voice -o edit.json
```

`--ops` on either prints the ops instead (`duck`, `normalized`) for
`omnix apply`. See [`omnix duck`](commands-omnix.md#omnix-duck) and
[`omnix normalize`](commands-omnix.md#omnix-normalize).
