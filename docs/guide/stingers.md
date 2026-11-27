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

## Cut stingers from a pack (the bin)

1. Open the bin (**Shift+B**) on its **Stingers** tab: every pack in
   the shared folder, then the stingers already saved, each with its
   pack and span. Select a pack: it opens in the bin's player. (From the
   Transitions panel, **Open the stinger packs** does the same; **Choose
   a video…** cuts one from any video.)

![The bin's Stingers tab: the pack warm-flashes.mp4 as a tile; under it, Saved stingers · 2 — «Second flash», 1.20 s, warm-flashes.mp4 3.90–5.10 s, with its two ways and ✕.](img/omnix-stinger-bin.png)

2. In the player's **Stinger** frame, mark it: **⇤ Start (I)** at its
   start, play or drag to its end, **End (O) ⇥**. Under them it says
   the span, its length and its cut point.
3. Move the player to its brightest frame and select **◆ Cut point
   here**: the moment the picture under it switches from the cut before
   to the cut after. Without it, the cut point is the middle.
4. Type its name and select **Save as a stinger**. It's kept for every
   join of every edit, and shows on the pack's strip as an orange band
   under the bar.

![The bin player's Stinger frame: the span 0.92–2.12 s marked on the strip, the cut point at 0.60 s, a saved stinger as an orange band under the bar, the name «Gold flash» typed beside Save as a stinger.](img/omnix-cut-stingers.png)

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

If the stinger runs past the cut before or after the join, Omnix asks:
**Trim it to … s** (taken off where it runs past, its cut point staying
on the join), or **Let it run over** the joins beside it, whole and
centred on its cut point — drawn red on the lane («⚠ … doesn't fit»),
and said in the panel. One whose cuts were made shorter after it was put
on is drawn the same way.

On the join it shows as a striped zone on the Transitions lane, its
cut point a white line, its name where it fits. Select it to frame it;
**Del** takes it off; a right-click offers **Remove** and **Mute**.

![The Transitions lane: a striped orange zone over the road→shore join, its cut point a white line on the join.](img/omnix-stinger-lane.png)

3. Set it in the panel's **Stingers** tab:
   - **On this join**: its **Cut point** (drag it, or **At the player's
     playhead** with the bin's player on its pack), its **Blend**
     (**screen** for packs shot on black, **black clear** to let dark
     parts through, **normal** for a file with its own transparency),
     **Take it off**.
   - **Its sound**: **Heard on this join** switches it off here only
     (heard wherever else it's put); its level while it's heard.

![The Transitions panel's Stingers tab in its extended view: «On this join» — ✦ warm-flashes, 1.20 s, its cut point 0.60 s in (frame 18), the blends with screen lit; «Put a saved one» — tabs All and warm-flashes, «Warm flash» picked, its two ways under the list.](img/omnix-stinger-tab.png)

To remove a saved stinger, pick it in the list and select **Remove from
the library…** (or ✕ on the bin's Stingers tab). It goes from
everywhere: its file in the library, the bin, and every join of this
edit it's on or was put into — asked first, with how many.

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
