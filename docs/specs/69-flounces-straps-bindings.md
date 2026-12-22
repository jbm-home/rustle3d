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
12 mm by default); general garment-making knowledge (a straight flounce
is a strip gathered about 1.5 to 2 times; a circular flounce is a ring
whose inner edge is the length of the edge it goes on, so it flares
without gathers; a tiered skirt is tiers each gathered onto the one
above; a strap is a strip sewn at the front and at the back of a
bodice, over the shoulder; bias binding is cut at 45° to the grain so
it follows curves, a double fold one cut four times its finished
width, a single fold one twice its width plus two turnings; a binding a
little shorter than a neckline makes it lie flat).

## Status

Approved by the maintainer, 2026-12-22.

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
reshape it, cut it, resew it or remove it like any other. Nothing
remembers how it was made, so nothing goes out of step after an edit.
The pieces get the names "Flounce" and "Strap", with a number when
there are several ("Flounce 2"), the way templates name their pieces.

## Flounces

- **From a side**: a side as a seam takes it (spec 02): an edge, a
  stretch of one, consecutive outline edges, or an internal line.
  Several sides picked at once (a hem across the front and the back)
  make one flounce each. Flounces made together are sewn to each other
  where their edges meet a seam (the side seams), so the flounce goes
  round without a gap.
- **Straight**: a rectangle `ratio` times as long as the side (default
  1.5, from 1 to 3) and `depth_mm` high (default 150), sewn with a
  gathered seam (spec 02). At ratio 1 the seam is plain.
- **Circular**: a ring sector whose inner arc is as long as the side,
  `depth_mm` wide, turning `sweep_deg` (default 360, from 90 to 360):
  the wider the sweep, the more it flares. A plain seam, no gathers.
- **Where it goes**: on a free edge (a hem, a sleeve's hem, a neckline)
  it hangs from it, with the main cloth. On an edge already sewn (a
  waist seam: a peplum) or on an internal line it goes **over** the
  cloth it is sewn to, in the same seam (spec 68, step 2).
- **Its cloth**: the piece's own by default; any of the garment's
  cloths (spec 65) can be chosen.
- **On the board**: next to its side, its sewn edge along it, outside
  the piece, clear of the others.
- **Tiers**: a flounce added to a flounce's free edge is the next tier.
  Nothing more is needed for a tiered skirt drawn by the user.

## Tiered skirts in the templates

The straight skirt and the A-line skirt take `tiers` (1 to 4; default
1, no tiers) and `tier_ratio` (default 1.5). With two tiers or more, the
skirt is cut at its length divided by the number of tiers, below the
hips at least; each tier under it is a straight flounce of the edge
above, at `tier_ratio`, the same height. The template makes them with
the flounce command, so they are ordinary flounces afterwards. The
circle skirt takes no tiers in this version.

## Straps

- **From two sides**: one at the front (the top of a bustier, at one
  side), one at the back. A strap is a piece sewn to both, its ends as
  wide as each side (a trapezoid when they differ). The user picks a
  stretch of an edge by dragging along it (spec 02) to choose the
  width.
- **Its length** is measured on the body unless given (`length_mm`):
  the length of a tape laid taut over the body from the middle of the
  front side to the middle of the back side, in the plane through both
  that leans least from the vertical (the taut tape of spec 24). The
  two points come from the drape when there is one, otherwise from the
  garment's start on the body. The user can change the length
  afterwards like any piece's (`edge.set_length`, spec 01).
- **Its cloth**: as a flounce's.
- **On the board**: beside the front piece, near its side.
- Ties, a halter round the neck, a strap with a free end: not this
  version (they leave the edge, so they are drawn as real pieces).

## Bias bindings

- **A contour**: one or more sides in order around the garment, each
  one's end meeting the next one's start at a seam (a neckline across
  the front and the back, an armhole, a hem). It may close on itself.
  Its sides must be free edges: a sewn edge is refused (binding a seam
  allowance is something else).
- **Its values**: the cloth (the main one or a contrast one, spec 65;
  default: the first contrast cloth if there is one, otherwise the
  main one); the finished width (`width_mm`, 3 to 40, default 12);
  the fold (`double`, the default, or `single`); `length_pct`, its
  length over the contour's (90 to 100, default 100).
- **The strip**: cut at 45° to the grain, as long as the contour times
  `length_pct`, plus 20 mm to finish its ends (none when the contour
  closes; a 45° join instead), rounded up to the centimetre. Unfolded
  width: four times the finished width for a double fold (12 mm: cut
  48 mm), twice the width plus two 6 mm turnings for a single fold.
- **Drape**: the cloth within the finished width of the edge bends 1.5
  times harder (as under topstitching, spec 31) and carries the
  strip's weight (its area times its cloth's weight, spread over that
  band). The band's inner border is a mesh line, so the change is
  crisp. A binding shorter than its edge changes only the strip's
  length in this version (see Limits).
