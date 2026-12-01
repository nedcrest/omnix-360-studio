# Audits — the lists to work off

## Found while writing the guide (2026-12-01)

Three readers drafted the remaining how-to pages from the code and
listed what didn't match or may be wrong. Fixed at once: the Play range
hint (`9eba61b`), four hints (`3ff75f9`). The rest, by where it belongs:

Bugs or likely ones — fix soon:
- (gap 135) A second voice-over take at the same playhead is moved, without a
  word, to the nearest free place on the lane (`append_part` → `place`):
  it no longer lines up with its picture.
- (gap 136) The mix check, switched on again after edits, shows its old results
  with no sign they're stale; its marks on the ruler stay after it's
  off and after edits. A long measurement shows no progress.
- «Music only -11.4 dB under the voice»: a negative «under» reads as
  over; the wording (and «lower it 26 dB more») needs a look.
- (gap 138) No Vulkan adapter at all: no message in the window; the export's
  fall-back to the CPU is said on stderr only.
- (gap 137) A moved clip has no relink: its cuts are dropped and the edit marked
  unsaved, so saving loses them.
- A voice chosen in Dailix reaches an edit only when Omnix opens it.

Done-means-done and wording — when the file is next touched:
- Two **Auto** buttons in the Effects panel (all, and Levels only).
- **To all cuts** copies the effect values only (not the LUT or Style,
  but the LUT's Strength); **↺ All** leaves the LUT on.
- `explanation.md` says a group moves as one: only by Alt+click, or
  with its first clip on Video.
- Mixed minus signs (ASCII «-12 dB», «-14 LUFS» beside «−18 dB»).
- The speech list for ducking leaves out «Its own sound is speech» in
  the Audio panel's hint, `omnix duck`'s message and its command page.
- `omnix normalize` has `--even` off, the window's dialog on.
- «Exported N clips» counts the WAVs among the clips.
- `commands-dailix.md` shows optional positional arguments as required
  (`dailix voice use`'s recipe).
- `crash.log` sits in the system cache folder, not the one `omnix cache
  move` chose; `cache clear` never removes it.

Core API gaps or features — as ideas, the user's call:
- Markers: only **M**, no button or menu; M does nothing, silently,
  off the Video lane's clips.
- No box selection; groups only by Ctrl+G (no button or menu).
- No key for the mix check or for recording; no «take the lowering
  off» but Ctrl+Z or Back to the original.
- No 360 output (spherical metadata) from an Equirect view.
- Handles only on the command line (`--handles`).
- Neither program checks ffmpeg's version; `deep-filter` isn't in
  `install.md` or the READMEs.
- Dailix has no crash log; Omnix has no autosave.

## Small audit of 2026-12-01 (speed window undo, Here menu keys, ramp performance)

Omnix `5a363a3..9ef0a4d` (11 commits); Dailix unchanged. Tests pass,
clippy's 18 warnings in untouched files. Measured with no bug: `solve`
(Newton in a halving bracket) over 30 000 random curves agrees with the
old halving to 4e-12 s, never leaves its bracket, 3.2 steps on average;
`Speed::walk` ends at `b`, drifts at most 1.3e-7 s over 230 000 points;
`for_editing`'s eased first key changes no saved curve.

Fixed, a commit and a test each:
- The speed window: a point put on a normal cut still jumped like a
  step (`joined`'s first key held); a press by a point already there
  dragged the next one and made two undo steps (`Speed::key_for`); a
  change that changed nothing made an undo step (`7d7c866`).
- «A frame keyframe here» left out a lane with a clip elsewhere on the
  cut — now `AutoOp::FrameKey`; the menu applies through `Edit::batch`
  (`aecbb74`).
- The keys page: the speed window's undo, from `src/keys.rs`
  (`5fe42d4`).

Waits:
- The window's key routing (Ctrl+Z in `key_in_window`) is a guard in a
  match, as its neighbours, not a tested pure function: when
  `keys.rs`'s window keys are next touched, one table for them.
- A 600 s ramp's `clip_after` still costs ~3 ms (Simpson in
  `segment_secs`): fine for the timeline's few calls; a cumulative table
  if a long ramp is ever scrubbed.

## Small audit of 2026-11-27 (the stinger workflow — bin tabs, cutting in the bin player, the saved list, fit / trim / run over, removal everywhere; crash log, export progress, licence lines)

Two reviews: Omnix `75991ad..61c0baa` (36 commits), Dailix
`b53d6d9..d98b717`. Tests and clippy clean in both (Omnix's 17 old
warnings in untouched files). Each bug failed a scratch test first.

Fixed, a commit and a test each:
- Muting (or a blend or level change on) a stinger its cuts outgrew
  moved its cut point; `CutOp::Stinger` took any over-long stinger onto
  a join that held one — `stinger::place`, one tested rule (`1e1e45c`).
- A stinger template trimmed when put on wasn't found for removal
  («on 0 joins») — `used_on` matches the file within its span
  (`210f3f4`).
- `CutOp::Template` dropped its stinger's «trimmed to fit» (`d50eb0b`).
- Dailix: a `LICENSES.md` not in UTF-8 was taken as empty and written
  over — `read_list` (Dailix `66c3e81`).
- Help text on the bin's Stingers tab and the empty «On this join»
  (`dc50557`); the layout docs and OPS-API name the new modules and the
  stinger ops (`bb1f8dd`).

Plausible, not run:
- `Edit::drop_sphere_views` mends outside undo: an undo to a step
  before it brings the sphere keys back till the clip opens again.
- On the Stingers tab, «Choose a video…» on a trip's own clip: I/O go
  through `set_segment`, so cutting a stinger also marks that clip in
  the trip's contact sheet.
- `StingerMsg::Saved(k, _)` is an index into `stinger_templates`; a
  re-read between the drawing and the click could put another on. Name
  it instead.

Core API gaps — when a feature needs them:
- No command removes a template or a saved stinger from the library
  (`template::remove` is the window's alone); `looks` lists them only.

## Small audit of 2026-11-26 (stinger mute, saved stingers, transitions picked on their lane, outside material's new layout, licences filled in, video quality)

Two reviews: Omnix `bb7991d..0c881da`, Dailix `3fa0afb..b53d6d9`.
`cargo test --workspace` passes in both; clippy is clean in every file
touched (Omnix's 21 old warnings are all in untouched files; Dailix
none). Each bug below failed a scratch test in a throwaway worktree.

Every «fix now» bug of both lists, 2026-11-23's and this one's, is
fixed, a commit and a test each:
- 2026-11-23: split copying a stinger `1db7f11`, a stinger left on the
  first cut `1a5aaac`, its sound before 0 s `9f69ee8`, «A speed point
  here» `44b7556`, a point on a bent line `501c37e`, ducking
  straightening bends `bdc66e2`, `looks --save-template` and a stinger's
  join `c8bceec`, a stinger shorter than a frame `6a585e4`;
- this one: Remove and the Ctrl-picked cuts `7a88ac8`, a muted
  template `37b9bcf`, the licence lines (first vs last, a glued row, a
  bare row, an emptied file) `72fe698` + Dailix `d98b717`; the core-API
  gap «replace_file is pub(crate)» with it.

Bugs — fix now:
- «Remove this transition» deletes the clips picked beside it
  (`Message::RemoveTransition`, player/cuts.rs:174): `delete_selected`
  calls `delete_picked` before the Ctrl-picked `also` is cleared. Pick
  cuts A and C, right-click the stinger on join 1, Remove: C is deleted,
  the stinger stays. Clear `also` there; a test.
- `fetch::set_terms` can empty `LICENSES.md` and return Ok (fetch.rs:232,
  `unwrap_or_default`): a file not ending in a newline glues the new row
  onto its last line, and a file name with `|` is written as `/` and no
  longer matches. Start a new line, compare names as `cell()` writes
  them, an error instead of `""`.
- `set_terms` in a folder without `LICENSES.md` writes a bare row, no
  heading or table header (`note_licences` writes them): one helper in
  the core for both.
- `with_terms` edits the first line for a file, but `stinger::licence_of`
  and `fetch::shelves` read the last (`rev().find`): with two lines (a
  link fetched again) the licence saved in the window is never read
  back. One `licences::line_for` in the core, used by all.
- A template saved from a muted join keeps `muted: true`
  (`Template::of_join` clones the stinger): it goes onto other joins
  muted. Clear it in `of_join`.

Plausible, not run:
- Two link lookups answered out of order: A's late result replaces B's
  in `Outside::qualities`, B's list is lost and not looked up again.
  Ignore results for a link no longer typed.
- `App::stinger_templates` is read at start and after the window's own
  save or remove: one saved by `omnix stinger save` (or Dailix, gap 128)
  shows after a restart.
- «Save as a stinger» replaces a template of the same name without
  asking, even one that isn't a stinger, and runs ffprobe twice on the
  window's thread.

Core API gaps — when a feature needs them:
- The height is dropped for kinds without a quality in the window
  (`Outside::request`), not the core: `dailix fetch --height` on a
  picture gives yt-dlp a video format. Filter in `Request`/`ytdlp_args`.
- `set_terms` writes through its own `.tmp` and rename; Omnix's
  `fsutil::replace_file` is `pub(crate)`. One shared helper; a fetch
  appending meanwhile would be lost by the read-modify-write.

Refactors — when the file is next touched:
- The js-runtime list `["deno", "node", "bun"]` is written twice in
  fetch.rs (`heights`, `fetch`).
- Mute/Unmute's label and button are built twice (`stinger_menu` in
  sound_ui.rs, `stinger_settings`).
- Dailix's empty right pane says «Pick a file to play it and note its
  licence»: help text in the window; a hover hint or nothing.

## Small audit of 2026-11-23 (stingers and the layers, white noise, speed points, bent volume lines)

Two reviews: Omnix since `e861ec0` (to `cc396a0`), Dailix since
`bc3c71a` (to `3fa0afb`). `cargo test --workspace` passes in both; clippy
is clean in every file touched (Omnix's 24 old warnings are all in
untouched files; Dailix none). Each bug below was checked by a scratch
test or by tracing the path, not guessed.

Fixed by these commits: nothing listed before. `overlay_video.rs` was
touched (R4, R5) without the video-item player-vs-export test the
2026-11-17 list asks for: it is still due.

Bugs — fix now:
- Splitting a cut copies its stinger (`Edit::split`, model/edit.rs:401:
  clears `transition`, `edge_in`, not `stinger`): the new mid-cut join
  shows and sounds the same stinger, so it plays twice; `Place::At`
  (a cut put inside another) splits the same way. `second.stinger = None`
  and a test.
- A stinger whose sound starts before 0 s fails the export
  (`stinger_sound`, project.rs:1369, `at: span().0`): trim or move the
  first cut shorter than the stinger's `cut_at` and the mix writes a
  negative `adelay`, which ffmpeg refuses. Clamp the start and move the
  clip's `start` with it, or leave out a stinger `fits` rejects.
- A stinger left on the first cut (moved to the front, or cut 0 deleted)
  is kept but never drawn or heard (`stingers()` skips 0), and comes back
  when the cut moves again; `describe` still says «join before: stinger»
  for it (apply.rs `look_lines`). Clear it when a cut becomes the first,
  or don't print it.
- «A speed point here» changes the speed (`ops::here::at`, here.rs:15):
  it puts a Smooth key at `rate_at(t)`, so a held stretch turns into a
  ramp after it and a ramp is reshaped. Measured: a 2× held to 8 s, then
  1×, went from 6.00 s of edit to 6.91 s; a smooth 1→3× ramp 5.63 → 5.85 s.
  The test covers normal speed only. Give the new key the ease of the
  stretch it lands in, and split a ramp so it reads the same (or only
  offer it on held stretches), with a test on both.
- A point added on a bent volume line bends the sound
  (`volume_key_at`, project.rs:287, used by K and «A volume point here»):
  the new point gets `curve: 0` and the one before keeps its bend over a
  shorter stretch. Measured: −12→0 dB bent 1 over 4 s, a point at 1 s:
  at 2.5 s −10.17 dB became −5.98 dB. Split the bend so both halves read
  the same, or keep the old shape by sampling.
- Ducking straightens bent lines (`duck`/`unduck`, duck.rs:151/167:
  every key rebuilt with `curve: 0`): a bend far from any speech still
  goes, −11.25 → −6.00 dB at 2 s in the case above. Carry each key's
  curve where no duck point lands inside its line.
- `omnix looks --save-template` refuses a join with only a stinger
  («a plain cut: nothing to save», apply.rs:48 `join_template`), and
  with an edge look too saves it without its licence: `licence_beside`
  is only in the player's handler (transition_templates.rs:41) — a rule
  in a handler. Move it into `join_template`, test it from the CLI.
- A stinger a nanosecond long is accepted (`Stinger::check`,
  stinger.rs:64, only `end > start`) and never shows a frame: at least
  a frame, or `MIN_CUT`.

Plausible, not run:
- `Stinger.sound` defaults to true when missing from an op's JSON; for a
  silent file the mix asks for `[N:a:0]` and ffmpeg fails. Check it on
  the first silent pack.
- The player's `Transport` rebuilds `derived_tracks()` each update and
  matches players to tracks by index: a stinger or a hiss added shifts
  them, and sounds may restart. Watch for it when testing 25d.
- The hiss is made on a thread at start and again before an export, both
  through one `.part` file: two processes at once (a CLI export while
  the window starts the first time) could rename a half-written file.

Core API gaps — when a feature needs them:
- No `Stinger::new(file, start, end, sound)`: its defaults (Screen, the
  cut point in the middle) are written out in stinger_panel.rs and
  cli.rs.
- A stinger on a join has no licence field (`Template::of_join` sets
  none): applied from a template, its licence is found only by reading
  the folder again.
- `describe` says «sound X dB» for a stinger with `sound: false`
  (apply.rs:336).

Refactors — when the file is next touched:
- The Transitions lane works out stinger spans itself (`stinger_zones`,
  timeline.rs) instead of `Project::stingers()`, and never shows `fits`
  errors.
- «The last licence line for this file» is in `stinger::licence_of` and
  Dailix `fetch::shelves` (fetch.rs:375): one `licences::line_for` in the
  sheet core; «⚠ to check» is spelt in stinger.rs and `licence_row`.
- The CPU and GPU agree on the blends, the layers' order and the white
  noise (covered by `gpu_overlay_blends_match_the_cpu` and the overlap
  looks' test); export, mix measure and player share `derived_tracks`.
  Checked, nothing to do.

## Small audit of 2026-11-17 (video on the overlay lane, outside material, TMP)

Two review agents: Omnix since `e7859a2`, Dailix since `c75a5a1`.

Fixed (Omnix through `ae227bc`, Dailix `d0677b0` through its
«One list of kinds» commit): lifting a cut left sync-locked lanes behind;
the player's video feed lost wake-ups and kept redrawing for a file it
couldn't read; the export retried an unreadable video every frame and
kept every video's decoder; a sound sought near its end restarted; a
video item slipped past a file whose length wasn't read; two dropped
files with one name overwrote each other; yt-dlp's skipped name took a
new licence line; a URL could be a yt-dlp option; fetches had no
timeout; «%(…)» in a parent folder; control characters in LICENSES.md;
a drop ended a running fetch; two cameras' same-named videos never
archived; an identical twin pointed at a moved copy; real names in the
public gaps; duplicated facts (360 endings, the lift check, the kinds,
the kind of a file); two functions over 80 lines; F1 keys.

Checked, not a bug: `describe` does say a video's span («own time
2.00-6.00 s (of its file)»).

Left, and where it belongs:
- No test renders a video item through both the player (`Live`, dressed,
  1280×720 at 30 fps) and the CPU export at the export's size and rate:
  add one beside `the_exports_overlays_draw…` when `overlay_video.rs` is
  next touched.
- `framing_key` has no test for Q with the bin's player open (keys.rs).
- `a_lifted_cut_leaves…` tests «the only cut» through «the last cut»'s
  refusal; split them with the next change to `items.rs`.
- Dailix: the sorter's queue filter (`both || (stage==Archived)==free`,
  sorter_archive.rs) is a rule in a handler: `archive::queue`, tested,
  when that file is next touched.
- Dailix: a fetch that ends after leaving its trip says «Into the trip»
  without naming it; no cancel button for a running fetch (timeouts
  only); `fetch::seconds` takes `1e3` and `0:75`; the sorter's three
  dialogs read file sizes on every redraw.
- A failed video feed says nothing in the window (stderr only): show it
  on the item with the next player change.

## Small audit of 2026-11-15 (the time seam, speed, the lanes' scale, paste)

Two review agents: Omnix since `1568254` (Dailix since `76734ae`: its
README and CI only).

Fixed (`295c5d2`, `f4f8a8c`, `9430820`, `6ef0a48`, `71e72a4`,
`7a8d6d8`, `d3b9e1d`, `1c1494c`, `479758f`): a point dragged on a
fitted lane ran away; sync lock played a song's stretch twice after a
cut was slowed; sound at speed a few ms long, adding up over cuts; paste
took cuts no op would make; a cut readied ahead kept its old speed; a
fast cut's sound edges snapped off where drawn; a crossfade partner's
drift in clip seconds; the CPU export eased a 360 seam per edit frame,
not per clip frame (as the GPU); doc comments on the wrong items.

Checked, not a bug: `Speed::frame_for` rounds to the nearest clip frame,
and the player shows the frame due by its clock plus half a frame: the
same frame.

Left, and where it belongs:
- `set_speed` settles crossfades but not `Edge.seconds` or the sound
  fades (edit seconds too): a 3 s edge look on a cut set to 4× stays
  stored at 3 s; the maths clamps it. Settle them with the next change
  to `model/ops/cuts.rs`.
- A point's value tag dragged on a fitted lane steps by the value's
  whole range (zoom: ~6 % a pixel): step by the clip's scale in
  `timeline/auto.rs` (`LaneDrag::Value`).
- `Lanes::range` refits a clip on every `y`, every 3 px of a curve:
  work it out once per clip in `draw_clip` and the hit test.
- `OwnPlace` (timeline.rs) and `auto::Owner` have the same edit/own/end
  over (from, start, len, speed): one type when either is next touched.
- `Speed::short` and `describe` repeat «all rates alike»; «at 1× exact,
  else through the seam» is written three times (`Sound::of_cut`,
  `Sound::reads`, `duck::speech`); `Sound::clip_time` works out the
  pieces' edit offsets by hand: a helper in `speed.rs` each, with the
  next change there.
- The source-scan guard (`time_snapshot::around_the_seam`) knows a cut
  by a name ending in `cut`; cuts bound as `c` pass unseen (none today).
- After a paste the playhead stays where it was, before the copies: put
  it on the first copy if he finds it odd.

## Found while building card 31 (2026-11-15)

- An ordinary video's frame comes out of the GPU about 1.9 RGB levels
  brighter than the CPU's (a flat grey clip, 64×36, every grey from 19
  to 152; mean, not a pixel or two). Not speed's: the same at 1×. Where
  it belongs: the flat clip's YUV→RGB on the two paths (range or
  matrix), with a test over a grey ramp at 0 and at 255 — the next time
  `render.rs` or the flat decode is touched.

