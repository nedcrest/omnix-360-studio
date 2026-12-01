# Colour a clip

Phones and cameras rarely agree: one clip comes out blue in the shade,
the next too dark against the sky. The **Effects** panel puts each
clip's light and colour right, measures it for you if you like, and can
give one clip's look to all the others.

## Open the Effects panel

1. Select the clip on **Video**.
2. Press **G**, or select **Effects** in the row under the picture.

The panel opens at the right of the picture and names the clip at its
top (**Cut 2 · …**). With nothing selected, it works on the clip under
the playhead. If the playhead is off the selected clip, a note says so
and nothing changes until you select **Go to it**.

Its groups, top to bottom; select a group's name to fold it:

| Group | What's in it |
|---|---|
| **Scopes** | The picture's levels, measured (folded at first) |
| **Frame** | An ordinary clip's frame: see [Move the frame](frame.md) |
| **Light** | **Levels** (**Black**, **White**), **Exposure**, **Contrast**, **Highlights**, **Shadows** |
| **Colour** | **White balance**, **Temperature**, **Tint**, **Saturation**, **Vibrance** |
| **Look** | The **LUT** and its **Strength**, and a **Style** (Old film, VHS, Cyberpunk, Glow, Soft focus) |
| **Finish** | **Vignette** (its shape beside: Round, Top, Bottom, Sides) and **Opacity** |

Hold the pointer over a slider to read what it does. **Extended view**
at the top lays the groups side by side, for a wide screen.

![The Effects panel in its extended view on the beach clip: Scopes open with the histogram and the waveform, «Black 21 · White 234 · crushed 0.0 % · blown 0.0 %», Frame folded, Light with Exposure at +0.30 EV.](img/omnix-effects-panel.png)

## Set it by hand

1. Drag a slider. The picture changes as you drag.
2. To take one effect back, select **↺** beside it. **↺** beside a
   group's name takes the whole group back; **↺ All** at the top takes
   every effect off the clip.

A slider sets the value for the whole clip. For a look that changes
as the clip plays, see [Change a clip's look as it plays](look.md).

To put a cast right by eye: select the picker beside **White balance**,
then draw a box over something that should be grey or white (a cloud,
a wall). **Esc** cancels.

## Let Omnix measure it: Auto colour

1. Select **Auto** at the top of the panel.
2. Wait a few seconds while it says **Measuring…**.

Omnix looks at a dozen frames across the clip and sets its levels,
exposure and white balance: carefully, so nothing moves for a small
difference. It's one step: **Ctrl+Z** takes it all back. Change any
slider after.

The **Auto** beside **Levels** does only the levels: the clip's
darkest to black, its brightest to white.

## Read the scopes

Open **Scopes** at the top of the panel. You see:

- a **histogram**: how much of the picture is at each brightness, in red,
  green, blue and white;
- a **waveform**: brightness up the side, across the picture left to
  right;
- a line: **Black** and **White** (the darkest and brightest of 255),
  how much is **crushed** (pure black) and **blown** (pure white).

They show the clip as graded, its LUT and style on, without text and
pictures over it. A sky that's **blown**: lower **Highlights**. Shadows

## Use a LUT

A **LUT** turns the picture's colours into others before the effects:
the usual one makes D-Log M footage look normal; others are a look.

1. Put the `.cube` file in the trip's `09_luts` folder, or add it to
   the library in **Settings** > **Picture** > **LUTs** with **Add
   LUT…**.
2. In the **Effects** panel, under **Look**, open the **LUT** list and
   select it.
3. Drag **Strength** under it: less mixes in the picture as filmed.

A LUT dropped in the trip's folder shows the next time you open the
list. Clips filmed in D-Log M say so beside **LUT**, and get the LUT set
in **Settings** > **Picture** > **LUTs** > **For D-Log M clips** when they're
added. More in [Settings and files](settings-and-files.md).

## Give the look to every clip

1. Colour one clip as you want it, the playhead on it.
2. Select **To all cuts** at the top of the panel (the button beside
   **Auto**).

Every other clip gets this clip's effects as they are at the playhead,
replacing its own. The LUT chosen and the style stay as each clip had
them. **Ctrl+Z** takes it back in one step.
