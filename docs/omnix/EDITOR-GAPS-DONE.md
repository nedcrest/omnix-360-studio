

### 130. The stinger workflow thought through: select and delete on the lane, the bin as the cutting place, the panel in frames — large (user, 2026-11-26)

The user, checking 25d (section C): a transition on the Transitions
lane can't be selected and deleted; the Stingers tab splits «A new
one» and «Saved stingers» illogically; templates removed still show on
the joins they were put on (copies, by design — not said anywhere);
the bin player has no buttons for a stinger (keys only), and a segment
picked there shows the footage marking's role list and notes, not a
stinger's fields; a stinger's name and settings belong where it's cut,
not in the Transitions tab. TIMELINE-UX patterns 3 (every drag has a
button or a key) and 4 (tools follow the selection) apply.

Agreed with the user 2026-11-26; the research and the details are in
`STINGER-UI.md` (how Resolve, FCP, Premiere, Kdenlive, CapCut and OBS
do it). **Done 2026-11-27, checked by the user** (all five, and the panel's review after)
(commits in `STINGER-UI.md`). The steps:
1. **The lane**: a click selects a zone (framed), Delete removes it
   (stinger, overlap or edge look), one undo step; a right-click menu on
   any zone: remove, mute (stinger), save as a template.
2. **The bin**: a view switch by its title — all as now, or by kind in
   tabs (Footage · Sound and music · Pictures · Stingers); the Stingers
   tab lists every pack (gap 129) and the saved stingers.
3. **The bin player in stinger mode** (a pack, or any video with the
   cutter switched on, gap 129): labelled buttons — Start (I), End (O),
   Cut point here, Play the span; a segment shows a stinger's fields
   (name, blend, level, sound, the pack's licence) and «Save as a
   stinger», not the role list; saved stingers drawn on the pack's
   strip, a click edits one, ✕ removes it.
4. **The Stingers tab in frames**: «On this join» (its settings, mute,
   take off) and «Put a saved one» (each a card with its two ways);
   cutting moves to the bin. Removing a template asks whether to take it
   off the joins it was put on too.
5. A cut point that doesn't fit moves to fit instead of a refusal, said
   in a line (the refusal only when the stinger is longer than both
   cuts).