## Small audit of 2026-11-14, third (the UI review's steps 3–9, the guide's generators)

One review agent: Omnix since `ebd48df`, Dailix since `40d7e5b`. The
story autosave sound (switching trips saves first); no data lost.

Fixed (Omnix `0796125`, `0888636`; Dailix `4f7f7ab`, `f0704f7`,
`eaa81a6`, `1a986f3`, `c4376b4`, `cea0cd4`, `e29d2f1`, `76734ae`):
- A second «→ Omnix» while the first edit was made off the window's
  thread made a copy; two edits at once could take one folder.
- A trip trashed while videos were added to it, or an edit made of it,
  came back half-made.
- A day opened under a filter didn't scroll to it.
- The commands page showed `&lt;` inside code spans.
- A hovered tile hidden by a filter or a rating, or from another trip,
  kept its buttons; a filter click opened a clip, or kept a hidden one;
  a story saved by itself wiped other errors; the toggle on a click
  untested and its tooltip wrong about the key; videos added to a
  loaded sheet's trip didn't show till another trip was opened.
- Dailix's guide tests tie its CI to Omnix's main: the push order is in
  `docs/PUBLISH.md`.

Left, and where it belongs:
- The ratings' facts (2/1/0, symbols, words, colours, keys) written in
  several places: one table per `Rating` with the next change to them.
