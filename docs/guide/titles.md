# Titles, pictures and bars

Over the picture go words (a title, a place, a date), pictures (a map,
a ticket, a logo) and cinematic **bars**, the black bands that make a
film look wide. Text lies on the **Text** lane, pictures and bars on
the **Overlay** lane; both sit over **Video** on the timeline. The
tutorial shows the first title: [Add a title](tutorial-2-omnix.md#add-a-title).
This page goes further.

## Add text and change it

1. Put the playhead where the words should appear.
2. In the row under the picture, select **Add text over the picture, at
   the playhead** (the **T** with a plus). Five seconds of «Text» land
   on the **Text** lane, and the **Effects** panel opens.
3. Under **Text**, select the words and type yours.
4. Pick the font, **Bold**, **Size**, **Align**, a **Colour**, and
   **Shadow** or **Outline** (its width and colour under it).

To change text later, select it on the **Text** lane and press **G**:
the **Effects** panel opens on it. Drag its ends on the lane to show it
longer, drag its block to move it in time, and drag its box on the
picture, paused, to place it. **Place** in the panel has the same as
sliders: **Across**, **Down**, **Size**, **Rotation**.

The built-in fonts come with Omnix, so the text looks the same on any
machine. The others are your system's.

## Make it come on and go off

1. Select the text (or a picture) and press **G**.
2. Under **Animate**, open the **In** list and select how it comes on:
   **Fade**, **Slide ←**, **Slide →**, **Slide ↑**, **Slide ↓**, **Pop**,
   **Zoom**, **Spin**, **Blur** or **Reveal**.
3. Drag **Length** to set how long it takes.
4. Do the same with **Out** for how it goes off.

**✕** beside a list takes that animation off. Each animation becomes
clips on the item's **Effects** and **Motion** lanes, so you can see
and change them there; they stay on the item's ends when you trim it.

![Three moments of one edit: the title «Summer by the sea» over the beach, selected; a picture dressed as a Polaroid over a street; 2.39:1 bars over the garden.](img/omnix-titles.png)

## Add pictures

1. Put the playhead where the pictures should start.
2. In the row under the picture, select **Add pictures over the
   picture, at the playhead**.
3. Choose one or more pictures (PNG, JPEG, WebP, BMP, TIFF).

They land on the **Overlay** lane, five seconds each, one after
another. A PNG's transparent parts show the video through. From the
bin's **Pictures** tab: right-click a picture and select **Add over the
picture at the playhead**.

Select a picture and press **G**: under **Kind**, dress it as
**Sticker** (a white cut-out edge), **Polaroid** (on a white card) or
**Picture in picture** (rounded, a thin border), each with a shadow;
**Plain** takes it off. **Place**, **Show** (**Opacity**, **Reveal**,
**Blur**) and **Animate** work as for text.

## Add bars

1. Put the playhead where the bars should come in.
2. In the row under the picture, select **Cinematic bars at the
   playhead**. Ten seconds of bars land on the **Overlay** lane.
3. Press **G**: they're selected already. Under **Bars**, pick how wide the
   picture between them is (**2.39:1**, **2.00:1** or **1.85:1**), **Black**
   or **White**, and drag **Slide** for how long they take to slide in
   and out.

Drag their ends on the lane to cover more or fewer clips. **Opacity**,
under **Show**, makes them see-through.

## Bars and the edit's shape

The film's shape is the **Aspect** list in the top bar: **Free**,
**16:9**, **9:16**, **4:3**, **1:1** or **2:1**. It sets the picture
you see, saved frames and the export; **Free** fills the window and
exports as 16:9.

Bars don't change the shape: they paint bands over it. On a 16:9 film,
**2.39:1** bars cover about an eighth of the height at the top and the
bottom. A film already as wide as the bars, **2:1** with **2.00:1**
bars, shows none. For a file that is itself wide, choose **2:1** in
**Aspect** instead.

## More than one lane

**Text** and **Overlay** can each have several lanes: a higher lane is
drawn over the lanes below, so a title can sit over a picture over
another picture.

- **+** at the head of the top lane adds a lane over it; **×** on an
  empty lane takes it away; the eye hides a lane from the picture.
- Select an empty stretch of a lane: what you add next goes there.
- **Alt+↑** or **Alt+↓** moves the selected text or picture a lane up or
  down; past the top, it makes a new lane.
- Right-click a lane's name: **Rename…**, and **Sync lock**, which keeps
  what's on it over its picture when clips before it get shorter or
  longer (see [Sync lock](explanation.md#sync-lock)).
