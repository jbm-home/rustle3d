# 75 — Pins that follow the body

Provenance: maintainer's functional brief (ROADMAP M95, 2026-12-28: pins
held to the moving skin, with a radius) and choice (2026-12-28: each pin
follows the body or not; a pin near the skin follows it by default); our
own specs 04, 22 and 74 and our solver's code; general knowledge of
linear blend skinning, as already cited in docs/physics.md.

## Status

Proposed 2026-12-28. To be reviewed and measured before any code, as
spec 74 was.

## User story

As a designer, I pin a neckline to the shoulders and play the walk: the
pins move with the shoulders. A train I pinned in the air, away from the
body, stays where I put it. For a delicate strap I pin 1 cm of cloth
rather than 3.

## Today

- A pin is a point of a piece and a fixed place in the room. The cloth
  within 3 cm of it on the pattern (`PIN_RADIUS_M`) has no mass left to
  move: it is put there before the first frame and never moves again.
- The body walks away from it: the cloth stretches, or the body goes
  through it.
- In another size, the pin stays at the base size's place.
- Spec 74 checks a pin before the drape starts, on the body as it stands.

## Behavior

### Following or fixed

- A pin has **follows the body**: yes or no.
- When it is made without saying, it follows when it is within 5 cm of
  the skin, and is fixed otherwise. The result says which.
- A pin already in a project stays fixed: an old project drapes as
  before.
- In a project without a body (spec 36), every pin is fixed; asking for
  one that follows is refused.

### How it follows

- The pin is tied to the point of the skin nearest to it: it keeps its
  distance and its direction from the skin there, and turns with it. The
  cloth it holds moves as one patch, without being stretched by it.
- The tie is found when a drape is prepared, on the body in its starting
  pose. It is not stored: the document keeps the place in the room, as
  today.
- A pin made with ⌥-click while the body moves is tied to the skin as it
  stands at that moment, and its place is stored brought back to the
  starting pose.
- **Other sizes**: our own body has the same skin points in every size,
  so a pin that follows is tied to the same point of the skin on the
  size's body. An imported body has no such match: its pins stay at their
  place in the room.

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
- `pin.list` gives both, and the part of the body followed in words
  ("left shoulder").
- Schema: two fields on the pin, absent from older files (fixed, 30 mm).

## App

- ⌥-click pins as today, with the default above.
- In the list under **Drape**, each pin has a **Follows the body** switch
  and its radius. A following pin is drawn in another shape in the 3D
  view, not only another colour.

## Simulation

A held particle has no mass, so the solver never moves it. For a pin that
follows, its place is set at each substep from the skin's motion, on the
CPU and the GPU alike, and its speed is that of the skin, so that friction
and damping around it see a moving cloth, not a jump.

To measure first, on a neckline pinned at both shoulders, walking:

- the cost per frame on the GPU, the positions being computed there;
- whether the cloth between two pins stays clear of itself;
- what a pin does on cloth welded to another piece: `layers.rs` takes a
  welded group as held when one of its points is.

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
- A neckline pinned at both shoulders, over the walk: each pin stays
  within 2 mm of its place from the skin, at every frame, on both
  solvers.
- A pin 40 cm from the body is fixed unless told otherwise.
- A pin made at mid-stride and drawn again at the start is at the same
  place on the skin, within 2 mm.
- In sizes 38 to 48, a following pin stays at the same place on the
  skin.
- `pin.set` round-trips apply → undo → redo; migration and golden file.

## Open question

- 5 cm as the limit for following: enough for a coat's shoulder, over a
  jacket?