- `step_from` with a step past ±1 can say none while clips show (only 0
  and ±1 are asked today).
- `menu::on_screen` adds every scrollable met before the button that
  holds its point, not only those it's inside: right for today's
  layout; push and pop scrollables if the layout grows one above another.
- An open menu stays where it was placed if the page reflows under it
  (a resize, cards read again): close it on those.
- `make_poster` checks the clip twice.

## Small audit of 2026-11-14, second (adding videos, delete, the welcome, the UI review's start)

One review agent: Omnix since `d30312c`, Dailix since `0000000`. Omnix's
UI changes clean; the problems were in `dailix add` and the sidecars.

Fixed (Omnix `68124ee`; Dailix `40d7e5b`, `18f3820`):
- A.MOV added beside A.MP4 overwrote its sidecar: A.MP4 vanished from
  the sheet. Refused now (`sidecar_source`).
- Span names rounded per part (59.6 s «0m60»), two spans could share a
  name and the second be skipped: rounded once, tenths kept.
- `day_of` panicked on a made date that wasn't ASCII and took any ten
  characters as a day; `--day ../x` wrote outside the trip: `is_day`.
- A story that couldn't be saved was still dropped by opening another
  trip or closing the window.
- One bad file lost the lines of those added before it; `summary` read
  its own strings back; `@` in a file's name, `nan` as a time; ffmpeg
  without `-nostdin`; two adds of one file shared a part file; sidecars
  written in place.
