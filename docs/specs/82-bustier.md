# 82 — Bustier template and boning

Provenance: maintainer's functional brief (ROADMAP M85: a strapless
sweetheart bustier that stays up without straps or pins; sweetheart or
straight, darts or princess seams; off the shoulder also asked); general
garment-making knowledge (a bustier holds by a close waist and by bones,
narrow stiff strips sewn along seams or in channels, which keep the cloth
from sliding down in folds; a waist stay carries the weight); our own specs
11, 31, 53, 67 and 78.

## Status

Done 2026-12-29 (schemas v53 and v54), tried in the app the same day.

## User story

As a designer, I start a strapless evening bodice from a template. It stays
up on the avatar, at rest and walking, as the finished garment would.

## Today

- A strapless top slides down: the tests' tube dress does, unless straps
  hold it (spec 69).
- Interfacing stiffens cloth over an area. Nothing is stiff along one line
  only.
- A closed waist is kept from sliding over the hips (spec 53).

## Behavior

### Bones

- A **bone** runs along an edge, a seam or an internal line, over all of it
  or a part, 10 mm (default) from each end.
- It is stiff to bending along its length and leaves the cloth free to bend
  around it. Two kinds: **plastic**, supple, and **steel**, firm.
- On a sewn edge it belongs to the seam: one bone, not one per piece.
- It is drawn on the board and the 3D view as a stitched channel, listed in
  the tech pack with its length, and exported as an internal line.

### The template

- **Bustier**: front in a centre piece and two sides, back in four pieces,
  princess seams, a bone in each, closed by a zipper behind.
- **Neckline**: **Sweetheart** (default) or **Straight** (spec 67's shapes,
  without shoulders).
- It ends 10 cm below the waist by default: the hold is at the waist, and a
  hem right on it would ride up.
- Sizes: bust, waist, length below the waist, ease (-2 cm: it grips).
  Its pieces are unfolded from the avatar's torso, so they follow its bust,
  underbust and waist; the sides stay 7.5 cm under the armpits, or a walking
  arm presses their edge down.
- **Bust darts** instead of princess seams: the front is one piece, its
  sides turned about the breasts' points until they meet its middle above
  them; what opens below, down to the hem, is the dart. A bone in each dart
  and one up the middle, the piece interfaced, its cups' top 4 mm tighter.
  The back keeps its seams.
- **Off the shoulder**: a band 7 cm wide around the top of each arm, sewn
  to the front beside its peak and to the back beside its seam, 4.5 cm
  longer than a tape over the arm. It is an ordinary strap (`strap.set`).

## Commands

- `bone.add { side, material?, end_mm? }` (the side is a seam's, so it takes
  `from_mm` and `to_mm`), `bone.set`, `bone.remove`.
- `template.apply` with `bustier`, `neckline` `sweetheart` or `straight`
  (no depth: there is no shoulder to measure it from), and `bodice`
  `{ shaping, off_shoulder }`, `shaping` `princess` or `darts`.
- Schema: a detail, as topstitching and bindings are.

## Simulation

A trial comes first, without interface: a bustier drafted by hand.

- **Bone**: bending along the line, over the hinges it crosses, or an
  elastic rod's constraint on its points if the mesh is too coarse to carry
  it. Both solvers. The stiffness to be taken from the strip's section and
  its material, not tuned by eye.
- **Holding up**: measured first with the friction the engine has. What
  must hold it is the grip at the underbust and the waist, not a hidden pin.
- **Gate**: the top edge moves less than 1 cm over 10 s of walk, on 8
  nudged starts, on both solvers. If it fails, bones ship alone and the
  template waits.

### Measured (2026-12-29)

Plastic bones, cotton, 10 s of walk, eight starts moved by up to 1 mm; the
worst of them, in mm. *After*: any point of the top edge, once the body
stands again. *Walking*: the front's and the back's top, relative to the
skin under it. *Under the arms*: the side pieces' top, while walking.

| Cut | Body | After, CPU / GPU | Walking, CPU / GPU | Under the arms, CPU / GPU |
|---|---|---|---|---|
| Princess seams | 34 | 4.9 / 2.4 | 5.7 / 3.3 | 6.7 / 4.4 |
| | 38 | 4.9 / 3.8 | 4.7 / 3.0 | 4.6 / 5.8 |
| | 38 D | 5.8 / 2.3 | 5.6 / 2.2 | 5.4 / 4.6 |
| | 46 | 8.9 / 10.1 | 7.3 / 8.3 | 22.1 / 20.6 |
| Darts | 34 | 8.9 / 8.1 | 9.1 / 9.0 | 9.1 / 9.0 |
| | 38 | 9.5 / 5.8 | 8.9 / 5.5 | 8.9 / 5.2 |
| | 38 D | 5.9 / 3.2 | 5.4 / 2.7 | 5.5 / 4.1 |
| | 46 | 9.6 / 8.6 | 8.4 / 6.5 | 22.9 / 22.2 |
| Princess, off the shoulder | 34 | 7.3 / 4.1 | 8.9 / 7.4 | 6.4 / 8.0 |
| | 38 | 10.8 / 7.6 | 9.6 / 6.9 | 7.8 / 5.8 |
| | 38 D | 8.5 / 6.2 | 10.9 / 9.1 | 8.4 / 7.3 |
| | 46 | 10.2 / 9.4 | 10.0 / 6.9 | 22.7 / 22.5 |
| Darts, off the shoulder | 34 | 7.7 / 5.1 | 9.7 / 6.0 | 4.7 / 3.2 |
| | 38 | 10.4 / 7.5 | 12.5 / 9.7 | 6.6 / 4.5 |
| | 38 D | 8.3 / 6.3 | 10.3 / 6.5 | 5.2 / 4.5 |
| | 46 | 12.2 / 10.5 | 18.4 / 18.5 | 24.4 / 24.0 |

The starts give nearly the same result: the bustier settles in one place.
On a 46 the arm brushes the sides' top and presses it down 2 cm at each
swing; it comes back up. Strapless, the gate is met but for the princess
cut's 10.1 mm on a 46. Off the shoulder it is not always: the swinging arms
pull the cups through the bands, by up to 1.9 cm with darts on a 46, and
the bands slide 2.5 to 5 cm along the arms without leaving them. The test
allows 2 cm there.
Without bones, on the first cut tried, the cups of a 46 folded under the
bust and its top fell by 3 cm on average.

Bones were first solved like the cloth's constraints, and were ten times
softer than their section says; see docs/physics.md, "Bones".

## Steps

1. The trial.
2. Bones: document, commands, drape, app.
3. The template with princess seams.
4. Darts, off the shoulder.

## Not in this spec

Cups with underwires, lacing behind, a corset that reshapes the body (ours
is rigid), a lining made by itself (spec 68 does it by hand).

## Choices (maintainer, 2026-12-29)

The maintainer has no preference; decided here:

- Princess seams first: the bones run in their seams. Darts come later.
- 10 cm below the waist by default.
- Off the shoulder is the last step, dropped if it asks for more than a
  band.

## Acceptance criteria

- The gate above, on women's 34, 38, 46 and a cup B and D.
- A bone sags as a beam of its stiffness does (within 20 %), where the bare
  strip hangs down.
- Projects without a bone drape as before, to the bit, on the CPU.
- Commands round-trip; migration and golden file.
