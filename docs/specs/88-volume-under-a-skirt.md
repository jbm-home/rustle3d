# 88 — Volume under a skirt

Provenance: maintainer's functional brief (ROADMAP M86: a petticoat or a
hoop holds a ball gown's skirt off the legs, at rest and walking;
petticoat, crinoline, hoops, tulle that puffs); general garment-making
knowledge (a petticoat is tiers of gathered net on a yoke; a hoop skirt
hangs steel rings from the waist, each wider than the one above); our own
specs 11, 17, 45, 57, 69 and 82.

## Status

Proposed 2026-12-29; the maintainer's choices of the same day are in. Not scheduled. After
M85, whose bones (spec 82) the hoops use.

## User story

As a designer, I give my ball gown the volume it is meant to have, by what
it is worn over, as in the workroom.

## Today

- Skirts can be gathered in tiers and flounced; a stiff net alone sinks
  against the legs under the weight of what lies on it.
- Garments are worn over one another and collide (spec 17).
- The ball gown takes about 32 ms a frame on the GPU: little is left.

## Behavior

- **Petticoat**, a template, second: a yoke and 2 to 4 tiers of gathered net under
  the skirt. Its size: the skirt's length less 5 cm, and a fullness.
- **Hoop skirt**, a template, first: a light cloth with 3 to 6 rings, each a steel
  bone closed on itself. Its size: the diameter at the hem, and a
  **bell** or **cone** shape.
- Added to a project with a skirt, it goes **under** it and is hidden in the
  3D view if one wishes (spec 60).

## Commands

- `template.apply` with `petticoat` and `hoop_skirt`.

## Simulation

A trial first:

- A ring: spec 82's bone, closed, with a round shape at rest. It must sway
  in the walk without folding flat.
- A petticoat: whether gathered net at a 25 mm mesh holds a satin skirt off
  the legs, or whether the net's layers need a thickness that stands for its
  puff.
- **Gate**: the hem's diameter keeps 85 % of its value after 10 s of walk,
  no layer through another beyond a few, under 50 ms a frame on the
  maintainer's machine.

If the petticoat fails and the hoops pass, the hoops ship alone.

## Not in this spec

A volume without a garment (an unseen shape the skirt lies on); bustles, panniers (wide at the hips only), sitting down in a hoop skirt.

## Choices (maintainer, 2026-12-29)

- The real hoops, not a stand-in shape: they come first, the petticoat
  after.

## Acceptance criteria

- The gate, on the ball gown and on the circle skirt.
- A skirt without volume drapes as before, to the bit, on the CPU.
- The hoop skirt's pieces are in the marker and the exports, its rings in the
  tech pack with their lengths.
