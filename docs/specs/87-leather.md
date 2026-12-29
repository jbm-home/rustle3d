# 87 — Leather and imitation leather

Provenance: maintainer's functional brief (2026-12-29: add leather and
imitation leather fabrics, "skai"); general textile and garment-making
knowledge (leather is sold by the hide, in irregular shapes, and by its
thickness; imitation leather is a film of polyurethane or PVC on a knit or
woven backing, sold by the metre; both keep needle holes); our own specs 05,
14, 23, 40, 49 and 65.

"Skai" is a registered name: the app says **Imitation leather**, in French
**Simili cuir**, never the brand (`CLAUDE.md` §1).

## Status

Proposed 2026-12-29; the maintainer's choices of the same day are in.

## User story

As a designer, I cut a jacket or a skirt in leather or in imitation leather.
It hangs with its few, broad folds, and shines and shows its grain as the
material does.

## Behavior

### Fabrics

A new family, **Leathers**:

| Fabric | What sets it apart |
|---|---|
| Lambskin | Thin and supple, soft sheen: jackets, skirts, trousers |
| Cowhide | Thick and stiff: heavy jackets, bags |
| Suede | Supple, matte, a short nap |
| Imitation leather | A film on a knit: a little stretch, more even shine |
| Patent | A glossy, stiff film |

- Each has its own weight, thickness, stretch and bending. Leather stretches
  about alike in both directions; imitation leather follows its backing.
- Values are taken from published measurements where there are some, else
  estimated and marked so in docs/physics.md. A sample can be measured
  (spec 49).

### Look

- A **grain** relief drawn by our code, beside the weaves (spec 40): fine
  (lamb), pebbled (cow), smooth (patent), none (suede).
- Shine: a coat over the colour for the film; a soft edge light for suede,
  as velvet has.
- Folds break sharper than on a woven. The mesh shows that only down to its
  own size: said in the known limits.

### Making

- **Stitches**: topstitching is common on leather; the default stitch is
  longer (3.5 mm).
- **Pins**: leather keeps the holes. The guide says so; nothing is blocked.
- **Marker**: by the metre, as for any cloth; the guide says that leather is
  sold by the hide.

## Commands

- `garment.set_fabric` takes the new names.
- Schema: new fabric names.

## Simulation

Presets only; no new constraint. To check: cowhide is stiffer to bending
than any fabric we have (brocade: 90 µN·m), so the solver must stay stable
and settle.

## Not in this spec

A marker by the hide (area, waste, number of hides); crocodile or
snake patterns (an image as a relief does them, spec 40); fur.

## Choices (maintainer, 2026-12-29)

- No marker by the hide.
- Not answered, so as proposed: the five fabrics.

## Acceptance criteria

- The five on an A-line skirt and a jacket's front: settled, no crossing,
  no blow-up, on both solvers.
- Ordered by stiffness on a hanging strip: lamb the most supple, cowhide the
  least.
- A photo of each beside a cotton of the same colour: told apart at once by
  the maintainer.
- Commands round-trip; migration and golden file.