- **3D view, photos, 3D exports**: a band of the binding's cloth over
  the edge, the finished width on each face, wrapped round the edge.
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
  sweep_deg?, cloth? }`: makes the pieces, sews them, places them; one
  undo step. Returns the new pieces and seams.
- `strap.add { front, back, length_mm?, cloth? }`: the same for one
  strap. Returns the piece, its two seams and the length used.
- `binding.add { sides, cloth?, width_mm?, fold?, length_pct? }`,
  `binding.set`, `binding.remove`; `binding.list` gives each one with
  its strip (length, unfolded width) in words and numbers.
- `template.apply` (and the library's dialog) takes `tiers` and
  `tier_ratio` for the two skirts.

Refused, each with a reason in plain words: a side with a zipper on it;
a flounce on a side already flounced; a strap with both sides on the
same edge, or on another garment; a binding on a sewn side, on sides
that do not follow each other, or over a stretch already bound; any
value outside its range.

Removing a piece removes the bindings on its edges as it removes their
seams. Cutting a bound edge cuts the binding with it.

## App

- An edge picked (or several, with ⌘): the action bar offers
  **Flounce** and **Binding**. Each opens a small dialog with its
  values filled in (straight or circular, depth, fullness; cloth,
  width, fold, length), and an Add button.
- An edge picked offers **Strap**: the bar then asks for the back edge,
  as the Sew tool asks for side B; Esc cancels.
- A picked binding (on the board or in the edge's card) has its values
  in the right panel, and Remove.
- The library's dialog for a straight or A-line skirt has **Tiers**
  (1 to 4) and **Fullness** (shown once there are two tiers or more).

## Start of the drape

No new hint is stored: the pieces start from their seams, so a flounce
or a strap drawn by hand starts the same way.

- A flounce on a free edge starts as the next tier below it, flared
  pieces on their cone (specs 45, 46). These rules are checked on the
  new pieces first; one is added only where a flounce starts wrong.
- A flounce over the cloth starts as spec 68 says for pieces over.
- A piece sewn at its two opposite ends to two pieces, and nowhere
  else, starts along the taut tape between the two seams, 3 mm off the
  body: a strap lies on the shoulder from the start.

## Limits of this version

- A binding shorter than its edge does not pull the edge in on the
  cloth; only its strip is shorter. To be decided after the first
  tries (an inelastic tie along the edge, as the elastic's but
  stiffer).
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

- A straight skirt's hem with a straight flounce (1.5, 15 cm), front
  and back: one flounce per piece, sewn at the side seams; it drapes on
  the CPU and the GPU with its seams closed (< 5 mm), no cloth through
  itself at rest (as M73's aims).
- The same with a circular flounce (360°): it starts fluted and drapes
  without being thrown up.
- A peplum: a straight flounce in a dress's waist seam lies over the
  skirt, at most 5 crossings per pair (spec 68's measure).
- A straight skirt with three tiers: each tier 1.5 times the one above;
  it drapes closed, its frame time noted.
- The sweetheart dress (M88) with two straps: each strap's length is
  within 1 cm of `fit.length`'s tape between the two points; the dress
  stays up with them and the straps lie on the shoulders.
- A T-shirt's neckline bound in one binding over the front and the
  back, in a contrast cloth: it shows in the 3D view, a photo and the
  glTF export in that cloth's colour; the tech pack gives its strip
  (the contour rounded up to the centimetre, cut 48 mm, at 45°); the
  marker places it at 45°.
- Projects without these drape bit for bit as before.
- Each command: apply, undo, redo; a golden file for v45.
