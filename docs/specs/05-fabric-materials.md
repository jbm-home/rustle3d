# 05 — Fabric materials

Provenance: maintainer's functional brief (2026-11-14); fabric model and parameters from `docs/physics.md` (Strain Based Dynamics, quadratic bending, Kawabata-style properties); general textile knowledge for fabric weights.

## User story
As a designer, I pick a fabric from a short list and see the garment behave
differently. If needed, I can fine-tune it with understandable sliders.

## Behavior
- Built-in presets: **Cotton, Denim, Jersey, Silk, Wool, Tulle,
  Organza, Satin, Taffeta, Brocade, Linen, Viscose, Gabardine,
  Sweatshirting, Stretch knit, Chiffon, Crepe, Corduroy, Velvet** with our own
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
- The fabric picker shows swatch cards with a short description ("Soft knit,
  stretchy — T-shirts").
- Satin, taffeta and brocade (2026-12-18, asked for by the agent of the
  2026-12-15 test report): a shiny fluid weave, a crisp one that stands in
  folds, a thick stiff one. The brocade has no figure of its own: a print
  draws it. Nine common ones the same day (the maintainer's choice):
  linen, viscose, gabardine, sweatshirting, a knit with elastane, chiffon
  (sheer: 0.4), crepe, corduroy and velvet, whose pile has its own shading.
  Open: whether the hoodie, sweatshirt, joggers and leggings templates
  leave jersey for them; how to choose among 19 (families, search,
  pictures). Lace waits: it needs a cut-out motif, not an even openness.
- The default view has three plain sliders (Weight, Stiffness, Stretch). They
  map to the physical parameters on log scales. "Advanced" shows every raw
  parameter with units.
- Changing a material while simulating updates the drape live.

## Acceptance criteria
- Each preset hung in the anisotropy scene (physics §8.5) gives distinct,
  plausible results (denim sags least, silk drapes most).
- Material edits are undoable commands, and presets themselves are read-only.
- Material parameters round-trip through the project JSON.