- A trip trashed while its posters were being made got its folder made
  again; an open sheet of it stayed.

Left, and where it belongs:
- «Close it in Omnix first» before trashing an edit is only words: an
  open Omnix saving it brings its folder back. When Omnix can say what
  it has open.
- The file system asked in `view` (the welcome's `is_dir`, Omnix's
  start cards per card per frame); `first_run` worked out twice in
  `home()`: when those functions are next touched.
- A video without a size in ffprobe gets «nullxnull» as its resolution.

## Small audit of 2026-11-14 (before publishing; the time seam's guards, the sheet's move, the project cards)

Two review agents: Omnix's `src/` since `c9b3315` (the moved sheet crate
skipped, its layout read), and Dailix since `b25998c` with its use of
Omnix's cards and both CIs. No wrong result in the seam's maths and the
export's refactor identical in behaviour; the problems were in the cards.

Fixed (Omnix `ed0ff01`, `24a67f7`, `4ad334f`, `7b6b17f`; Dailix
`f63049f`, `62021a2`, `0000000`):
- A clicked card stayed hovered (a card gone sends no Exit): lit on
  return and frame-rate ticks through the whole session, in both
  programs. Let go of on leaving; ticks only for a card that moves.
- An edit saved while its strip was being made kept the old frames: the
  strip is dated as the edit it came from.
