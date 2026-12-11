# 58 — Underwear on the avatar

Provenance: maintainer's functional brief (2026-12-11: underwear on the
avatars, above all when they have a real look rather than the grey dress
form, and a way to show it or not; then: charcoal grey by default, a top
for girls from 11, a button in the 3D view's bar); general garment-making knowledge of
underwear cuts (where briefs, boxers and a bra sit on the body's
landmarks); the shapes are drawn by our own code from the body's
measured landmarks, no third-party asset; the colours are our own picks.

## Status (2026-12-11)

Done: briefs, boxers and a bra painted on the built-in body in a skin
tone, `auto` by the body, six colours (charcoal by default), shown or
hidden from the Body panel, the 3D view's bar or
`avatar.set_underwear`; in the 3D view, photos, the tech pack and the
3D exports. Project files: schema v37 (`avatar.underwear`);
`project.summary` gives the avatar's skin and underwear.

Open: the maintainer judges the cuts on screen (checked on path-traced
renders of a woman, a man, a girl of 12, a boy of 4, a women's plus
size and a man in briefs) and clicks the Body panel's rows and the 3D
view's button.

## User story

A designer shows a client a dress on a body in a skin tone (spec 51).
The body is naked under the cloth: wherever the dress is open, thin or
short, the client sees it, and a picture of it cannot be sent as is.
With underwear on the body, the photo is decent and reads as a fitting.
A designer of swimwear or lingerie, who drapes their own pattern there,
takes it off with one click.

## Behavior

- **Painted, not worn.** The underwear is drawn into the body's skin
  image: it has no thickness, is not simulated, and changes nothing in
  the drape (the body's shape, its collision surface and every drape
  result stay bit-identical). It moves with the body, as the skin does,
  when it walks or is posed.
- **Seen** only on the built-in body in a skin tone (spec 51), like the
  face and hair (spec 52). The dress form has none (it stays smooth
  and grey, a tool for pattern work); an imported body has no image to
  paint on and has none either.
- **Two pieces**, each chosen on its own:
  - **Top**: `auto` (the default), `none`, `bra` (a soft bra with a
    band under the bust, cups up to a scooped neckline from the armpits,
    straps over the shoulders, a straight band at the back).
  - **Bottom**: `auto` (the default), `none`, `briefs` (from just
    under the waist to the leg openings, cut on a diagonal from the hip
    to the crotch), `boxers` (from the waist to a straight hem a third
    of the way down the thigh).
  - `auto` follows the body: a woman (an adult, mostly feminine) wears
    a bra and briefs, a man (an adult, mostly masculine, the same test
    as the man's skin image) boxers and no top, a girl of 11 or more
    (a child, mostly feminine) a bra and briefs, a younger girl or a boy
    briefs and no top. Changing the body's sex or age changes what `auto` gives.
- **Colours**: `charcoal` (the default, #3A3D42), `black`, `white`,
  `beige`, `navy`, `rose`. One colour for both pieces.
- **The look**: a flat fabric colour (the views light it), slightly
  darker bands at the edges
  (the elastic: the waistband 20 mm on the briefs, 30 mm on the
  boxers, 8 mm at the leg openings, 12 mm on the bra's band, 6 mm along
  the cups' top; the straps 12 mm wide, darker all along). The edges are smooth
  (anti-aliased), not stair-stepped. Nipples, and the groin's shading,
  do not show through.
- **Shapes follow the body**: each line is placed on the landmarks of
  the model's reference body (waist, hips, crotch, the bust apexes,
  underbust, armpits, thighs) and painted on its surface, which every
  body is a deformation of: the same cut sits at the same place on every
  size, silhouette, cup, sex and age, and moves with the skin. A line
  crosses the skin image's seams without a break (the shapes are worked
  out on the body in 3D, not on the flat image).
- **Shown or hidden**: a switch, on by default, hides or shows the
  underwear without forgetting the choice. It acts everywhere the body
  is drawn: the 3D view, photos, the tech pack, the 3D exports (GLB,
  OBJ, game), whose skin image carries the underwear when it is shown.
- **Saved** with the avatar (`underwear`, left out when everything is
  the default); kept when the measurements change, a size is shown or
  the skin changes. Files of the previous schema open with the defaults,
  so a body in a skin tone now wears underwear (the switch takes it
  off).

## Data

- No new asset. The skin image of spec 51 (1024 pixels, per tone and
  sex) is composed with the underwear worn: each texel of the image is
  taken to its point on the reference body (the model's adult feminine
  base body, at rest; the body's triangles drawn in the image's
  coordinates), the shapes tested there, and the fabric colour laid
  over the skin, its edges anti-aliased over the texel's size on the
  body. Texels just outside the
  image's islands take the colour of the nearest inside one, so the
  mipmaps do not bleed skin at the seams.
- The composed image is cached by tone, sex and the pieces and colour
  worn: it does not depend on the measurements, so dragging one never
  makes it again.
- If 1024 pixels leave the edges blurred on screen (about 3 to 4 mm
  of body per pixel on the torso), the composed image is made at 2048,
  the skin image scaled up for it; decided at implementation from a
  close-up render.
- Project files: schema v37, `avatar.underwear {top, bottom, colour,
  shown}`, each left out when it is the default (`auto`, `auto`,
  `charcoal`, `true`); a v36 file migrates to the defaults; a new golden
  file for v37.

## Commands

- `avatar.set_underwear {top?, bottom?, colour?, shown?}`: what is left
  out stays; one undo step; refused without an avatar
  (`invalid.no_body`). Accepted on any body (the choice is kept on the
  dress form or an imported body, and shows once a skin tone is
  chosen on the built-in body).
- `avatar.get` adds `underwear`: the four settings, and what `auto`
  gives on this body (`top_worn`, `bottom_worn`).

## UX

- The Body panel, under **Hair** (so under the body model, with
  **Skin**), when a tone is chosen: **Underwear**, a switch to show it,
  two lists (**Top**: Auto, None, Bra; **Bottom**: Auto, None, Briefs,
  Boxers) and six round swatches of the colours, the current one
  ringed; a tooltip names each. A change shows at once. The lists and
  swatches are greyed while the switch is off.
- The 3D view's bar has a button that shows or hides the underwear
  (the same setting as the switch, one undo step), there when the body
  is in a skin tone.

## Acceptance criteria

- A new project's body in a skin tone wears charcoal underwear: a bra
  and briefs for a woman and a girl of 11 or more, boxers for a man,
  briefs for a younger child, in the
  3D view and a photo; the dress form wears none.
- The switch or the 3D view's button off, the body is as before this spec; on again, the same
  pieces and colour come back; undo restores each change.
- Walking and raising the arms, the underwear stays where it was on
  the body; its lines cross the image's seams (the sides, the inner
  thighs, the shoulders) without a step.
- On a women's 34 and 52, a cup D, a men's 60, a child of 4 and of 12,
  the band sits under the bust, the waistband between waist and hips,
  the leg openings on the hip and the thigh: no line on the face, the
  arms or the knees.
- A drape on a body with underwear and the same drape without it give
  bit-identical cloth.
- A GLB exported with the underwear shown opens in another viewer
  with it, as in the app; with it hidden, without.
- Files of v36 open with the defaults; the v37 golden file loads.

Later, if asked: more cuts (a thong, a bralette, swim trunks), a colour
for each piece.
