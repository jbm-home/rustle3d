# 69 — Flounces, straps and bias bindings, made from their edge

Provenance: maintainer's functional brief (ROADMAP M87, 2026-11-26: a
flounce, a strap or a binding is made from the edge it goes on, already
sewn and placed; tiered skirts) and choices (2026-12-21: a bias binding
is a finish of the edge, not a piece; it follows a contour over several
pieces, in its own cloth, shows in 3D, photos and exports, may be a
little shorter than the edge, and its strip is in the tech pack and the
marker; what leaves the edge needs a real piece. 2026-12-22: straight
and circular flounces; a strap between a front and a back edge, its
length measured on the body; tiers as flounces on flounces plus a
template option; a binding stiffens its edge a little, double fold
12 mm by default. After a critical review of this spec, 2026-12-22: a
strap is placed by a point and a width, made in pairs; a binding
shorter than its edge pulls it in; a binding is cut in its piece's
cloth by default; a flounce and a strap can be set again after they are
made); general garment-making knowledge (a straight flounce
is a strip gathered about 1.5 to 2 times; a circular flounce is a ring
whose inner edge is the length of the edge it goes on, so it flares
without gathers; a tiered skirt is tiers each gathered onto the one
above; a strap is a strip sewn at the front and at the back of a
bodice, over the shoulder; bias binding is cut at 45° to the grain so
it follows curves, a double fold one cut four times its finished
width, a single fold one twice its width plus two turnings; a binding a
little shorter than a neckline makes it lie flat).

## Status

Approved by the maintainer, 2026-12-22; revised the same day after a
critical review (straps, circular flare, where a flounce goes, setting
again, bindings).

Step 1 done (2026-12-22): `flounce.add`, `flounce.set`, `flounce.get`;
the action bar's **Flounce** and the flounce card of the right panel.
Step 2 done (2026-12-22): `template.apply` takes `tiers` and `tier_ratio`
(the garment remembers the top's length as its `length_cm`, so it keeps
it drafted again or graded, as its flounces keep theirs); the
library asks for them. Step 3 done (2026-12-22): `strap.add`,
`strap.set`, `strap.get`, the straps' start, the action bar's **Strap**,
the strap card and the tech pack's Straps table. Step 4 done
(2026-12-22): bias bindings, schema v45, in the document, the drape, the
board, 3D, exports, tech pack, marker and app.

## User story

As a beginner, I pick a dress's hem and add a flounce, pick the top of a
bustier and add straps, pick a T-shirt's neckline and bind it in a
contrast cloth. Each one comes already cut, sewn and in place. I don't
draw a strip, measure it or sew it myself.

## What is made

| | What it is | In the document |
|---|---|---|
| Flounce | a real piece, sewn to the edge | a piece and a seam, nothing new |
| Strap | a real piece, sewn at both ends | a piece and two seams, nothing new |
| Bias binding | a finish of the edge | a new detail on the garment (schema v45) |

Once made, a flounce or a strap is an ordinary piece: the user may
reshape it, cut it, resew it or remove it like any other. Nothing is
stored about how it was made: `flounce.set` and `strap.set` recognise
one from its outline and its seams, as long as they are still a
flounce's or a strap's (below). The pieces get the names "Flounce" and "Strap", with a number when
there are several ("Flounce 2"), the way templates name their pieces.

## Flounces

