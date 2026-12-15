# 60 — Show or hide a garment in the 3D view

Provenance: maintainer's functional brief (2026-12-15: in a ball gown,
hide the overskirts with one click to put the dress under them back in
place or look at its details; hidden for the session only; then: the
eye stays on a folded card, photos and exports ignore it in a first
version); general garment-making knowledge of layered outfits.

## Status (2026-12-15)

Done: the eye on each garment card's header in the app; the engine
neither draws nor picks a hidden garment in the 3D view. Not seen on
screen by the maintainer yet.

Open question: whether photos and 3D exports should leave a hidden
garment out. They ignore the hiding for now: it is a view setting of
the app, not part of the document, so commands (CLI, MCP) do not know
it. Doing it would mean a parameter on the photo and export commands
that the app fills in.

## User story

A designer drapes a ball gown of five garments: a dress and overskirts
of tulle and organza over it. The dress's bodice has slipped at the
waist, but the overskirts cover it: it cannot be seen nor grabbed. They
hide the overskirts, pull the dress back in place, look at its seams,
then show the overskirts again: they hang where they had draped,
having followed the dress all along.

## Behaviour

- Each garment card in the right-hand panel has an eye on its header,
  beside the layer arrows, shown whether the card is folded or not.
  Clicking it hides the garment in the 3D view; clicking again shows
  it. The icon and its tooltip say which.
- A hidden garment is still in the drape: it keeps draping, touching
  the garments under and over it and following the body. Only the 3D
  view leaves it out: its cloth, lines, buttons, zippers and stitches
  are not drawn, and a click, a pull, a pin, the tape measure or a line
  drawn in the 3D view go through it to what is behind.
- This is not taking a garment out of the drape (spec 17,
  `garment.set_draped`): that one changes the document and the drape.
- Hiding lasts for the session: it is not saved in the project, and
  not undone by Undo. A project opened again shows every garment.
- The pattern board is unchanged: a hidden garment's pieces are still
  drawn and editable there.
- Photos (spec 14, 35), the tech pack and the 3D exports (spec 59)
  still show a hidden garment (open question above).

## Engine (r3d-ffi)

`Engine::set_garment_hidden(garment, hidden)` and
`Engine::garment_hidden(garment)` keep the set of hidden garments. The
3D view's frame key includes it, so the view is drawn again when it
changes. The cloth marks keep the panel each one lies on, so the
hidden garments' marks are left out (`ClothMarks::retain`).

## Tests

- r3d-ffi: a hidden skirt is not picked by a click, a press or the
  tape, its view is drawn again, and it is picked again once shown.
- App integration test: the eye on a folded card hides the garment;
  a click where it was selects nothing; the eye shows it again.
