# 51 — The avatar's skin

Provenance: maintainer's functional brief (2026-12-08: skin colours for
the bodies, for more realism, not too many, the dress-form colour kept
as the default; plain colours first, to be validated before MakeHuman's
skin textures are considered); general knowledge of human skin tones
(the six colours are our own picks).

## Status (2026-12-08)

Done: six skin tones besides the dress form, set from the Body panel or
`avatar.set_skin`, shown in the 3D view, photos, the tech pack and the
3D exports. Project files: schema v35 (`avatar.skin`).

Open: the maintainer validates the plain tones; if they are not enough,
MakeHuman's CC0 skin textures (their assets repository, not the one the
body comes from) would need the body's texture coordinates in the pack.

## User story

A designer shows a client the garment on a body of their skin tone,
instead of the grey dress form, and keeps the dress form for pattern
work.

## Behavior

- **Looks**: `mannequin` (the default: each view's dress-form colour)
  or a tone, `very_light` (#F2D6C6), `light` (#E1B899), `medium`
  (#C69472), `tan` (#A87B5C), `brown` (#7A4E35), `dark` (#4A2E21). The
  body's shape does not change.
- **Saved** with the avatar (`skin`, left out for the dress form); kept
  when the measurements change, a body is imported or a size is shown.
- **Drawn**: in the 3D view the tone with a soft sheen and a faint
  gloss (the dress form stays matte); in photos the tone with a soft
  gloss (the dress form satin); the tech pack's views like the 3D view;
  the GLB and game exports colour the avatar's material with it.

## Commands

- `avatar.set_skin {skin}`: one undo step; refused without an avatar
  (`invalid.no_body`).
- `avatar.get` adds `skin`.

## UX

- The Body panel, under the measurements: **Skin**, seven round swatches
  (the dress form first), the current one ringed; a tooltip names each.
  A click shows the body in that tone at once.

## Acceptance criteria

- A new project's body is the dress form; a swatch clicked turns it to
  that tone in the 3D view and in a photo; undo brings the dress form
  back.
- Changing the measurements keeps the tone; files of v34 open with the
  dress form; the v35 golden file loads.
