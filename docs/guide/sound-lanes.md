# Music, sound effects and voice

Besides the clips' own sound (the **Clip sound** lane), an edit has four
lanes of sound of its own, under the **Transitions** lane:

| Lane | For |
|---|---|
| **Music** | songs, one after another or crossfading |
| **SFX** | sound effects: a whoosh, a door, the sea |
| **SFX 2** | a second lane of effects, for two at once |
| **Voice** | voice-overs, recorded or brought in |

Each lane has its own colour, level, solo and mute. The Voice lane's
takes count as speech: the music is lowered under them, and the
[Mix check](mix-check.md) holds them to the speech's rules.

![The sound lanes under the timeline: a song on Music, a whoosh on SFX, a take on Voice, SFX 2 folded with its count; S and M beside each name.](img/omnix-sound-lanes.png)

## Add a sound

1. Move the playhead to where it should start.
2. In the row under the picture, select one of the add buttons:
   - **Add music under the edit** (a note with a plus): a song after the
     last song on **Music**, or at the film's start if there's none
     (whatever the playhead);
   - **Add a sound effect at the playhead, on the SFX lane** (a speaker
     with a plus);
   - **Voice-over** (a microphone with a plus), then **Add from disk…**
     in its panel: a recording at the playhead on **Voice**. To record
     one instead, see [Record a voice-over](voice-over.md).
3. Choose the file.

From the bin (**B**), the trip's sounds are listed under **Music**,
**Voice-over** and **Sound effects**, each with three buttons: **Add on
the … lane after its last sound**, **… at the playhead**, and **… at the
join of cuts nearest the playhead**. Right-click a tile in the bin's
tiles (**Shift+B**) for the same three. The [tutorial](tutorial-2-omnix.md#add-a-song)
adds a song this way.

A sound effect added where one is already playing goes to **SFX 2**, so
the two sound together; the folded SFX 2 lane opens to show it. A
sound never lies over another on its lane by itself: it goes to the
nearest free place.

## Move and trim

- Drag a sound to move it. It stops against its neighbour, or hops past
  it once you're nearer the far side. The hint beside the pointer says
  how far and where to.
- Select it, then drag an end to trim it. Its file stays put: trimming
  the start shortens it, it doesn't slide it.
- **C** splits the selected sound at the playhead; **Del** deletes it.
- **Alt+←** / **Alt+→** move the selected sound 1 ms (with **Shift**,
  10 ms), to line a beat up with a cut.
- Ends snap to joins, markers, the playhead, other sounds, and a song's
  beats when **Snap to the beats** is on. **Alt** while dragging: free.

A sound can't be moved or trimmed past the film's end. One that runs
past it (a song longer than the film) is cut back by **Trim to the
film's end** on its lane's menu (right-click the lane's name).

To move an effect between the two lanes, right-click it and select
**Move to SFX 2** (or **Move to SFX**).

## Crossfade two sounds

1. Hold **Shift**.
2. Drag one sound onto its neighbour on the same lane, or drag its end
   into it.

Where they overlap, one fades out as the other fades in; an X marks the
overlap. A sound overlaps only one neighbour at each end, and never
where a third one plays.

![Two songs on the Music lane overlapping by three seconds, an X over the overlap.](img/omnix-sound-crossfade.png)

## Fade in and out

Drag the knob at a sound's top corner along its top: left at its end for
a fade out, right at its start for a fade in. The tutorial [fades the
song out](tutorial-2-omnix.md#fade-the-song-out) this way. For a level
that changes in the middle, use the [volume line](volume.md).

## Solo, mute and a lane's level

- **S** beside a lane's name: hear that lane alone (more than one can be
  soloed). **M**: silence it. They change only what you hear while
  editing: the export and the project don't change, and they aren't
  saved.
- A lane's level: right-click the lane's name (or its empty stretch),
  and drag the slider under «**Music: whole lane** +0.0 dB» (from off to
  +6 dB). A level other than 0 shows under the lane's name. The same
  sliders are in the **Audio** panel (the speaker button at the right
  end of the row under the picture), with **Clip sound**'s.
- One sound's own level: drag its level tag up or down; double-click it
  for normal.

The lane's menu also has **Sync lock**, which keeps the lane's sounds
under their pictures when the edit gets shorter or longer before them
(see [Sync lock](explanation.md#sync-lock)), and **Normalize every clip
on …** (see [Even out levels](duck-normalise.md#normalise)).
