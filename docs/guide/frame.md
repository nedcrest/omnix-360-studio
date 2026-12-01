# Move the frame over an ordinary clip

An ordinary clip (a phone's, a camera's, not 360) shows its whole
picture by default. Its **frame** says which part shows: moved across
or down, zoomed in, turned. The frame can change as the clip plays: a
slow push in on the village, a drift along the shore.

The **Frame** row under the clips opens to four lanes: **Across %**,
**Down %**, **Zoom %** and **Rotation °**. Each can carry a stretch of
points that move that value.

## Put a frame key where you click

1. Right-click the clip on **Video** where the movement should start or
   end, and select **A frame keyframe here**.
2. The Frame row opens: a point on each of the four lanes there, and at
   the clip's start if it had none. The picture is the same till you
   move one.
3. Drag the **Zoom %** point you put up: the frame zooms in from the
   point before to it, and stays after. Drag **Across %** to drift
   sideways.

The same menu's **Here** group puts the other kinds of key where you
clicked too: a speed point, a volume point, an effect keyframe (on a
360 clip, a view keyframe instead of a frame one).

![A clip's right-click menu: Info, Lift onto the overlay lane, then Here with A speed point here, A frame keyframe here, A volume point here and An effect keyframe here, then Speed.](img/omnix-here-menu.png)

![The Frame row open: the third clip's Across lane rising from 0 % to 15 % and its Zoom lane from 100 % to 140 % over the clip.](img/omnix-frame-lanes.png)

## On the lanes themselves

- **Drag** along an empty stretch of a lane to draw a new stretch there,
  at the value the clip has.
- **Click** inside a stretch to put a point; drag a point to move it.
- **Ctrl+click** a point to take it away; **right-click** a point to
  change how it moves on to the next (steady, eased); right-click a
  stretch to remove it.

**Ctrl+Z** takes back each change in one step. The same frame plays in
the export.
