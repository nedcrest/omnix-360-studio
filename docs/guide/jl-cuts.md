# Let a clip's sound start early or run on

A cut's sound doesn't have to start and stop with its picture. Let the
waves be heard a second before the shore comes on (a **J cut**), or let
the scooter's engine run on under the next shot (an **L cut**). It's
one of the oldest ways to make a join feel smooth. The joins of the
picture stay where they are; only the sound moves.

## Start the sound early (J cut)

1. Select the cut, on **Video** or on **Clip sound**. Its sound on
   **Clip sound** gets a handle at each end.
2. Drag the sound's left handle to the left, under the cut before.
   The hint beside the pointer says how far: «sound 1.0 s past the
   picture».

## Let it run on (L cut)

1. Select the cut.
2. Drag the sound's right handle to the right, under the cut after.

Over the stretch where they meet, both sounds play, each at its own
level. To blend them, fade the one that's extended: drag the fade knob
at its top corner (see [Shape a clip's volume](volume.md)).

![The shore's sound on Clip sound starting a second before its picture, under the end of the road; its block framed apart from the picture's join.](img/omnix-jl-cut.png)

A sound pulled off its picture is drawn with a frame of its own, so you
can tell it from one that ends where the picture does. A drag is one
step for **Ctrl+Z**.

## Stop the sound short

Drag a handle inward instead: the picture goes on in silence (for
music or a voice-over to have the moment). The hint says «sound 1.5 s
short».

## Snapping

While you drag, the sound's edge snaps to the joins (its own picture's
too, to put it back), to the sound edges of the cuts beside it, and to
the other things a drag snaps to: the playhead, markers, sound clips.
A yellow line shows where it lands. Hold **Alt** to drag free; **N**
turns snapping off and on.

## Put it back

Right-click the cut's sound on **Clip sound** and select **Sound back to
the picture's edges** (under **Placement**). It's on the menu only while
the sound is pulled off its picture.

## The limits

- The handle is yellow while the clip has more sound beyond it, red at
  the file's start or end: the sound can't reach further than its file.
- A sound stays at least 0.2 s long.
- Only a cut at normal speed can have its sound past its picture, and a
  cut whose sound runs past its picture keeps normal speed. Put the
  sound back first to change its speed (see [Change a clip's
  speed](speed.md)).

## From the command line

Ops for an AI or a script: `sound_edge` (a cut's sound's `in` or `out`
to a time in its clip) and `sound_to_picture`; `omnix describe` says
each cut's sound span.
