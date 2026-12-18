# 51 — The avatar's skin

Provenance: maintainer's functional brief (2026-12-08: skin colours for
the bodies, for more realism, not too many, the dress-form colour kept
as the default; plain colours tried first and judged too flat: lips,
blush and eyes were missing, so MakeHuman's skin textures; the lightest
of six tones dropped the same day); MakeHuman's
CC0 system assets (skin and eye images, eye mesh; see
`assets/avatars/README.md`); general knowledge of human skin tones (the
six colours are our own picks).

## Status (2026-12-08)

Done: five skin tones besides the dress form, set from the Body panel or
`avatar.set_skin`. On the built-in body a tone is MakeHuman's skin image
recoloured to it, with eyes; in the 3D view, photos and the tech pack.
Project files: schema v35 (`avatar.skin`).

Open: the maintainer judges the textured look on screen. Palms and
soles keep the image's lighter shade. Since spec 52 (2026-12-08): a
relaxed face, dark brown eyes, eyebrows, eyelashes and hair, and the
3D exports carry the skin's and eyes' images.

## User story

A designer shows a client the garment on a body of their skin tone,
instead of the grey dress form, and keeps the dress form for pattern
work.

## Behavior

- **Looks**: `mannequin` (the default: each view's dress-form colour)
  or a tone, `light` (#E1B899), `medium` (#C69472), `tan` (#A87B5C),
  `brown` (#7A4E35), `dark` (#4A2E21); `very_light`, dropped before any
  release, is read as `light`. The body's shape does not change.
- **The built-in body in a tone** wears a skin image: MakeHuman's young
  caucasian skin for the light tone, the asian one for medium
  and tan, the african one for brown and dark; a man's for a mostly
  masculine adult, else a woman's (children included). Each pixel is
  scaled, channel by channel in linear light, by the tone over the
  image's median colour: the median becomes the tone, and lips, blush,
  nails, nipples and shading keep their contrast. The hair painted on
  the groin is filled with the skin around it (the body is smooth
  there, like a dress form). It has **eyes** (dark brown irises since
  spec 52), which follow the body's shape and pose; its face, eyebrows,
  eyelashes and hair: spec 52.
- **An imported body** in a tone is that colour, plain.
- **Saved** with the avatar (`skin`, left out for the dress form); kept
  when the measurements change, a body is imported or a size is shown.
- **Drawn**: the 3D view lights the skin as flesh (light scattered under
  it, a soft gloss) with the shadows of the hair, the garments and the
  body on it, and catch lights in the eyes (2026-12-18); photos give the skin a soft gloss (no
  subsurface scattering) and the eyes a wet one; the tech pack's views
  are the 3D view's; the GLB, OBJ and game exports carry the body's
  skin image and its eyes (spec 52), an imported body its tone.

## Data

- The body pack (`R3DBODY3`, `R3DBODY4` since spec 52) carries the look: the body's texture
  coordinates (vertices split along the image's seams, the body's own
  vertices unchanged for the simulation) and two eyes, each a mesh in
  the frame of the 24 body vertices nearest its centre (centre, mean
  radius, three axes), so it moves, turns and grows with the head.
- `assets/avatars/skins/`: six skin images (1024 pixels) and the eye's
  (512), JPEG, written by `cargo xtask fetch-makehuman` from the pinned
  archive.

## Commands

- `avatar.set_skin {skin}`: one undo step; refused without an avatar
  (`invalid.no_body`).
- `avatar.get` adds `skin`.

## UX

- The Body panel, under the measurements: **Skin**, six round swatches
  (the dress form first), the current one ringed; a tooltip names each.
  A click shows the body in that tone at once.

## Acceptance criteria

- A new project's body is the dress form; a swatch clicked turns it to
  that tone, with lips, blush and eyes, in the 3D view and in a photo;
  undo brings the dress form back.
- Walking or raising the arms, the eyes stay in their sockets.
- Changing the measurements keeps the tone; files of v34 open with the
  dress form; the v35 golden file loads.
