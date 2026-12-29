# 82 — Bustier template and boning

Provenance: maintainer's functional brief (ROADMAP M85: a strapless
sweetheart bustier that stays up without straps or pins; sweetheart or
straight, darts or princess seams; off the shoulder also asked); general
garment-making knowledge (a bustier holds by a close waist and by bones,
narrow stiff strips sewn along seams or in channels, which keep the cloth
from sliding down in folds; a waist stay carries the weight); our own specs
11, 31, 53, 67 and 78.

## Status

Proposed 2026-12-29; the maintainer's choices of the same day are in.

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
- Sizes: bust, waist, length below the waist (0: at the waist), ease (negative: it grips).
  It is cut to the avatar's bust, underbust and waist.
- Later in the same spec: a version with **bust darts** instead of princess
  seams, and **Off the shoulder**, with a band around the upper arms.

## Commands

- `bone.add { on, from_mm?, to_mm?, kind? }`, `bone.set`, `bone.remove`.
- `template.apply` with `bustier`.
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
- A boned seam keeps straight within 5 mm where the same seam without a bone
  folds.
- Projects without a bone drape as before, to the bit, on the CPU.
- Commands round-trip; migration and golden file.
