# Record a voice-over

Talk over the film while it plays: the take lands on the **Voice**
lane at the place you started from, lined up with what you were
watching. The edit has to be saved first, since takes are kept in its
folder.

## Record a take

1. Move the playhead to where the voice should start.
2. In the row under the picture, select the microphone button,
   **Voice-over**. The **Voice-over** panel opens at the right.
3. Choose the microphone in the list.
4. Speak at your usual level and set **Gain** so the meter's loud
   words come near its right end without lighting **CLIP**.
5. With headphones on, select **Record**.
6. After the count from 3, the edit plays from the playhead: speak
   over it.
7. Select **Stop** (it shows how long you've recorded). Closing the
   panel stops the take too, and keeps it.

The take goes on the **Voice** lane where you started, selected, and the
playhead goes back there. Press **Space** to hear it.

To record a line again, delete the take first (select it, **Del**) or
move it aside: a new take never lies over another on the lane, so it
would land at the nearest free place instead, off its picture.

![The Voice-over panel: Add from disk…, the input and its channel, Gain, the level meter, Count down 3 s and Play the edit while recording ticked, Record.](img/omnix-record-panel.png)

## The panel

- **Add from disk…**: a recording you already have, onto the Voice lane
  at the playhead.
- The microphone list: each input with its kind. A Bluetooth headset or
  a webcam is warned about: a Bluetooth mic records at phone quality,
  and the headset's own playback drops to it while you record.
- **Channel** (for an input with two channels, such as an audio
  interface): which one the mic is plugged into, **1**, **2** or
  **1 + 2**.
- **Gain**: the input's own volume, as in the system's sound settings.
  Over 100 % it's turned up digitally, and the noise rises with the
  voice.
- The meter, the peak in dB, and **CLIP**, which stays lit once the
  sound went over the top; select it to clear it.
- **Count down 3 s**: the three seconds to get ready, left out of the
  take.
- **Play the edit while recording**: the edit plays as you speak. Use
  headphones: through speakers, the mic records the edit too.

![A take on the Voice lane from 0:04, selected, under the clips it was spoken to, the song on Music above it.](img/omnix-voice-take.png)

## Where the takes go

Into the trip's (or the project's) `02_audio/voiceover/` folder, as
`VO_<date>_<time>_take01.wav`, numbered on. They're listed in the bin
under **Voice-over**, to put on the lane again with its buttons.

## After recording

- Trim and move the take like any sound clip (see [Music, sound
  effects and voice](sound-lanes.md)).
- **Normalize every clip on Voice…** on the Voice lane's menu
  (right-click its name) brings the takes to the same loudness (see
  [Even out levels](duck-normalise.md#normalise)).
- A take on the Voice lane counts as speech: **Lower the music under
  speech** lowers the music under it.

## Good to know

- The take is lined up by when the first sound came in against when the
  edit was at the playhead, less the time sound takes to the ears and
  back (more for a Bluetooth headset). If it still sits a hair late or
  early, drag it, or select it and press **Alt+←** / **Alt+→** (1 ms,
  with **Shift** 10 ms).
- Nothing recorded after the countdown, or an input that stops, is
  said in the panel, in red.
- Recording works with PipeWire or PulseAudio, on Linux.