- A failed strip was final for the session; a spoiled one cached as
  none; two edits outside a trip could share a strip name, a deep path
  pass a file name's length.
- Omnix launched with a project made another edit's strip beside its
  playback.
- 1× in several keys wasn't exact; a doc comment on the wrong test; the
  golden files open to line-end conversion on Windows; `snap` repeated;
  a personal path in a comment.
- Dailix's CI couldn't check a private Omnix out, and named it fixedly;
  both build `--locked`.

Left, and where it belongs:
- **Clippy isn't at zero**: about 31 warnings in Omnix (mostly
  `too_many_lines` in functions not touched since the lint came in), one
  in Dailix (`main.rs` `run`). They go as their functions are next
  touched (`code-rules`); CI can take `-D warnings` once they're gone.
- **`Cut::len` and `Cut::clip_len`** say the same: step 2 of the time
  seam moves `len`'s callers to `edit_len` or `clip_len` and drops it.
- **Dailix's CI follows Omnix's main**, not a pinned commit, and its lock
  resolves Omnix's dependencies at its own patch versions: on purpose
  while the two move together; pin at the first release that needs it.
- **Dailix has no tests** for which edits it follows or the posters'
  order on a trip's card: with its next change there.
- A strip's temporary file can stay behind if the program dies in the
  write's last instant: harmless, never read.

