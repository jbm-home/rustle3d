# 86 — Grade rule tables (`.rul`)

Provenance: maintainer's functional brief (ROADMAP M80: a graded shirt goes
out as a DXF and its `.rul`, and comes back with the same sizes); the open
standards AAMA-292 and ASTM D6673 for sewn products' pattern data, whose
rule table is a text file beside the DXF, as described in public by "ePattern
ASTM Standard" (DH Patterns and Fit, 2011–2012), whose description of the
layout was used and not its sample table; our own specs 07, 18 and 72. No
other program's documentation is used, nor a copy of the standard itself.

## Status

Done 2026-12-31. The gate (a public description of the layout good enough to
write from) was met by the document named above. Tried in the app by
2027-01-01. Not tried with any maker's
software: we have none, nor files from one.

## User story

As a designer, I send my graded shirt to a maker whose software reads a DXF
with its rule table, and I open one I am sent with all its sizes.

## Behavior

### Export

- A choice in the DXF export: **Every size drawn** (as today) or **Base size
  and rule table**. The second writes `shirt.dxf` and `shirt.rul`.
- The DXF holds the base size; each graded point refers to its rule by
  number. Points that move alike share a rule.
- The table holds the sizes' names, the base size, the units, and for each
  rule its shift per size. Shifts are written from one size to the next or
  from the base size, as the standard says.
- A curve's handles have no rule in the standard: the curve is written as
  points, each with its own rule, so that it is right in every size.

### Import

- With a DXF that has a `.rul` of the same name beside it, the sizes are
  read. In the app the file may also be picked.
- The table's sizes become the project's size range, its base size the base.
- A rule missing, a table for other pieces, a size range already in the
  project: imported in one size, with a message that names what is wrong.
- Lines come in as today; a curve graded point by point is fitted once, with
  the same number of handles in every size.

## Commands

- `export.dxf` gets `grading: nest | rules`; `import.pattern` gets
  `rules`, the table's path.
- Nothing changes in the schema.

## As coded

- **Table** (`r3d_io::rul`): `NAME: value` lines (author, date and time,
  units, table name, number of sizes, size list from the smallest to the
  largest, sample size), then per rule `RULE: DELTA n` and one x, y per size,
  measured **from the sample size**; `END`. Written in millimetres with two
  decimals; read in millimetres or inches, with any separator. Size names
  are separated by spaces there, so a space in ours is written `_`.
- **DXF** (`r3d_io::dxf`): each point of the outlines, notches, holes and
  internal lines has a text `# n` at its place, on its point's layer (2 turn,
  3 curve, 4 notch); a line on layer 5 gives the rules' X axis; texts name
  the sample size and the table. Where the description leaves the texts'
  layer open, any layer is accepted when reading.
- **Lines** keep the same points in every size, so that each one has its
  rule. When a size's cutting line has another number of points (a corner
  that disappears), the base size's points move as the nearest place of the
  sewing line.
- **Reading**: rules are turned with the piece's reference line, then with
  its block where it is inserted, turned over included. A point without a
  rule moves in proportion between its neighbours that have one.
- **Curves**: one cubic between two turn points when it passes within
  0.05 mm of them, else several; the handles' shifts are the least-squares
  ones for each size's points, and a piece is split where that is further
  than 0.03 mm.
- **Bodies**: a table has no measurements, so the imported sizes all have the
  base's body until the user gives theirs.
- `import.pattern` answers `sizes` and `ungraded` (pieces no rule moves), or
  `rules_left_out`, why the pattern came in one size. The command
  `pattern.import` takes `sizes` and each piece's `grade`; one undo step.
- Measured, sizes 36 to 48 there and back, the largest distance in any size:
  shirt 0.08 mm, trousers and A-line skirt under 0.01 mm. The skirt and
  the trousers come back with as many edges as they had, the shirt with 66
  for 52.

## Not in this spec

Alternate size tables (a second dimension such as length), notches with
rules of their own on import (they keep their distance from the edge's
start), graded holes and internal lines on import (they come in as drawn),
writing other formats' grading.

## Choices (maintainer, 2026-12-29)

- No text of the standard and no sample files at hand: hence the public
  description above.

## Acceptance criteria

- The shirt in 7 sizes, exported then imported: each point of each size
  within 0.1 mm, the same sizes and base.
- Names with accents, a one-size range, inches.
- A damaged or cut table never stops the import of the base size, and never
  crashes (fuzzed text).
- A pair of files written by hand from the standard is read, so that the
  test is not only our own writer against our own reader.
