# Put a stinger on a join

A stinger is a short clip with its own sound played over a join: a light
leak, a film burn, a flash. It has a **cut point**, the moment it covers
the frame, and the edit switches from one clip to the next under it.
Packs of them are often shared as one video with several in a row; you
cut each into a transition of its own, once, and put it on any join of
any edit.

![Frame by frame over a join: the road warming, the flash fullest at the join as the edit switches to the shore under it, then fading.](img/omnix-stinger-frames.png)

## Bring in a pack (Dailix)

1. On the trip's page, select **Outside material**.
2. Choose **Stinger pack** on the left, paste the pack's link, and
   select **Fetch**. Or, with **Stinger pack** chosen, drop the video
   on the view.

A pack goes into the stingers' folder that every trip shares, with a
line in its `LICENSES.md`, and shows under **Stinger pack** in every
trip. Fill in its licence and credit under its player.

![Stinger pack chosen on the left; a pack open at the right, its licence «Free with credit» and credit «Some Studio» filled in, «→ Cut in Omnix» over it.](img/dailix-stinger-packs.png)

3. Select the pack, then **→ Cut in Omnix**.

Omnix opens with the pack in the bin's player and the Transitions panel
on its **Stingers** tab, with the trip's edit to try it on.

![Omnix: the pack in the bin's player, the Transitions panel's Stingers tab beside it.](img/omnix-cut-stingers.png)

## Cut stingers from a pack (the bin)

1. Open the bin (**Shift+B**) on its **Stingers** tab: every pack in
   the shared folder, then the stingers already saved. Select a pack:
   it opens in the bin's player. (From the Transitions panel, **Open the
   stinger packs** does the same; **Choose a video…** cuts one from any
   video.)
2. In the player's **Stinger** frame, mark it: **⇤ Start (I)** at its
   start, play or drag to its end, **End (O) ⇥**. Under them it says
   the span, its length and its cut point.
3. Move the player to its brightest frame and select **◆ Cut point
   here**: the moment the picture under it switches from the cut before
   to the cut after. Without it, the cut point is the middle.
4. Type its name and select **Save as a stinger**. It's kept for every
   join of every edit, and shows on the pack's strip as an orange band
   under the bar.

**Clear (Alt+I)** forgets the start and the span. Stingers saved from
the pack are listed on the Stingers tab with their pack and span.

## Put one on a join

1. Pick the join: select it on the **Transitions** lane, or use **◀**
   and **▶** at the top of the Transitions panel (**T**). **▶ Play the
   join** beside them plays it, from a little before to a little after.
2. Pick a saved stinger — in **Put a saved one** on the panel's
   **Stingers** tab (a line each; past six, a search; in the panel's
   **Extended view**, tabs by pack), or on the bin's Stingers tab — or
   take the span straight from the bin's player, and select:
   - **As the join's transition — the edit keeps its length**: over the
     join;
   - **Insert into the edit — it grows by the stinger**: between the
     two clips.

If the stinger runs past the cut before or after the join, it's trimmed
there — its cut point stays on the join — and a line says so. One longer
than both cuts asks: **Trim it to … s**, or **Let it run over** the
joins beside it, drawn red on the lane («⚠ … doesn't fit»), as is one
whose cuts were made shorter after it was put on.

On the join it shows as a striped zone on the Transitions lane, its
cut point a white line, its name where it fits. Select it to frame it;
**Del** takes it off; a right-click offers **Remove** and **Mute**.

![The Transitions lane: «✦ test-flash», striped, over the road→shore join.](img/omnix-stinger-lane.png)

3. Set it in the panel's **Stingers** tab:
   - **On this join**: its **Cut point** (drag it, or **At the player's
     playhead** with the bin's player on its pack), its **Blend**
     (**screen** for packs shot on black, **black clear** to let dark
     parts through, **normal** for a file with its own transparency),
     **Take it off**.
   - **Its sound**: **Heard on this join** switches it off here only
     (heard wherever else it's put); its level while it's heard.

![The Stingers tab: ✦ test-flash, 2.00 s, its cut point at 1.00 s, the blends.](img/omnix-stinger-tab.png)

A stinger put on a join is a copy: removing its template asks whether
to take it off the joins it's on too.

A titles and pictures lane stays over a stinger; a stinger lies right
over the picture.

## White noise

**White noise**, among the Picture looks on the **Overlap** tab, is a
transition of Omnix's own: TV snow thickening to a full screen at the
middle of the overlap, the next clip clearing out of it, with a hiss in
the sound. **Snow** sets how thick, **Hiss, dB** how loud.

![White noise over a join: the road under snow, full snow, the shore clearing out of it.](img/omnix-white-noise.png)

## From the command line

```sh
omnix stinger save "light leak 3" pack.mp4 --from 12.4 --to 14.2 --cut-at 0.8
omnix looks          # the stinger templates with their length, blend, sound and licence
dailix fetch <trip> <link> --kind stinger-pack
```

Ops for an AI or a script: `stinger` (on a join, or off), `insert_stinger`
(put in between) and `template` (a saved one on a join); `omnix describe`
says each join's stinger.
