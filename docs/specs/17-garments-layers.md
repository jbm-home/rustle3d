# 17 — Several garments and layers

Provenance: maintainer's functional brief (ROADMAP M19, 2026-11-17); general garment-making knowledge (garments worn in layers, a shirt tucked in or worn out); contacts between garments from `docs/physics.md` §5 (Bridson et al. 2002).

## Status (2026-11-19)

Implemented: several garments per project (`garment.add`, `garment.rename`,
`garment.remove`, `garment.set_layer`, `panel.set_garment`), each with its
own fabric and colour, used by the drape, the 3D view, photos and the 3D
exports (one material per garment); a template applied to a project with
pieces becomes a garment of its own, worn over the others; the garments
list in the app's inspector. Project files: schema v9 (`layer`).

Close layers (2026-11-19): garments touch through thin contacts (a
point of one kept on its side of the other's triangles, a few
millimetres away), in both solvers, so a garment fits closely over
another. A shirt worn under trousers is tucked into them; worn over
them, it hides them (docs/physics.md, "Several garments").

Out of the drape (2026-11-25, test report 2026-11-24): a garment can be
taken out of the drape and put back (`garment.set_draped`; schema v26,
`draped`, true when absent); `project.summary` lists it; the garment's
card in the app has a button for it.

## User story
As a designer, I dress the avatar in a shirt and trousers, each in its own
fabric and colour, and choose whether the shirt is worn over the trousers
or tucked in.

## Behavior
- A project holds one or more garments; every piece belongs to one. A
  garment has a name, a fabric, an optional colour and a layer.
- Layers are worn from the body out: layer 0 is next to the body; a
  garment drapes over the ones on lower layers. Changing a garment's
  layer moves the others to make room.
- Adding a template to a project that already has pieces adds a garment
  named after the template, worn over the others; the first template in
  an empty project names the project's garment.
- A new piece joins the garment its command names (`garment`, on every
  `panel.create_*`), the newest one when it names none. The app names the
  garment picked in the list, or the selected piece's.
- Moving a piece to another garment moves its linked mirror copies with
  it. Deleting a garment deletes its pieces; a project keeps at least one.
- A garment can be taken out of the drape and put back. Out of it, it
  keeps its pieces, seams, trims and placements, is edited and exported
  as a pattern like the others, but is neither simulated nor shown on
  the avatar: the other garments drape without it (the drape starts
  again, carried over, as for any edit). Its layer is kept for when it
  comes back.
- The simulation gives each garment its fabric. Each garment starts
  outside the ones under it (a layer's gap further out), and with several
  garments the pieces start just outside the body near their own height,
  so seams do not close across a gap through another garment.
- Garments stay in their layer order as they drape: a garment's cloth
  stays outside the cloth of the garments under it, as close as the
  fabrics are thick; it passes inside another only around that one's
  free edges (a shirt tucked into the waistband).

## UX
- With nothing selected, the inspector lists the garments from the body
  out, each with its fabric swatches, arrows to wear it under or over its
  neighbour, and a delete button; "Add a garment" below.
- Each garment is a card set apart (its own border and shadow) with a
  header band: its name and layer, and the under / over arrows. Clicking
  the header folds the rest of the card away (and back); the arrows stay
  on the header. Folded or not is kept while a piece is selected
  (maintainer, 2026-12-11).
- A piece's inspector has a Garment menu when the project has several.

## Acceptance criteria
- Every new command has an apply → undo → redo test; old project files
  load (migration v8 → v9).
- Trousers with a shirt worn over them drape with closed seams, each in
  its fabric, the shirt starting outside the trousers.
- A shirt worn under trousers drapes tucked into them: from the hips to
  under the waistband no shirt shows through the trousers, front or
  back, on the CPU and the GPU; a T-shirt worn over trousers hides them.