- **From a side**: a side as a seam takes it (spec 02): an edge, a
  stretch of one, consecutive outline edges, or an internal line.
  Several sides picked at once, in any order (a hem across the front
  and the back), make one flounce each. Flounces made together are sewn
  to each other where their sides meet at a seam (the side seams), so
  the flounce goes round without a gap; a side whose ends meet each
  other (a one-piece sleeve's hem) makes a tube.
- **Straight**: a rectangle `ratio` times as long as the side (default
  1.5, from 1 to 3) and `depth_mm` high, sewn with a gathered seam (spec
  02). At ratio 1 the seam is plain.
- **Circular**: a ring sector whose inner arc is as long as the side,
  `depth_mm` wide. `sweep_deg` (90 to 360, default 360) is the angle of
  the whole flounce, all the sides given together: each side's ring
  turns its share, in proportion to its length (a front and a back hem:
  about 180° each, one piece each). The wider, the more it flares; the
  app calls it **Flare**. A ring of more than 180° is cut in two halves
  sewn end to end, as a full circle skirt is. A plain seam, no gathers.
- **Depth**: 150 mm by default, at most a third of the sides' length
  (a cuff's flounce is not as deep as a skirt's); over the cloth, 50 mm.
  From 20 to 1000 mm.
- **Where it goes** (`goes`: `auto`, the default, `hang` or `over`):
  - `hang`: from the edge, with the main cloth, as the next row of the
    garment;
  - `over`: lying over the cloth it is sewn to (spec 68), in the same
    seam when the edge is sewn already (spec 68, step 2).
  - `auto` hangs it from a free edge facing down on the board (a hem, a
    sleeve's hem); anywhere else it goes over: a neckline, an internal
    line, an edge already sewn. Given an edge facing down that is sewn
    already (a bodice's waist), it goes on the piece below (the
    skirt's waist), over which it hangs: a peplum. `panel.get` says
    which it chose ("over Skirt", spec 68).
  - A straight flounce on a round neckline stands up round the neck
    unless it is very full, as a stand collar does: its free edge is
    shorter than the cloth it would lie on. A circular one lies flat,
    as a cape. The app's dialog says so when the edge is not a hem.
- **Its cloth**: the piece's own by default; any of the garment's
  cloths (spec 65) can be chosen.
- **On the board**: next to its side, its sewn edge along it, outside
  the piece, clear of the others (a hanging one laid level).
- **Tiers**: a flounce added to a flounce's free edge is the next tier.
  Nothing more is needed for a tiered skirt drawn by the user.
- **Set again**: `flounce.set { panels, depth_mm?, ratio?, sweep_deg? }`
  reshapes flounces in place: the same pieces, edges and seams, so what
  is sewn to them (the next tier) stays sewn; a straight one keeps its
  middle. The pieces given are the flounces made together; a circular
  one's `sweep_deg` is shared as in `flounce.add`. A piece is a flounce
  while its outline is still one: a rectangle, or a ring sector (two
  straight ends, two arcs about one centre); its sewn edge is a ring's
  inner arc, or a rectangle's long edge sewn to a side no longer than
  it. Otherwise it is refused, in plain words: it is an ordinary piece
  now. A straight flounce does not become circular: remove it and add
  the other.

## Tiered skirts in the templates

The straight skirt and the A-line skirt take `tiers` (1 to 4; default
1, no tiers) and `tier_ratio` (default 1.5). With two tiers or more, the
skirt is cut at its length divided by the number of tiers (for a skirt
too short for its tiers to clear the hips, the template keeps its top
down to 5 cm under the hips and shares the rest); each tier under it is a straight flounce of the edge
above, at `tier_ratio`, the same height. The template makes them with
the flounce command, so they are ordinary flounces afterwards. The
circle skirt takes no tiers in this version.

## Straps

- **From two points**: one on a front edge, one on a back edge
  (`front: {edge, at_mm}`, `back: {edge, at_mm}`). A strap is a piece
  sewn at both ends, centred on each point, `width_mm` wide (3 to 100,
  default 10) at the front and `back_width_mm` at the back (default the
  same). A stretch that would pass the end of its edge slides back
  along it, or runs over the corner onto the next edge (a sweetheart's
  peak); refused only when the outline is shorter than the width. An
  agent may give the exact stretch instead (a side as `seam.add` takes
  it); the width is then the stretch's.
- **In pairs**: `mirrored` (default: true when the piece is symmetric or
  has a mirror copy, spec 01) makes the second strap at the mirrored
  points, in the same step.
- **Its length** is measured on the body unless given (`length_mm`):
  a tape laid taut over the body, in the plane through the two points
  that leans least from the vertical, from the front point to the back
  one (as spec 24 lays a tape round the body). The points are always
  taken where the garment starts on the body, never from a drape: a
  bustier draped without straps has slipped down.
- **Its cloth**: as a flounce's.
- **The strip**: a strap is sewn as a tube and turned; the tech pack
  gives its cut width (twice the width plus two 6 mm allowances) and
  length.
- **Simulated**: a strap is meshed at least two cells across, however
  narrow (a 6 mm spaghetti strap). Its ends are sewn front to front,
  so it starts untwisted.
- **On the board**: beside the front piece, near its point.
- **Set again**: `strap.set { panels, width_mm?, back_width_mm?,
  length_mm?, on_body? }` (`on_body`, instead of a length: measured
  again as above, for a strap drawn by hand or a neckline moved) reshapes a strap in place and moves its seams' stretches
  about their middles. A piece is a strap while it is a four-sided
  piece sewn at its two short ends, and nowhere else.
- Ties, a halter round the neck, a strap with a free end: not this
  version (they leave the edge, so they are drawn as real pieces).

## Bias bindings

- **A contour**: one or more sides in order around the garment, each
  one's end meeting the next one's start at a seam (a neckline across
  the front and the back, an armhole, a hem). It may close on itself.
  Its sides must be free edges: a sewn edge is refused (binding a seam
  allowance is something else). In the app, one edge picked is enough:
  the binding follows the free outline from it across the seams, as
  far as the outline stays free (a whole neckline, a whole armhole).
- **Its values**: the cloth (default: the piece's own; any of the
  garment's cloths, spec 65, or a new one made in the same step, its
  kind and colour given); the finished width (`width_mm`, 3 to 40, default 12);
  the fold (`double`, the default, or `single`); `length_pct`, its
  length over the contour's (90 to 100, default 100).
- **The strip**: cut at 45° to the grain, as long as the contour times
  `length_pct`, plus 20 mm to finish its ends (none when the contour
  closes; a 45° join instead), rounded up to the centimetre. Unfolded
  width: four times the finished width for a double fold (12 mm: cut
  48 mm), twice the width plus two 6 mm turnings for a single fold.
- **Drape**: the cloth within the finished width of the edge bends 1.5
  times harder (as under topstitching, spec 31; with topstitching on
  the same band, the stiffer of the two, not both) and carries the
  strip's weight (its area times its cloth's weight, spread over that
  band). The band's inner border is a mesh line, so the change is
  crisp (narrower than 0.4 of the mesh spacing, the triangles along the
  edge stand for the band). A binding shorter than its edge pulls it in: a tie along the
  edge at the strip's length, which stretches little (a bias strip
  gives a little, an elastic much more), so a neckline bound at 95 %
  is held shorter.
- **Seam allowance**: a bound edge has none: exports and the marker
  draw the piece's allowance at 0 along it.
- **3D view, photos, 3D exports**: a band of the binding's cloth over
  the edge, wrapped round it: the finished width on each face for a
  double fold; for a single fold, on the inside only, the outside
  showing a row of stitches.
  It is its own material in OBJ, glTF, USD and FBX, named after its
  cloth.
- **Board**: a band of the cloth's colour along the edge, inside the
  outline, the finished width wide.
- **Tech pack**: a Bindings table (garment, the pieces it runs along,
  finished width, fold, strip length, unfolded width, cloth); the bill
  of materials adds the strips' area to their cloth's.
- **Marker**: each strip is placed at 45° to the grain with the pieces
  in its cloth. A strip longer than fits on the bias in the fabric's
  width is cut in lengths, each join adding the strip's width, and the
  marker lists the joins.

## Commands

- `flounce.add { sides, kind: straight | circular, depth_mm?, ratio?,
  sweep_deg?, goes?, cloth? }`: makes the pieces, sews them, places
  them; one undo step. Returns the new pieces and seams. `flounce.set`
  as above.
- `strap.add { front: { edge, at_mm } | { side }, back, width_mm?, back_width_mm?, length_mm?,
  mirrored?, cloth? }`: the same for a strap or a pair. Returns the
  pieces and their seams; `strap.get` gives the length used and the
  pair. `strap.set` as above.
- `binding.add { sides, follow?, cloth?, width_mm?, fold?, length_pct? }`,
  `binding.set`, `binding.remove`; `binding.list` gives each one with
  its strip (length, unfolded width) in words and numbers.
- `template.apply` (and the library's dialog) takes `tiers` and
  `tier_ratio` for the two skirts.

Refused, each with a reason in plain words: a side with a zipper on it;
a strap with both points on the same edge, or on another garment; a
binding on a sewn side, on sides that do not follow each other, or over
a stretch already bound; `flounce.set` or `strap.set` on a piece that
is no longer one; any value outside its range. A second flounce on a
side already flounced goes over the first (a double flounce, spec 68).

Removing a piece removes the bindings on its edges as it removes their
seams; a binding over several pieces keeps the rest of its contour.
Cutting a bound edge cuts the binding with it; a binding cannot be
added together with an elastic on the same stretch, nor a seam or an
elastic on a bound one (refused).

## App

- An edge picked (or several, with ⌘): the action bar offers
  **Flounce** and **Binding**. Each opens a small dialog with its
  values filled in (gathered or circular, depth, fullness or flare;
  cloth, width, fold, length), and an Add button. The flounce dialog
  opens with the last kind, fullness and flare used, and the depth
  `flounce.add` would give these edges.
- A flounce or a strap picked: the right panel has its values, set
  again in place (`flounce.set`, `strap.set`), for all the flounces made
  with it (`flounce.get` finds them: sewn to each other end to end).
- An edge picked offers **Strap**: the point clicked on it is the
  front's; the bar then asks for a point on the back edge, as the Sew
  tool asks for side B; Esc cancels. The pair appears at 10 mm, its
  width in the right panel.
- A piece with a binding has its values and Remove in the right panel's
  Details tab. There and in the dialog, **New fabric** makes a contrast
  cloth for it; the tab has that cloth's settings under the choice.
- The library's dialog for a straight or A-line skirt has **Tiers**
  (1 to 4) and **Fullness** (shown once there are two tiers or more).

## Start of the drape

No new hint is stored: the pieces start from their seams, so a flounce
or a strap drawn by hand starts the same way.

- A hanging flounce is placed as the next row of the garment: its top
  at the height of the edge it hangs from, its middle where that
  edge's is, around the body or the limb; flared ones start on their
  cone (specs 45, 46). Checked on skirts, sleeves and necklines
  (2026-12-22): no rule was needed. A gathered one starts in folds, as
  far round as the edge it hangs from (2026-12-22, after a trial agreed
  by the maintainer: as wide as it is cut, it pulled the waist down, 11 cm
  on three tiers of 2; docs/physics.md, Starting positions).
- A flounce over the cloth starts as spec 68 says for pieces over.
- A piece sewn at its two opposite ends to two pieces, and nowhere
  else, starts along the taut tape between the two seams, 3 mm off the
  body: a strap lies on the shoulder from the start.

## Limits of this version

- In a size range, a flounce or a strap keeps its shape in every size
  (it is not a template piece); `flounce.set` sets it again.
- A flounce's own hem is not drawn: its outline is its finished size.
- No circular tiers, no circle skirt with tiers, no spiral flounce.
- No ties, halters or straps with a free end (real pieces drawn by
  hand).
- DXF-AAMA exports the flounces and straps as pieces; a binding's strip
  is not a piece there, only in the tech pack and the marker.

## Steps

1. Flounces, straight and circular, from one or several sides.
2. Tiered skirts in the templates.
3. Straps.
4. Bias bindings (schema v45): document, drape, board, 3D, exports,
   tech pack, marker.

## Acceptance

Measured on the CPU and the GPU, after 4 s of draping, on the women's M
body.

- A straight skirt's hem with a straight flounce (1.5, 15 cm), front
  and back: one flounce per piece, sewn at the side seams; its seams
  closed (< 5 mm), no cloth through itself at rest (as M73's aims), no
  point faster than 1 m/s after the first second.
- The same with a circular flounce (360° round): one piece per hem,
  started on its cone; no point higher than the skirt's waist at any
  time.
- A peplum: a straight flounce given on a waist seam lies over the
  piece below, at most 5 crossings per pair (spec 68's measure).
- `flounce.set` on that flounce, depth 10 cm, fullness 2: the same
  piece and seam ids; apply, undo, redo.
- A straight skirt with three tiers: each tier 1.5 times the one above;
  it drapes closed and comes to rest (under 0.3 m/s at 4 s), a frame
  costing no more per particle than the same skirt without tiers but as
  long (its tiers have more cloth: 2026-12-22, 60 cm, CPU: 2380 against
  1425 particles, 36.8 against 26.3 ms a frame, 15.5 against 18.4 µs a
  particle).
- A strapless tube dress, 14 cm looser than the bust, with a pair of
  10 mm straps 8 cm off the middle (the sweetheart dress of M88 has
  shoulder seams, so it stays up by itself): each strap as long as a
  taut tape over the shoulder between the two points, brought onto the
  body at their height; the dress's top edge drops less than 10 mm over
  the drape at the strap (2026-12-22: 7.5 mm on the CPU, against 67 cm
  without straps); over the shoulder, each strap within 12 mm of the
  body and not twisted. The same with 6 mm straps, which stretch a
  little more: less than 12 mm (10.6 mm).
- A T-shirt's neckline bound in one binding over the front and the
  back, in a contrast cloth: the band's triangles in the 3D view, a
  photo and the glTF export carry that cloth's material; the tech pack
  gives its strip (the contour rounded up to the centimetre, cut 48 mm,
  at 45°); the marker places it at 45°; at 95 %, the neckline
  is held under 0.985 of its contour, against over 1 at 100 %
  (2026-12-22: 0.974 and 1.045 on the CPU. The first criterion, closer
  to the body at the centre front, tells nothing: the neckline lies on
  the body, 4 to 5 mm off, bound or not).
- Projects without these drape bit for bit as before.
- Each command: apply, undo, redo; a golden file for v45.
