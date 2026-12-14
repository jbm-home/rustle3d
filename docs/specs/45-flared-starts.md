# 45 — Flared pieces start as cones

Provenance: the maintainer's brief (2026-12-03, ROADMAP M56: the corpus's
dresses of stacked flounces thrown up by the solver, from the first run
of M51), redefined with the maintainer once the cause was found;
I. Kåsa, "A circle fitting procedure and its error analysis", IEEE Trans.
Instrum. Meas. 25(1), 1976 (the circle fitted to an edge); M. Macklin et
al., "Unified Particle Physics for Real-Time Applications", ACM TOG
33(4), 2014 (pre-stabilisation, already used for the moving body);
general garment-making knowledge (a circle skirt and a circular flounce
are cones laid flat; a full circle skirt hangs in folds from the waist).

## Status

Done (2026-12-03, M56): the floor's pre-stabilisation (CPU and GPU), the
flare of a piece and its start on a cone, fluted past 30°. On the
corpus's 100 patterns, against the same code without M56: no dress
thrown up (2 before), 21 clean (19), 41 sliding (42), 50 with a seam
open (50); 22 patterns have flared pieces, 65 of the 78 others drape
bit for bit as before (docs/physics.md, Starting positions).

## User story

As a user, I draw a circle skirt with **Shapes → Circle skirt**, or
import a dress with circular flounces, and press Simulate: the skirt
starts around the waist and falls in folds; the flounces start under
the tier they are sewn to. Nothing is thrown off the body, nothing
starts through the hands.

## What went wrong

- Around the body, a piece started wrapped on a cylinder: its pattern
  height became the height, its horizontal distances arc lengths. A
  circular flounce (a ring sector, 3 m long and a few centimetres wide)
  hung its arc's ends as far below its middle as the arc sags: 57 cm,
  under the floor. Its width across the arc's hollow counted in the
  garment's circumference: a ring 2.4 m in radius, its side seams 4 m
  apart. A half circle skirt's sides are horizontal: its waist started
  as a smile, the side seams 15 cm open.
- The floor put cloth under it back on its surface in one substep, with
  the speed of that push: 0.5 m in 1/1800 s, about 1000 m/s. A dress
  flew up at 170 m/s, its seams still closed, 70–167 m in 4 s.

## Behavior

### The floor

Cloth under the floor when a substep begins comes up onto it without the
speed of the push (pre-stabilisation, as for the moving body). Cloth
falling onto the floor is unchanged. CPU and GPU alike.

### A flared piece

A piece wrapped around the body is **flared** when one of its edges is
an arc (an edge's samples fitted with a circle, within 1 % of its
radius), bulging down, and:

- the whole piece lies outside that circle;
- the edges on that circle cover at least 90 % of the angle the piece
  spans about its centre (a sector's waist may be a few arcs);
- the piece hangs below the centre: the middle of that angle within 15°
  of straight down;
- it spans at least 45°.

A circle skirt's waist and a flounce's sewn side are such edges. A half
bodice is a quarter of a cape about its round neckline (from the centre
front straight down to the shoulder across): it hangs from its shoulder,
not its neckline, and is left as it was (it went from 0° to 99° about
its neckline's centre). Angles are measured within half a turn of the
arc's middle, so the shoulders above a neckline's centre do not wrap
round. Of the templates only the circle skirt (2026-12-14) has flared
pieces (an A-line skirt's waist curves a few degrees): the others' drapes
do not change.

### Its start

- A flared piece is a cone laid flat: it starts on that cone, the edge's
  arc around the body at the placement height, the rest down its slant;
  lengths along the pattern are kept, both down and around.
- The flared pieces of a garment whose tops are within 5 cm of each
  other share one turn: their sweeps add up to the turn times the sine
  of the cone's half-angle (two half circles: a whole turn, a flat ring;
  a pair of flounces of 75° each: 0.42).
- A cone opens 30° at most from the vertical: wider, a full circle skirt
  laid flat at the waist cut through the hands, and its hem caught on
  one. Past 30° the cone is **fluted**: 8 even waves around it, as deep
  as the cloth's length around needs, so the skirt starts in the folds
  it falls into. Pushed out where the body is wider, as any piece.
- The placement angle goes to the piece's centre about the arc's
  centre (or to `centre_x_mm`, read on the arc); the top to the
  placement height. A flared piece does not count in the circumference
  of the garment's other pieces (its width across the hollow is not
  cloth), and below the crotch it hangs out from its top, not around the
  legs.

## Acceptance criteria

1. A sheet laid out 0.3 m under the floor is on it after one frame,
   under 2 cm high, moving under 1 m/s (CPU and GPU,
   `cloth_under_the_floor_comes_up_without_flying`).
2. A full circle skirt of two half circles (Shapes → Circle skirt) starts
   between its waist and 55 cm down a 30° slant, its side seams closed
   from 5 cm below the waist, nothing within 5 mm of the body or the
   hands; after one second its seams are closed within 5 mm
   (`a_circle_skirt_starts_fluted_around_the_waist_clear_of_the_hands`).
3. The two corpus dresses of stacked flounces drape without being thrown
   up, on the body.
4. Every template drapes as before (the template, drape and fit tests
   unchanged).

## Not in M56

- Gathered flounces (two or three times longer than the hem they are
  sewn to) start at their own length, not gathered.
- A circle skirt sewn only at its waist, without a waistband, slides
  down: its waist on the bias stretches past the hips (67 % at the side
  on cotton). That is the waist's hold (M58). The circle skirt template
  has a waistband, which holds.
