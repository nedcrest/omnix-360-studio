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

## Cut one and put it on a join

1. In the bin's player, mark the stinger: **I** at its start, **O** at
   its end (or pick a segment on its strip).
2. Pick the join: select it on the **Transitions** lane, or use
   **◀ Previous** and **Next ▶** at the top of the panel.
3. Select **As the join's transition — the edit keeps its length**. To
   have it between the two clips instead, the edit growing by it,
   select **Insert into the edit — it grows by the stinger**.

On the join it shows as a striped zone on the Transitions lane, its
cut point a white line, its name where it fits.

![The Transitions lane: «✦ test-flash», striped, over the road→shore join.](img/omnix-stinger-lane.png)

4. Set it in the **Stingers** tab:
   - **Cut point**: drag it, or select **At the player's playhead** with
     the bin's player on its brightest frame.
   - **Blend**: **screen** for packs shot on black (light leaks,
     flashes), **black clear** to let dark parts through, **normal** for
     a file with its own transparency.
   - **Its sound**: its level; a pack with no sound says so. **Mute
     this transition's sound** quiets it on this join only (also by a
     right-click on it in the Transitions lane).
   - **Take it off** removes it.

![The Stingers tab: ✦ test-flash, 2.00 s, its cut point at 1.00 s, the blends.](img/omnix-stinger-tab.png)

5. To keep it for other joins and edits, type a name under
   **Templates** and select **Save**. Its licence line goes with it.
   On any join it is listed under **Saved stingers**, with the same two
   buttons: over the join, or into the edit.
   Or, without putting it on a join first, type its name beside **Save
   as a stinger** under «A new one»: the bin player's span is saved as
   it is.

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
