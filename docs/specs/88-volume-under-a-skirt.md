# 88 — Volume under a skirt

Provenance: maintainer's functional brief (ROADMAP M86: a petticoat or a
hoop holds a ball gown's skirt off the legs, at rest and walking;
petticoat, crinoline, hoops, tulle that puffs); general garment-making
knowledge (a petticoat is tiers of gathered net on a yoke; a hoop skirt
hangs steel rings from the waist, each wider than the one above); our own
specs 11, 17, 45, 57, 69 and 82.

## Status

Hoops built 2027-01-01, the petticoat 2027-01-02; try pending.

## User story

As a designer, I give my ball gown the volume it is meant to have, by what
it is worn over, as in the workroom.

## Today

- Skirts can be gathered in tiers and flounced; a stiff net alone sinks
  against the legs under the weight of what lies on it.
- Garments are worn over one another and collide (spec 17).
- The ball gown takes about 32 ms a frame on the GPU: little is left.

## Behavior

- **Petticoat**, a template, second: a cotton yoke and 2 to 4 tiers (3) of
  gathered stiff net, a fabric of its own, under the skirt. Its fullness:
  how much longer each tier is than the one above (2.2 times).
- **Hoop skirt**, a template, first: a light cloth with 3 to 6 rings, each a steel
  bone closed on itself. Its sizes: the waist, the length and the diameter
  at the hem. A cone, its hoops evenly spaced.
- Both hang 5 cm shorter than the skirt they go under, unless a length is
  given, and clear of the floor.
- Added to a project with a skirt, it goes **under** the innermost one at
  least as wide at its hem (for a petticoat, 1.5 times the hips), over a
  narrower one, and is hidden in the 3D
  view if one wishes (spec 60).

## Commands

- `template.apply` with `hoop_skirt` (`hoops`: their `count`) and
  `petticoat` (`tiers`, `tier_ratio`).
- `hoop.add` (`sides`, all the way around; `material`, `steel` or `tape`)
  and `hoop.remove`, for a skirt one draws.

## Simulation

A trial first:

- A ring: spec 82's bone, closed, with a round shape at rest. It must sway
  in the walk without folding flat.
- A petticoat: whether gathered net at a 25 mm mesh holds a satin skirt off
  the legs, or whether the net's layers need a thickness that stands for its
  puff.
- **Gate**: the hem's diameter keeps 85 % of its value after 10 s of walk,
  no layer through another beyond a few, under 50 ms a frame with the
  circle skirt on the maintainer's machine, and as little as possible added
  on the ball gown (changed 2027-01-01: the gown alone takes 127 ms walking).

If the petticoat fails and the hoops pass, the hoops ship alone.

## Measured (2027-01-01)

GPU, 1.5 s of drape then 10 s of walk (docs/physics.md, "Hoops"):

- **Cone**: what keeps it level is how steeply it hangs. 110 cm across at the
  hem, it tipped over under the circle skirt after 6 to 8 s of walk: 80 % of its
  width on one start in four at 102 cm long, 29 to 74 % on all four at 93 cm.
  Widening on each side by 0.38 times its length (94 cm across for 93 cm
  long), its narrowest width is 97 % or more over six walks, under 98 and
  107 cm skirts. That is the hem when none is given, at most 110 cm.
- **Bell**: dropped. It held under the gown, but under the circle skirt it
  turned inside out, down to 30 % of its width.
- **Petticoat** (2027-01-02): a satin circle skirt's hem is 1 m wide on average
  over 10 s of walk, for 77 cm alone; three starts, no crossing. Tulle did
  not do (81 cm). Under the ball gown, 1.07 m for 0.90 m alone, with 50
  crossings while it is dressed, gone after a second of walk.
- **Speed**: walking, the circle skirt takes 42 ms over hoops and 49 ms over a
  petticoat; the ball gown 149 and 160 ms, for 96 ms alone. What the walk
  added to any outfit was mostly one step of the GPU solver, made five times
  faster the same day.

## Not in this spec

A volume without a garment (an unseen shape the skirt lies on); bustles, panniers (wide at the hips only), sitting down in a hoop skirt.

## Choices (maintainer, 2026-12-29)

- The real hoops, not a stand-in shape: they come first, the petticoat
  after.
- 2027-01-01: the cone alone; the speed gate on the circle skirt.

## Acceptance criteria

- The gate, on the ball gown and on the circle skirt.
- A skirt without volume drapes as before, to the bit, on the CPU.
- Refitted to another body, and in every size of a range, the hoop skirt
  keeps its hoops closed; a hoop that an edit opens is marked in Construction
  details (`closed` in `detail.list`).
- The hoop skirt's pieces are in the marker and the exports, its rings in the
  tech pack with their lengths.