## Small audit of 2026-11-12 (since `f34981a`: voices 103, Dailix 104, 99b, framing 107)

Two read-only reviews (core; window and Dailix), 23 findings. Fixed the
same night, each with tests:
- groups and sync locks together: a locked title moved twice, a group's
  others stayed when its first cut went, a drag left a locked song behind
  its group — `9db7e8b`;
- frame keys: moved as one within their lanes, never onto another, held
  past their lanes; `AutoOp::Put` lays a lane down as it is, so «All of
  this clip» / «Whole film» no longer add flat ends — `f970385`;
- voices: the level kept without a loudness, no offer of the voice a cut
  plays, the marking read once, the last choice wins, a gone cut left out
  of the batch, undo closes the sound menu and the picked key — `9c19f04`;
- framing by hand: the drag at any zoom and turn (`Frame::moved`), steps
  closed, ordinary cuts only, keys within the cut, K and Del as meant —
  `5a16325`;
- Dailix: Esc closes the day's videos, `ALL_DAYS` in one place, times
  read once — Dailix `b25998c`, Omnix `6a0c250`;
- doc comments back on their items, indentation — `ff06df4`.

Left, with when:
- **With 107b:** a frame off the middle at 100 %, or turned, shows black
  past the picture (the doc says so now); keep the panel's ranges to what
  covers the picture, or zoom to cover, when the box over the picture
  comes.
