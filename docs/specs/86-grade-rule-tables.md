# 86 — Grade rule tables (`.rul`)

Provenance: maintainer's functional brief (ROADMAP M80: a graded shirt goes
out as a DXF and its `.rul`, and comes back with the same sizes); the open
standards AAMA-292 and ASTM D6673 for sewn products' pattern data, whose
rule table is a text file beside the DXF; our own specs 07, 18 and 72. No
other program's documentation is used.

## Status

Proposed 2026-12-29; the maintainer's choices of the same day are in. **To check first**: the
exact layout of the table, in the standard's own text. It is sold, and the
maintainer has neither it nor sample files. So the first step is a search
for a public description of the standard good enough to write from.
**Gate**: without one, the milestone waits, rather than guess a layout from
other programs' files.

## User story

As a designer, I send my graded shirt to a maker whose software reads a DXF
with its rule table, and I open one I am sent with all its sizes.

## Today

- A graded pattern goes out as a **nest**: every piece once per size, each a
  block with its `Size:` text (`to_dxf_sizes`).
- Grading is stored per point: a shift (x, y) per size from the base size
  (spec 18).
- A DXF is imported in one size.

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

## Not in this spec

Alternate size tables (a second dimension such as length), notches with
rules of their own if the standard keeps them apart, writing other formats'
grading.

## Choices (maintainer, 2026-12-29)

- No text of the standard and no sample files at hand: hence the gate
  above.

## Acceptance criteria

- The shirt in 7 sizes, exported then imported: each point of each size
  within 0.1 mm, the same sizes and base.
- Names with accents, a one-size range, inches.
- A damaged or cut table never stops the import of the base size, and never
  crashes (fuzzed text).
- A pair of files written by hand from the standard is read, so that the
  test is not only our own writer against our own reader.
