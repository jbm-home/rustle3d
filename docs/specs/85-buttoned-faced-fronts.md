# 85 — Buttoned fronts with both facings

Provenance: maintainer's functional brief (ROADMAP M102: a jacket buttoned
up, both fronts faced, drapes without a tangle, its lapels folded); the
measurements of M79 and M100 (docs/physics.md, "A folded lapel"; spec 68,
Limits); general garment-making knowledge (from the inside out: the under
front's facing, the under front, the buttonholes' facing, the buttonholes'
front).

## Status

Proposed 2026-12-29; the maintainer's choices of the same day are in. A study first: it may
end at its gate.

## User story

As a designer, I button my jacket and it closes flat, faced on both sides,
its lapels folded back above the top button.

## Today

- Each layer of a garment has its own number, and contacts keep a piece on
  its side of another for good. The right order here is facing, front,
  facing, front.
- Two things failed. One layer for each kind of piece: 184 to 224 crossings.
  The buttonholes' front given layers past the other's wherever its facing
  reaches: 156 at 1 s, then more than 10 000. The same without a fold: the
  order is at fault, not the lapel.
- So `facing.add` leaves out the buttonholes' side on a buttoned shirt, and
  a folded lapel on a buttoned front is refused.

## What to try

In this order, each on the shirt block of M100, 8 nudged starts, both
solvers:

1. **An order between pairs of pieces** instead of one number per piece:
   "A over B" is stated for each pair that overlaps, from the facings, the
   tiers and the closures. The contacts read the pair. A pair not stated is
   an ordinary contact without a side.
2. **Whole fronts apart**: one front with its facing, taken together, is a
   garment of its own over the other, the common pieces (back, sleeves)
   being joined to both. The seams that link the two groups are the risk.
3. **Dressing in two steps**: the under front and its facing drape first;
   the other front is then laid on it and buttoned, as one puts on a jacket.

The first says what is true of the garment and needs no special case: it is
the one to believe in. The others are there if it is too slow on the GPU,
where the number per piece is read in the inner loop.

## Gate

Buttoned, both fronts faced, no lapel: a median of 10 crossings at most at
5 s and none that grows over a walk; and no garment that drapes today gets
worse (corpus and templates, compared with a fresh `main`). Below that,
nothing ships and the figures go in docs/physics.md.

## Behavior, if the gate is met

- `facing.add` on a buttoned front makes both facings.
- A folded lapel is allowed above the top button; the roll line starts at
  that button.
- A lapel laid flat on a front left open no longer crosses the other front.
- No new command: refusals go away. Projects made before are not changed.

## Also looked at

On the CPU a facing sometimes comes through the front at the waist over a
walk (2 starts of 8, spec 78), without a fold too: measured again with the
pair order, as it may be the same fault.

## Not in this spec

The collar and its notch, a jacket template, double-breasted fronts (the
same order with a wider overlap: to be tried once this holds).

## Choices (maintainer, 2026-12-29)

- If only the version without a lapel passes, it ships alone.

## Acceptance criteria

- The gate, then the same with the lapels folded: open by 60° at most.
- The shirt template with both facings, in 38 and 48, and a men's one.
- Garments without a facing drape as before, to the bit, on the CPU.