- **Next time framing by hand is touched:** a wheel notch in the middle
  of a drag closes the drag's step early (two steps).
- «Keep as it is» on the voices offer is an undo step of its own
  (it changes the project); fine unless the user minds.
- Dailix's `Ops::change` (sheet) is 105 lines, old: split when next
  touched.

## Small audit of 2026-11-11 (since `3c9a534`: beats, sync lock, groups, the film's end, pieces)

Two read-only reviews, the core and the window, the day after the big
one (the tracker hook said so: 2799 lines, 52 commits). Fixed the same
night, each with tests:
- a selection moves as one op, `ProjectOp::Shift` (a group dragged by
  any but its first clip moved that one twice and left the first; lane
  mates broke apart; a beat pulled moved unrelated clips in several
  steps; a grouped single cut left its song; Alt narrowed a set; a song
  or text couldn't be clicked out of a set) — `4215800`;
- joined pieces keep each one's marks, points, automation, effect keys
  and tracks — `fdec99b`;
- the film's end holds when a lane's placement would push past it;
  trimmed fades stay within; unknown ids said — `5a47cb1`;
- the playing cut found again after deleting a set or joining pieces —
  `3fe7df4`; Alt+←/→ steps a group's run — `29aff46`;
- `check()` sees the groups; doc comments back in place — `5f99baf`;
- sync lock rebuilt on the user's choice (cut the song where the
  picture is): inserts, joins apart, songs across the edit, drags back,
  clips under deleted picture — `10198ab`.

