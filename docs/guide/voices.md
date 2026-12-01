# Clean a voice and choose it

A camera's microphone hears the wind, the sea and the traffic as loudly
as the person talking. Dailix makes **cleaned voices** of a clip: new
versions of its sound with the noise taken down, kept beside the trip's
clips. You listen to them against the original, choose one, and Omnix
plays it in that clip's cuts. [A clip's voice](explanation.md#a-clips-voice)
says why it works this way.

## What you need

The **dnn** recipes use **DeepFilterNet**, a program of its own: its
`deep-filter` has to be on your `PATH` or in Dailix's tools folder
(`~/.config/dailix/tools`). Get it from [DeepFilterNet's
releases](https://github.com/Rikorose/DeepFilterNet/releases). The
**eq** recipe needs only ffmpeg.

## The recipes

| Recipe | What it does |
|---|---|
| **dnn6** | DeepFilterNet, taking the noise down by 6 dB at most. The default. |
| **dnn12** | 12 dB at most: cleaner, but a word is lost more often. |
| **dnn24** | 24 dB at most: clearly cleaner, but quiet phrases go. |
| **eq** | Nothing taken away; the words lifted above the rumble. For wind. |

Each is made from the clip's original sound, never from another voice.

## Make a cleaned voice

1. On the trip's page, select **Open the sheet**.
2. Select the clip's tile. It opens in the pane at the right.
3. Under the player, find the **▾ Voice** section. If it shows
   **▸ Voice**, select it to open it.
4. Beside **Clean-up**, choose a recipe in the list. The first one not
   made yet is already chosen.
5. Select **Make**.

The button reads **Making dnn6…** while it works, which takes a while
for a long clip. You can go on to other clips meanwhile. When it's done,
the voice gets a button of its own in the row above.

![A clip's Voice section in Dailix: Original −21 ticked and a cleaned eq −15 beside it; Use for the edit; Clean-up with eq chosen and the Make button.](img/dailix-voices-row.png)

Hold the pointer over **Make** to read what the chosen recipe does. To
make a voice again, choose its recipe and select **Make**: the new one
replaces it.

## Listen and compare

The row starts with **Original**, the clip's own sound, then each voice
made. The number beside each name is how loud it was made, in LUFS.

1. Select a voice's button. It lights up.
2. Press **Space** to play the clip with that sound.
3. Select another, and listen to the same place again.

Each one plays at the same loudness (−20 LUFS), so a louder one doesn't
sound better only for being louder. Once the clip has a voice made by a
**dnn** recipe, a thin green line under the strip shows where people
talk (**eq** keeps the wind, so it isn't used for this).


## Choose the one for the edit

1. Select the voice's button.
2. Select **Use for the edit**.

A ✓ marks it. To go back to the clip's own sound, select **Original**,
then **Use for the edit**.

Edits made from now on with **→ Omnix** play the chosen voice in that
clip's cuts. An edit made earlier gets it when you next open it in
Omnix: Omnix asks **Voices chosen in Dailix**, and **Use them** puts each
chosen voice in its cuts (**Keep as it is** leaves them, and doesn't ask
again).

## Change it in Omnix

1. On the **Clip sound** lane, right-click the cut's sound.
2. Under **Voice**, select what it should play: **Its own sound**, or a
   **Cleaned voice**. The one chosen in Dailix says **· chosen in
   Dailix**.

![A clip's sound menu in Omnix: Level, Volume line and Clean up groups, then the Voice group with Its own sound ticked and Its own sound is speech; a clip with cleaned voices lists them there too.](img/dailix-voices-omnix-menu.png)

A ✓ marks what the cut plays. Its level is set again from how loud that
voice is over the cut, so a quiet voice isn't lost. **Ctrl+Z** takes the
change back. Only the cleaned voices of the cut's own clip are listed,
and only for an edit in a trip.

**Its own sound is speech**, in the same group, says the clip's own
sound is talk worth keeping clear, a recording that needs no cleaning.
**Lower the music under speech** then lowers the music under it, as under
the cleaned voices.

### Clean up in Omnix itself

The same menu has a **Clean up** group, which works differently. Its
three filters change the sound as it plays and exports, without making a
file, on whatever the cut plays (its own sound or a cleaned voice):

- **Even out quiet and loud**: quiet stretches lifted, loud ones left.
- **Cut the low rumble (wind)**: takes away the low hum of wind and
  handling.
- **Clean up steady noise**: takes down hiss, hum and an engine's drone,
  but not gusts.

Select one to turn it on; select it again to turn it off.

## Good to know

- A clip's voices are kept in its trip, in
  `dailix/voice/<day>/<clip>/` (a `.flac` file per recipe). Deleting them
  loses nothing but time: they can be made again from the original.
- If a voice file goes missing, the cut plays its clip's own sound
  instead.
- If making a voice fails, a red line under the top bar says why, such
  as `deep-filter isn't here`. Close it with its **✕**.

## From the command line

`<clip>` is the day and the file, as `2025-08-14/DJI_0042.MP4`:

```sh
dailix voice list <trip>                        # each clip's voices, * the one used
dailix voice make <trip> <clip> --recipe dnn12  # dnn6 without --recipe
dailix voice use <trip> <clip> dnn12            # without a recipe: its own sound
dailix voice speech <trip> <clip>               # where it holds speech
dailix voice measure <trip>                     # the loudness of voices not measured yet
```

[Commands: Dailix](commands-dailix.md#dailix-voice) lists them.
