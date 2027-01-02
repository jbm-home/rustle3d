# 05 — Fabric materials

Provenance: maintainer's functional brief (2026-11-14); fabric model and parameters from `docs/physics.md` (Strain Based Dynamics, quadratic bending, Kawabata-style properties); general textile knowledge for fabric weights.

## User story
As a designer, I pick a fabric from a short list and see the garment behave
differently. If needed, I can fine-tune it with understandable sliders.

## Behavior
- Built-in presets: **Cotton, Denim, Jersey, Silk, Wool, Tulle, Stiff net,
  Organza, Satin, Taffeta, Brocade, Linen, Viscose, Gabardine,
  Sweatshirting, Stretch knit, Chiffon, Crepe, Corduroy, Velvet, Lace, Lambskin,
  Cowhide, Suede, Imitation leather, Patent** with our own
  documented parameters (density, thickness, warp/weft stretch, shear,
  stretch limit, warp/weft bending, friction, damping).
- A material is assigned per garment (spec 17: a project holds several,
  each in its own fabric). Later: a project material library (built-in
  presets copied in on first use, plus custom ones).
- Custom materials: duplicate a preset and edit it. Parameters are validated
  (positive, within physical ranges).
- Visual properties: base color, and a print over it (built-in or the
  user's image, M21, spec 25).
- Sheer fabrics (2026-12-14): tulle and organza are seen through in the
  3D view, in photos and in the 3D exports (`FabricLook::openness`, the
  share of light passing between the threads: 0.7 and 0.45;
  `docs/rendering.md` §2). Two layers hide more than one, and cloth seen
  at a slant more than face on.

## UX
- The fabric picker (2026-12-18, in place of a row of round colour
  swatches, unreadable at 19) is a button with the garment's fabric: its
  picture, its name and a short description. It unfolds under it, in the
  side panel, the fabrics by family (`Fabric::family`): everyday, knits,
  flowing, dressy, sheer, leathers. Each is a picture with its name, its tooltip
  the description. Picking one leaves the list open, so the user tries
  several while the garment changes; the button folds it. (A panel over
  the views was tried first: it hid the garment.)
- The pictures (`Engine::fabric_previews`) show 6 cm of each fabric in its
  usual colour, not the garment's, drawn by the 3D view with its weave,
  sheen and openness (a dark bar behind a sheer one). Its folds are drawn,
  not simulated: their width follows the bending length. They are drawn
  once per run of the app; without a graphics card the tiles keep the
  fabric's plain colour.
- Satin, taffeta and brocade (2026-12-18, asked for by the agent of the
  2026-12-15 test report): a shiny fluid weave, a crisp one that stands in
  folds, a thick stiff one. The brocade has no figure of its own: a print
  draws it. Nine common ones the same day (the maintainer's choice):
  linen, viscose, gabardine, sweatshirting, a knit with elastane, chiffon
  (sheer: 0.4), crepe, corduroy and velvet, whose pile has its own shading.
  Open: whether the hoodie, sweatshirt, joggers and leggings templates
  leave jersey for them. Lace came with
  M89 (spec 84): open by its motif, not evenly. The leathers came with M103 (spec 87).
- The default view has three plain sliders (Weight, Stiffness, Stretch). They
  map to the physical parameters on log scales. "Advanced" shows every raw
  parameter with units.
- Changing a material while simulating updates the drape live.

## Acceptance criteria
- Each preset hung in the anisotropy scene (physics §8.5) gives distinct,
  plausible results (denim sags least, silk drapes most).
- Material edits are undoable commands, and presets themselves are read-only.
- Material parameters round-trip through the project JSON.
