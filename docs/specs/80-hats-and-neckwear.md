# 80 — Hats and neckwear

Provenance: maintainer's functional brief (ROADMAP M94, from the test
report of 2026-12-24: a choker and a beret made by an agent over MCP); our
own specs 03, 22, 52 and 75, our drape's code and measurements made on it
for this spec (2026-12-29); general garment- and hat-making knowledge (a
beret and a bucket hat cut in gores, a band at the head's girth, worn
from the forehead to the nape).

## Status

Proposed and coded 2026-12-29 (schema v51), at the maintainer's request
before his review. To be tried in the app.

## User story

As a designer, I add a **choker** and a **beret** to an outfit. The choker
closes around the neck; the beret sits on the hair, a little tilted, and
both stay there while the avatar walks.

## Before

A piece could go around the body, an arm or a leg. Around the body, the
starting surface is measured from the body's vertical axis:

- The neck and the head are in front of that axis, and the shoulders are
  within 2 cm of a choker's height. A 35 cm band in one piece, sewn to
  itself, started 18 to 29 cm open at its ends unless it was placed just
  right.
- The seam then closed in one frame, straight across, **without going
  round the neck**. Measured in the agent's dress on ten placements (top
  at 144 to 150 cm, opening in front or behind, 330 to 370 mm, 2 or 4 cm
  high): three bands ended on the floor, one at the bust.
- The agent's 159 crossings of a band sewn to itself were not seen again:
  its saved projects hold the two-piece band it made instead. The start
  above is the fault found.
- Its beret was held by 15 pins placed by hand: the avatar's hair is
  drawn, the cloth does not touch it.

## Behavior

### Around the neck, around the head

- A piece can be placed around the **neck** or the **head**, each with its
  own axis: the neck's follows the neck, which leans forward; the head's
  leans back, as a hat is worn, higher on the forehead than on the nape.
- The pieces placed around it at the same height form a ring. It starts as
  wide as they are together, never closer than 2 mm to the skin (or the
  hair), so its seams start closed whenever it is long enough to go round.
- `top_cm` is the height of the piece's top on that axis. `angle_deg` runs
  along the ring: 0 in front, 180 behind.
- A piece that does not go half round (a pendant) starts `offset_mm` from
  the skin.
- Pieces that narrow towards the top (gores) start as a dome.

### The hair holds a hat

- When a piece is placed around the head, it **presses the hair**: above
  the hat's line each lock is drawn closer to the skull, the thicker the
  more, down to 16 mm at most on an adult. The 3D view, the photos and the
  exports show the hair so.
- The cloth meets a smooth surface just over that pressed hair, instead of
  the bare skull. Locks that stand out are not followed one by one.
- Without a piece around the head nothing changes: hoods and collars drape
  as before.

### Templates

- **Choker**: one band, closed behind.
- **Beret**: eight gores and a band, in wool, the band stiffened.
- **Bucket hat**: eight gores with their brim, in denim, stiffened.
- Their size is the avatar's neck, or its head with its hair;
  `girth_cm` can be given instead.

## Not in this spec

- Hats made of felt blocks, visors, wired brims; ties and scarves (a knot).
- A necklace over a high collar.

## Acceptance criteria

- The ten bands above, placed around the neck, start with their ends
  under 1 cm apart when they are long enough, and are still around the
  neck after 5 s, on both solvers.
- Every garment that has no piece around the neck or the head drapes as
  before, to the bit, on the CPU.
- A beret without a pin is on the head after 5 s and after a walk, on a
  bare head and on several hairstyles, without a crossing.

## As coded

- `Around::Neck` and `Around::Head` (schema v51, nothing to migrate).
  `drape/ring.rs` holds the axes and the ring; `r3d-avatar`'s `hat.rs` the
  pressed hair, one measure of the head for what is drawn and what the
  cloth meets.
- Around the neck and the head the mesh is twice finer (12.5 mm): at 25 mm
  a beret's rim was a polygon.
- Eight gores rather than six: down the sides of a gore the cloth is longer
  than down its middle, by 13 % on a sixth of a disc, and six seams stood
  out as the corners of a hexagon.
- The body under a hat is kept with the avatar's form: its distance field
  takes about 2.8 s in a debug build, once per hairstyle.

Measured 2026-12-29:

- The ten bands start with their ends together (6 mm at most, 18 to 29 cm
  before), and all ten are around the neck after 5 s, on both solvers.
- The choker, the beret and the bucket hat, without a pin: no crossing,
  nothing fallen, on a bare head and several hairstyles, at rest and over a
  walk; also on a man, a 4-year-old and an imported body.

## Known limits

- A few locks that stick out sideways (`bob_cut`) come through the
  brim of the bucket hat.
- A hat hidden in the 3D view (its garment's eye) still presses the hair.
- On an imported body no hair is drawn: a hat sits on the skull.
