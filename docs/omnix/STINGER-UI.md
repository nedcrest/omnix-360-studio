# Stingers and transitions: how editors draw and handle them, and what Omnix takes

Research for gap 130 (2026-11-26), after the user's check of stingers
(25d) found the workflow scattered: a transition on its lane couldn't be
picked and deleted, cutting a stinger was split between the bin and the
Transitions panel, the bin player had keys and no buttons, and a
segment showed the footage marking's fields instead of a stinger's.

What we had already settled stays: neutral dark chrome, selection as an
outline rather than a change of hue, colour by kind (`UI-COLOUR.md`);
every drag has a button or a key, tools follow the selection
(`TIMELINE-UX.md` patterns 3 and 4).

**R17** below is the DaVinci Resolve 17 Reference Manual, ch. 47 «Using
Transitions», pp. 794–808
(<https://ltbits.github.io/davinci-resolve-manuals/DR17/DR17-RM-06–EditingEffectsAndTransitions.pdf>).
Adobe's help pages block automated reading, so Premiere points rest on
Adobe tutorials and community posts. Anything inferred is marked «not
sourced».

## 1. A transition on the timeline

- **Resolve**:
  - Edges: dragging one changes the length on both sides of the cut;
    Cmd-drag changes one side.
  - Right-click menu: Delete, Change Transition Duration (Cmd-D),
    alignment, Copy, **Create Transition Preset**.
  - Delete selects and removes.
  - A curve button sits on the transition itself.
  - Source: R17 pp. 797, 800, 802.
- **Final Cut Pro**:
  - Delete leaves a plain cut.
  - Three handles along the top: trim the right clip's start, trim the
    left clip's end, and a centre roll that moves the cut under it with
    a ± frames counter.
  - A clip edge turns red when it is out of media.
  - Sources: <https://support.apple.com/guide/final-cut-pro/ver761c6cec/mac>,
    <https://support.apple.com/guide/final-cut-pro/vercf3c662c/mac>.
- **Premiere**: select it, press Delete; the settings open in Effect
  Controls. In 25.x users complain transitions are hard to pick
  (<https://community.adobe.com/t5/premiere-pro-discussions/selecting-moving-or-altering-transitions-and-effects-is-nearly-impossible-now/m-p/15120219>).
- **Kdenlive**: a same-track «Mix» is refused without ½ s of media to
  spare on each side; its settings open in a panel at the right
  (<https://docs.kdenlive.org/en/compositing/transitions/mixes.html>).

**Omnix takes:**
- **The lane is its own large target**, so picking a transition never
  starts a trim. Omnix already has this: the Transitions lane.
- **Picked**: the selection frame. Del removes. A right-click gives
  Remove, Mute (a stinger), and later Copy / Paste and Save as a
  template.
  - *Done (`e891bd1`).*
- **A stinger's cut point as the centre handle** on its zone, dragged
  to move it (FCP's roll). The ends stay fixed, since a stinger's length
  is its span.
- **A stinger that doesn't fit**: the side that runs out drawn red
  (FCP); the cut point moved to fit where it can (step 5).

## 2. Where a transition's settings live

- **Resolve's Inspector**:
  - The same header for every transition: Type ▾, Duration (seconds and
    frames), Alignment (Start / Centre / End on edit).
  - Below the header, a group of the type's own settings.
  - Three things kept apart:
    - the transition on this cut (the Inspector);
    - a **preset** (a name dialog, kept in a User section of the
      library);
    - a **favourite** or **standard** mark, set only in the library.
  - Source: R17 pp. 799–802.
- **Final Cut Pro**:
  - A transition inspector, with a separate **Audio Crossfade** section
    (fade in type and fade out type)
    (<https://support.apple.com/guide/final-cut-pro/ver66d503b23/mac>).
  - Presets are saved from the inspector.
- **CapCut**: a panel at the right, with **Apply All** at its foot
  (<https://www.tourboxtech.com/en/news/capcut-transitions.html>).

**Omnix takes:**
- The Stingers tab in **frames**:
  - **«On this join»**:
    - name and length;
    - cut point (seconds, frames beside);
    - blend;
    - an **Audio** frame: level, mute, and later the fade style;
    - Take it off.
  - **«Put a saved one»**: a card for each saved stinger, with its two
    ways (over the join, or into the edit).
- The three verbs kept apart:
  - **this join**: the frames above;
  - **Save as a stinger**: where it's cut (the bin, step 3);
  - **the library**: the bin's Stingers tab.
- A stinger put on a join from a template says «from template X» until
  it is changed.

## 3. OBS's Stinger: the model for the cut point

OBS's own setting names, from its locale file
(<https://raw.githubusercontent.com/obsproject/obs-studio/master/plugins/obs-transitions/data/locale/en-US.ini>):

- Transition Point Type: Time / Frame.
- Transition Point.
- Audio Fade Style: «Fade out to transition point then fade in», or
  «Crossfade».
- Audio Monitoring.
- Use a Track Matte.

A stinger is «a video over a cut-transition between two sources»; the
transition point is when the switch happens under it
(<https://obsproject.com/kb/track-matte-stinger-transitions>). Editors
(Resolve, Premiere, FCP) have no stinger object: a light leak goes on a
track above the cut, with a blend mode.

**Omnix takes:**
- **Cut point** in seconds, frames beside it, explained in its hover
  hint: «where the picture under it switches from the cut before to the
  cut after».
- The cut point drawn as a tick in the lane zone (done) and on the
  stinger's span in the bin player (step 3).
- Later, OBS's two **audio fade styles** for a stinger's own sound
  against the clips' sound.

## 4. Marking a range in a source viewer

- **Premiere**:
  - Mark In / Mark Out buttons and I / O keys.
  - Mark Clip on X.
  - Make Subclip on Ctrl-U: a name dialog
    (<https://helpx.adobe.com/premiere-pro/using/set-in-out-points-source-monitor.html>).
- **Resolve**:
  - The jog bar shows In / Out, with In / Out / Duration fields under
    it.
  - Create Subclip (Opt-B or a right-click) opens a name dialog, and the
    subclip goes into the bin
    (<https://www.steakunderwater.com/VFXPedia/__man/Resolve18-6/DaVinciResolve18_Manual_files/part573.htm>).
- **Final Cut Pro**:
  - A range on the filmstrip is yellow-bordered while selected and
    orange when not.
  - A favourite range gets a green line
    (<https://support.apple.com/guide/final-cut-pro/ver28cca92/mac>).
- **Kdenlive**:
  - A «zone» is coloured on the clip monitor's bar.
  - Insert Zone in Project Bin (Ctrl-I) makes a sub-clip under its
    parent
    (<https://docs.kdenlive.org/en/user_interface/monitors/clip_monitor.html>).

**Omnix takes: the bin player's stinger mode (step 3).**
- **Buttons**, each named with its key: **Start (I)**, **End (O)**,
  **◆ Cut point here**, **Clear**, **▶ Play the span**.
- **A readout** under them: Start, End, Length, Cut point.
- **The span's own frame**, in place of the marking's role list and
  notes: Name, Blend, Level, Sound, the pack's licence, and **Save as a
  stinger**.
- **On the scrub bar**:
  - the span being made: bright, framed (FCP's yellow);
  - stingers already saved from this pack: dimmer bands with their
    names (FCP's orange);
  - a click on a band takes it up again to change, ✕ removes it.
- **In the bin**, saved stingers are listed under their pack (Kdenlive's
  sub-clips).

## 5. Libraries in the media browser

- **Resolve**:
  - Toolbox / Video Transitions / User (presets) / Favourites.
  - Hover Scrub Preview: the hovered effect is previewed on the two
    clips nearest the playhead.
  - Source: R17 pp. 795, 801, 808.
- **Final Cut Pro**: categories at the left, search at the foot.
  Skimming previews in the viewer; a double-click applies to the
  selected edit
  (<https://support.apple.com/guide/final-cut-pro/ver761c7432/mac>).
- **Premiere 27.0**: thumbnails with a short preview on hover
  (<https://community.adobe.com/announcements-732/now-in-beta-effects-panel-visual-previews-1640110>).
- A list / grid switch: not found documented anywhere; our own call.

**Omnix takes: the bin's view switch (step 2).**
- **All**: as now.
- **By kind**: tabs Footage · Sound and music · Pictures · Stingers.
- **The Stingers tab**:
  - every pack in the shared folder, each with its saved stingers under
    it;
  - a stinger as a card: its brightest frame, name, length, pack;
  - a double-click or Enter puts it on the picked join (FCP).
- Later, hover preview on the picked join (Resolve).

## 6. Deleting a template that is in use

- **Final Cut Pro**: trashing a preset leaves it on clips («once
  applied, effects stay applied»)
  (<https://larryjordan.com/articles/fcp-x-create-apply-or-delete-an-effects-preset/>).
- **Resolve**: only user presets can be deleted (R17 p. 802). What
  happens to placed copies isn't documented. They are almost certainly
  kept, since a preset is stored settings (not sourced).
- None of these apps asks or warns.

**Omnix takes:**
- A placed stinger is a **copy**, and stays one: deleting a template
  never breaks an edit. This is already so.
- **We ask anyway**, since our users didn't expect copies: «"Film burn"
  is on 4 joins in this edit. They keep their copy.» with **Remove the
  template** / **…and take it off those joins** / Cancel. This is our
  own improvement, not sourced.
- Deleting a **pack** whose stingers are placed would leave them
  without their file: refuse, or offer to find it. Not sourced.

## The order (gap 130)

All built 2026-11-27, waiting for the user's check:
1. The lane: pick, frame, Del, right-click Remove / Mute (`e891bd1`).
2. A cut point that doesn't fit moves to fit, said in a line
   (`bfb976d`).
3. The Stingers tab in frames: «On this join», «Its sound», «Put a
   saved one» as cards, «Cut a new one» opening the bin; asking on a
   template's removal (`9c61fbf`).
4. The bin's tabs and its Stingers tab (`c206e61`).
5. The bin player's stinger mode: buttons, readout, the span's frame,
   saved stingers on the bar (`bf307ae`).

Not yet: a stinger's cut point dragged on its lane zone (§1), a band on
the strip clicked to change that stinger (§4), hover previews in the
library (§5), OBS's audio fade styles (§3).

## The panel reviewed (2026-11-27)

The user asked whether the Transitions panel was overloaded, grouped
right, easy to use, its colours and frames right. Seen in the studio,
narrow and wide, every tab; changed (`3741087`, after `5bd434b`):

- **Extended view**: the panel twice as wide; the Stingers tab in two
  columns, the join's own at the left, the library at the right with
  its stingers in tabs by pack.
- **The saved stingers a short list**: a line each, picked by a click,
  one pair of ways under it, a search past six, as tall as its lines.
- **Play the join in the header**, beside ◀ ▶: it was at the foot of a
  six-screen tab.
- **One place to save a stinger**: the general Templates section is off
  the Stingers tab and no longer lists stingers.
- **The film's fades folded** at the foot: the film's, not the join's.
- **Colours**: the chosen of several in the bright accent (the theme's
  primary drew it darker than the rest: «off»), the others quiet with a
  hairline (`transitions_panel::choice`, also the bin's tabs); actions
  that don't apply plainly greyed; the stinger's sound a switch; ✦ the
  lane's orange in the panel and the bin.
- **Frames on every tab**, Overlap and Edges as the Stingers tab.
