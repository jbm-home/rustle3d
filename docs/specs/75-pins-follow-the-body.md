# 75 — Pins that follow the body

Provenance: maintainer's functional brief (ROADMAP M95, 2026-12-28: pins
held to the moving skin, with a radius) and choice (2026-12-28: each pin
follows the body or not; a pin near the skin follows it by default); our
own specs 04, 22 and 74 and our solver's code; general knowledge of
linear blend skinning, as already cited in docs/physics.md.

## Status

Approved and coded 2026-12-28, the three steps; the app not yet tried by
hand. What the measurements changed is under "Measured".

## User story

As a designer, I pin a neckline to the shoulders and play the walk: the
pins move with the shoulders. A train I pinned in the air, away from the
body, stays where I put it. For a delicate strap I pin 1 cm of cloth
rather than 3.

## Before

- A pin is a point of a piece and a fixed place in the room. The cloth
  within 3 cm of it on the pattern has no mass left to
  move: it is put there before the first frame and never moves again.
- The body walks away from it: the cloth stretches, or the body goes
  through it.
- In another size, the pin stays at the base size's place.
- Spec 74 checks a pin before the drape starts, on the body as it stands.

## Behavior

### Following or fixed

- A pin has **follows the body**: yes or no.
- When it is made without saying, it follows when it is within 5 cm of
  the skin, and is fixed otherwise. `pin.list` says which.
- A pin already in a project stays fixed: an old project drapes as
  before.
- In a project without a body (spec 36), every pin is fixed; asking for
  one that follows is refused.

### How it follows

- The pin is tied to the point of the skin nearest to it: it keeps its
  distance and its direction from the skin there, and turns with it. The
  cloth it holds moves as one patch, without being stretched by it.
- The tie is found when a drape is prepared, on the body in its starting
  pose. It is not stored: the document keeps the place in the room, on
  the base size's body.
- A pin made with ⌥-click while the body moves is tied to the skin as it
  stands at that moment, and its place is stored brought back to the
  starting pose.
- **Other sizes**: our own body has the same skin points in every size,
  so a pin that follows is tied to the same point of the skin on the
  size's body, as far from it and on the same side. A pin made while
  another size is shown is brought back to the base size's body; when
  another size becomes the base, the pins go to its body. An imported
  body is the same in every size: its pins stay where they are.

### Radius

- `radius_mm`, from 5 to 100, 30 by default: how much cloth is held,
  measured on the pattern.
- At least one point of the cloth is always held, however small the
  radius, the nearest.

### With spec 74

The three refusals stay (`pin.far`, `pin.in_body`, `pin.apart`), checked
on the starting pose. While the body moves, two following pins may come
closer or move apart as the limbs do: that is not checked again.

## Commands

- `pin.add` takes `follows` (`true`, `false`; left out: chosen as above)
  and `radius_mm`.
- `pin.set { pin, follows?, radius_mm?, position? }`, new: a pin is
  changed without being removed and made again.
- `pin.list` gives both.
- Schema: two fields on the pin, absent from older files (fixed, 30 mm).

## App

- ⌥-click pins as today, with the default above.
- In the list under **Drape**, each pin has a **Follows the body** switch
  and its radius. A following pin has another icon in the list, not only
  another colour (pins are not drawn in the 3D view).

## Simulation

A held particle has no mass, so the solver never moves it. For a pin that
follows, its place is set at each substep from the skin's motion, on the
CPU and the GPU alike, and its speed is that of the skin, so that friction
and damping around it see a moving cloth, not a jump.

### Measured

A dress pinned at both shoulders, walking for 4 s
(`r3d-sim-gpu/tests/followers.rs`):

- each pin stays at its distance from its point of the skin (under
  0.01 mm off) on both solvers, while it travels 37 mm; fixed, it would be
  35 mm off;
- no cost to be seen on the GPU: the places are worked out on the CPU,
  one row per held particle and substep, and copied in by one kernel;
- at the end, no crossing in the cloth and nothing held in the body;
- one set of skin weights per pin, its four heaviest bones, left it up to
  6 mm off at the shoulders, where more bones meet: the three corners of
  the triangle are moved instead;
- where skin folds (the shoulder as the arm swings), another part of it
  may come up to 7 mm nearer to a pin than its own point is;
- welded cloth raises no question: a pinned particle is never welded.

## Steps

1. The radius and `pin.set`, without motion.
2. Pins that follow, on both solvers, headless and in the app.
3. Other sizes.

## Not in this spec

- Pins that pull in gradually: a wrong pin ruins a drape as surely
  slowly (spec 74).
- A pin on another garment, or along a line.
- Hats and neckwear (M94), which will use following pins.

## Acceptance criteria

- A project with fixed pins of 30 mm gives the same drape as before, to
  the bit, on the CPU.
- A neckline pinned at both shoulders, over the walk: each pin keeps its
  distance from its point of the skin within 2 mm, at every frame, on
  both solvers.
- A pin 40 cm from the body is fixed unless told otherwise.
- A pin made at mid-stride and drawn again at the start is at the same
  place on the skin, within 2 mm.
- In sizes 38 to 48, a following pin stays at the same place on the
  skin.
- `pin.set` round-trips apply → undo → redo; migration and golden file.

## Open question

- 5 cm as the limit for following: enough for a coat's shoulder, over a
  jacket?
