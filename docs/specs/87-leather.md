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

Done 2026-12-29: the five fabrics, their two grains and their finish. Tried
in the app on 2026-12-31.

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
- Suede's weight, thickness and bending are measured ones (goat suede); the
  others are estimated, from goat nappa's measurements for the lambskin and
  the cowhide (docs/physics.md §3). A sample can be measured
  (spec 49).

### Look

- A **grain** relief drawn by our code, beside the weaves (spec 40):
  `fine_grain` (lambskin; coarser on imitation leather, tiny on suede, for its
  nap), `pebbled` (cowhide); patent is smooth.
- Shine: the finish of a skin or a film mirrors the room (in the 3D view, the
  backdrop and the three lights); a soft edge light for suede, as velvet has.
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
- `garment.set_relief` takes `fine_grain` and `pebbled`.
- `topstitch.add` and `quilting.add` without `stitch_mm`: 3.5 on a leather.
- Schema v56: the new fabric and relief names, nothing to migrate.

## Simulation

Presets only; no new constraint. Cowhide is stiffer to bending than any other
fabric (500 µN·m; brocade: 90): tests check that it settles on both solvers.

## Not in this spec

A marker by the hide (area, waste, number of hides); crocodile or
snake patterns (an image as a relief does them, spec 40); fur.

## Choices (maintainer, 2026-12-29)

- No marker by the hide.
- Not answered, so as proposed: the five fabrics.

## Acceptance criteria

- The five on an A-line skirt and a jacket's front: settled, no crossing,
  no blow-up, on both solvers.
- Ordered by stiffness on a strip held out: the three supple ones (suede,
  lambskin, imitation leather), then patent, then cowhide. Suede drapes better
  than lambskin in published measurements, not the other way round as first
  written here; our 25 mm mesh does not tell the three apart.
- A photo of each beside a cotton of the same colour: told apart at once by
  the maintainer.
- Commands round-trip; migration and golden file.
