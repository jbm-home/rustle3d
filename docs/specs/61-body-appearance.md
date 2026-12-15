# 61 — The body's appearance on a side of its own

Provenance: maintainer's functional brief (2026-12-15: the Body panel
keeps everything about the measurements; a panel opening on its right
sets the looks, skin colour, haircut and underwear; it must be
intuitive, being an important part; a preview of each haircut; then:
a grid of pictures, drawn by the app, a button that opens and closes
the side); the braid's dark patches from spec 52's open points; the
light evened out by homomorphic filtering (Oppenheim, Schafer and
Stockham, Proc. IEEE 1968); our own layout and wording.

## Status (2026-12-15)

Done: the appearance side, the hairstyles' pictures, the braid's image
evened out. Not seen on screen by the maintainer yet.

## User story

A designer sets up the body for a client: a size, then the looks. In
the Body panel the measurements stay together; **Appearance** opens a
side where the skin tones, the hair colours and every hairstyle are in
sight at once, each style shown on the client's body's own head in the
colour chosen, so a cut is picked by looking, not by reading names.
The braid, worn by the client, no longer shows black patches on the
side of the head.

## Behaviour

- The Body panel (520 px) keeps the preset, adult or child, the kind
  of body and the age, the measurements, the cup, the nearest size,
  the fitted measurements, More measurements, the presets and
  **Apply**.
- Under the preset, an **Appearance** button: a round swatch of the
  skin (with a band of the hair colour on a skin tone), the word
  Appearance and, under it, the skin's and the hairstyle's names; a
  chevron says whether the side is open. A click opens the side on
  the panel's right (400 px, the panel widening smoothly); a second
  click, or the side's cross, closes it.
- The side, from top to bottom:
  - **Skin**, the chosen tone named beside the title, six swatches (the
    grey dress form and five tones).
  - **Hair**, the style named beside the title: six colour swatches,
    then a grid of the eleven styles (none first), four to a row, each
    an 80 px picture with its name under it, the chosen one ringed and
    its name in bold. A click puts it on.
  - **Underwear**: the switch, Top and Bottom side by side, six colour
    swatches.
- On the grey dress form, the side says that a skin tone gives the
  body hair and underwear, and greys them out.
- Every change shows at once in the 3D view behind, as before (the
  same commands: `avatar.set_skin`, `avatar.set_hair`,
  `avatar.set_underwear`, one undo step each).

## The hairstyles' pictures

- Drawn by the app (r3d-ffi `Engine::hair_previews`), off the UI
  thread, when the side opens and again after the skin, the hair
  colour or the body changes: the project's fitted body at rest, its
  skin, eyes and hair colour, its underwear, one 160 px square picture
  per style, the head and the top of the shoulders seen turned about
  50° from the front, on the light 3D view's backdrop.
- While they are drawn (about a second), or without a graphics card,
  each tile shows a plain face icon; the names are enough to choose.
- Not saved anywhere: they follow the body.

## The braid

MakeHuman's braid image is painted with its lighting: broad dark and
light patches that the views' own shading darkens again, so the side
of the head looked black. `cargo xtask fetch-makehuman` now evens out
the light of that image alone before grading it (spec 52): each texel
the braid shows is scaled in linear light by the image's median over
its neighbourhood's mean (a Gaussian of 16 px on the 1024 px image,
at most 16 times brighter or darker), so the patches go and the
strands' finer contrast stays. The other images are unchanged (the
same pixels). A slightly darker crown remains in a back view, from the
mesh's own shading.

## Tests

- r3d-ffi: one PNG per hairstyle, none first, the braid among them,
  different from one style to the next; none without an avatar.
- App integration test (measurements_test): Appearance opens the
  side; on the dress form it says why the hair waits; a skin swatch,
  a hairstyle's picture, a hair colour, the underwear's bottom, colour
  and switch change the avatar; the cross closes the side.

## Acceptance criteria

- The Body panel shows only the body's shape and measurements until
  Appearance is clicked.
- The eleven hairstyles can be compared at a glance, in the colour
  chosen, and one is put on in one click.
- The braid shows no large black patch on the side of the head.