Left, each with when it's due:
- **When beats get their next step:** `beats::pull_to` as an op or an
  `omnix beats --pull` option, and `describe` listing a clip's shown
  hits in edit time (an agent can't line a song up now). `onsets` may
  place a hit up to 10 ms early over a loud steady sound (unproven: try
  on the user's songs; then take the onset from the band `rise` chose).
- **Next time `props.rs` is touched:** the property test has none of
  MoveTogether, JoinPieces, Group/Ungroup/GroupLook, TrimToEnd, Shift,
  SyncLock, Beats, and no sync-locked track in its fixture.
- **Next time the timeline is touched:** `OverlayLane::past_end` repeats
  `Project::past_end`; `Timeline::on_frame` uses the playing clip's fps
  for every cut (mixed frame rates snap wrong); the sound lane's cache
  key leaves out the fps (stale beat notches); a second `impl
  OverlayLane` block to merge; the sound menu's hand-counted rows.
- **Next time `project.rs`'s groups are touched:** one helper for every
  clip's (id, group), written out four times now.
- **With 360 footage:** joined pieces keep the first piece's view keys
  only.
- **Ask the user:** Shift+Del deletes the whole selected set, like Del.
- Ops files written with the old `SoundOp::Beats { track }` no longer
  parse (only agents' saved files; none known).

## Audit of 2026-11-10

Five read-only reviews (dead and stale code; bugs in the week's work;
design against `code-rules`; the core API's gaps for an agent; Dailix's
voices and sheet), merged and ranked. Each fix is its own commit, and
its line leaves this file when it's done (the history is in git). Line numbers as of `0000000`.

## A. Bugs

All fifteen fixed, each with a test (`git log --grep 'audit A'`, Omnix
and Dailix).

## B. Design (`code-rules`)

All done (B1–B12). The grade's values by name in one `EFFECTS` table;
tracks and items one way each; the timeline's `LaneHead` and one
`active_lane`; pictures copied through `folder_for`, the project's
folder asked once; `grade::luma`, `grade::level`, `MusicClip::local`,
`App::frame_len`; the film's fades in the Transitions panel's own code;
the range, the sound menu and Dailix's Make recipe and speech as tested
functions; no `DerefMut` on `Edit` outside tests (ops through `put`,
what the player learns of a clip through `learn`; `flat` stays a
`serde(skip)` field the core's view keys read); the four long functions
of that week split (older ones are split as they're next touched); the
GPU against the CPU with every grade value, the knee named. Loudness
(the user's decisions, 2026-11-11): `from_sheet` measures the stretch
each cut plays (B11); Dailix compares voices at −20 and Omnix sets the
film at −16, two purposes, two rules, each saying why (B12).

## C. Core API gaps (what an agent can't see or do)

All done (C1–C12). `describe` says the edit's aspect, levels and fades,
a cut's view, settings and sound, a text's look, an item's own time and
keys; the aspect is an op; ops hold values to their ranges and `apply`
warns of what's missing; `looks` lists LUTs and fonts and saves
templates; `text_field` sets one field of a text; `--cuts` takes ids;
the ops schema describes every op and gives each value its range and
default; `omnix frame`, `omnix scopes` and `mixcheck --every` measure
what the player shows; `--ops` prints a measuring command's ops.
Dailix: `about`, `voice use`, and `sheet check` saying a voice that
isn't made.

## D. Stale comments and leftovers

All fixed (Omnix `55162c9`, Dailix `5f56fd8`). No large dead code was
found; every message variant is built and matched; settings are each
read and written.
