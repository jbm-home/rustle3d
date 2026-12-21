# 65 — Colour in the app, contrast fabrics

Provenance: maintainer's functional brief (ROADMAP M78, 2026-12-21: a
control for the garment's colour; a piece may have its own fabric and
colour, the garment's otherwise); general garment-making knowledge (a
garment is cut in a main fabric and contrast fabrics, each bought and
laid out apart; collar and cuffs usually share one).

## Status

Approved and done 2026-12-21 (schema v41).

## User story

A designer makes a sky-blue shirt: they pick its colour in the garment's
Look tab. They then want its collar, cuffs and button band in white
poplin: they select the four pieces and choose **New fabric**. Changing
that white to ivory later changes the four pieces at once. The tech pack
lists two fabrics, with what to buy of each.

## Part 1 — Colour

- Garment, **Look** tab, first row: **Colour**. A swatch opens, in the
  panel, a set of ready colours, a colour field with its hue bar, and a
  `#RRGGBB` field. **Fabric's own colour** goes back to the usual one.
- It runs `garment.set_color`, which exists. The garment changes while
  one drags; the whole drag is one undo step.
- A built-in print is drawn in the garment's colour, as today. With an
  image as print, the row says that the image gives the colour.

## Part 2 — Contrast fabrics

### Model (schema v41)
- What a garment is made of becomes one `Cloth`: fabric, colour, weight,
  width and price, measured values, print, relief. The garment has its
  **main** cloth, and a list of **contrast** cloths, each with a name and
  a stable ID (`cloth:1`).
- A piece names one of its garment's contrast cloths, or none: the main
  one. A piece moved to another garment takes that garment's main cloth.
- Migration: today's fields become the main cloth; no contrast cloth.
  Old projects look and drape exactly the same.

### Commands
- `garment.add_cloth` (a copy of the main one, or a given fabric and
  colour; `panels`, given that cloth in the same step),
  `garment.rename_cloth`, `garment.remove_cloth` (its pieces go back to
  the main one), `panel.set_cloth` (one or several pieces).
- The existing commands on a garment's fabric, colour, details,
  measures, print and relief take an optional `cloth`; without it, the
  main one, so scripts and agents go on working.

### What follows
- **Drape**: each piece with its cloth's weight, stiffness and stretch.
  At a seam between two fabrics, each side keeps its own.
- **3D view, photos, board**: each piece in its cloth.
- **Marker and yardage**: one marker per cloth. The marker window picks
  the cloth; the garment's cost is their sum.
- **Tech pack**: colourways and bill of materials list every cloth, with
  its yardage and cost, and the garment's total; the table of pieces says
  which cloth each is cut in.
- **3D and game exports**: one material per cloth, named after the
  garment and the cloth.
- **Mirror copy**: follows its source's cloth. Cut and duplicated pieces
  keep theirs; pasted into another project, a piece brings its cloth.
- **Pattern files and library**: the cloths come with the garment.

### App
- Piece (one or several), **Fabric** tab: a list first, **As the
  garment**, each contrast fabric by name, **New fabric**. Under it, that
  cloth's fabric, colour, print and relief, headed by who shares it
  ("Contrast 1: Collar, Cuffs"). The print's place on the piece stays.
- Garment, **Fabric**, **Look** and **Buying** tabs: when there are
  contrast fabrics, a row on top picks which one is set, main first.
- The garment's line in the list shows a swatch per cloth.

## Left out

Two fabrics on one piece, a library of fabrics shared between projects,
several colourways of one garment, lining as a second layer (M79).

## Steps

1. The colour control (no schema change).
2. `Cloth` in the document: migration, golden file, commands, tests.
3. Drape, 3D view, photos, board.
4. Marker, tech pack, exports, pattern files.
5. The app's controls, the user guide in both languages.

## Acceptance criteria

- Migrated projects drape bit for bit as before (reference scenes).
- A shirt with a denim collar: the collar's faces have denim's values,
  the others cotton's; seams closed within tolerance.
- The markers of the two cloths hold each piece once, and none twice; the
  tech pack's cost is the sum of theirs.
- Removing a contrast cloth, undo, redo: the document is identical.
- The GLB export has one material per cloth; a garment with one cloth
  exports as before.
- Setting the garment's colour leaves a contrast piece unchanged.
