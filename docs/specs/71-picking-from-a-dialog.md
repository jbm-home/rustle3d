# 71 — Picking from a tool's dialog

Provenance: maintainer's functional brief (ROADMAP M90, 2026-12-22: a
button in the dialog says how many things are picked, lets more be
picked, and a cross empties it; two buttons for a tool that asks for two
things; clicking a picked thing again unpicks it); general conventions of
drawing programs; our own tools (specs 30, 31, 64, 69).

## Status

Approved by the maintainer, 2026-12-22, who settled: clicks pick as soon
as the dialog opens, without a click on the button first; all the tools
of the table below have it, Join, Cut out, Dart, Pleat and Arc included.
Implemented 2026-12-22, the three steps, to be tried by the maintainer.
Builds on [spec 70](70-movable-dialogs.md) (M91). Settled while doing it:
- An edge or a piece refused at the click is one the tool refuses alone
  with values that ask the least of it (a line 1 mm inside, one row): a
  value too large is not the edge's fault, it greys the confirm button.
- With two buttons, and for a place on an edge, the click is kept and the
  reason greys the confirm button.
- Places (Strap, Dart, Pleat) are clicked on the board only.
- After confirming, what was picked is selected; the strap, for Strap.

## User story

As a beginner, I open Binding, click the edges I want, see how many are
picked, take one back by clicking it again, and add the binding.

## Today

The edges are picked first, with ⌘-click for several, then the tool is
opened. One edge forgotten: cancel, pick again, open again. With nothing
picked, the tool is not shown at all. Strap asks for its second click in
the action bar, without a dialog.

## Behavior

**The picking button.** At the top of the dialog, over its values: what is
asked ("Edges") and a button.
- Nothing picked: "Click edges on the pattern".
- Otherwise "1 selected", "3 selected", with a cross. The cross empties
  the selection.
- The confirm button is greyed while something asked is missing.

**Picking.**
- The button is active as soon as the dialog opens: the views take clicks
  at once. What was picked before is in it already.
- A click adds, without ⌘; a click on a picked thing takes it back. A
  click beside everything changes nothing.
- Only what the button asks for lights up under the pointer and can be
  picked. Nothing is dragged on the board meanwhile: a click cannot move
  a corner.
- Edges are picked on the board or in 3D.
- Where one thing only is asked, a click on another replaces it.

**Two buttons.** The active one has the accent colour, and its things on
the board too; the other's are paler. Once the first is filled, the
second becomes active by itself; a click on a button makes it active
again.

**Refusals.**
- A thing the tool can never take (an edge already sewn, for a binding)
  is refused at the click: it is not added, and the reason shows under
  the button until the next click.
- Things good one by one but not together yet (the edges of a binding
  that do not follow each other) are kept: the reason shows under the
  button and the confirm button is greyed, so the missing edge can be
  clicked.

**Closing.** Confirming makes everything in one undo step. Cancel leaves
the pattern as it was, with what was picked before the dialog opened.

## The tools

| Tool | Asks for |
|---|---|
| Binding, Flounce | Edges, one or several |
| Elastic, Topstitching | Edges, one or several: one of each per edge |
| Interfacing in a band | Edges, one or several: one band per piece where they follow each other |
| Offset line | Edges, one or several: one line per edge |
| Shirring | One edge |
| Strap | Two buttons: a point on the front's edge, a point on the back's |
| Interfacing (whole piece), Quilting | Pieces, one or several |
| Join, Cut out | Two buttons: the piece kept, the other piece |
| Dart, Pleat | A point on an edge |
| Arc | One edge |

- Strap gets a dialog: its two points, its width at the front and at the
  back, Add. Its length is still measured, and set afterwards on the
  strap.
- Join and Cut out get one, instead of the list of names.
- Dart, Pleat and Arc still start from the left: the click opens the
  dialog with its place filled in; another click moves it.

Not concerned: Rotate and Scale (they turn the piece in hand), the
constraints (one click on the bar, no dialog), Sew, Button and Zipper (two
clicks, no dialog to fill in).

**Opening with nothing picked.** The action bar, empty today when nothing
is picked, then shows the tools that take edges or pieces. A tool opened
this way starts with an empty selection.

## Commands

Nothing new for making things: several elastics, topstitchings or lines
are a batch, one undo step. To refuse at the click with the command's own
reason, a step can be tried without being applied (`{"type": "try", "step": …}`):
the same check for the app, the CLI and agents. No rule is written a second time in the app. No
schema change.

## Steps

1. The button and one or several edges: Binding, Flounce, Elastic,
   Topstitching, Interfacing in a band, Offset line, Shirring; the bar
   with nothing picked.
2. Two buttons: Strap, Join, Cut out.
3. Pieces and places: Interfacing, Quilting, Dart, Pleat, Arc.

## Not in this spec

- Part of an edge, or a line inside a piece, picked from a dialog.
- A preview of the result before confirming.
- The same button to change what an existing binding or flounce goes on.

## Acceptance criteria

- Binding opened with nothing picked: Add is greyed. Two edges clicked,
  without ⌘: "2 selected". One clicked again: "1 selected". The cross:
  Add is greyed again.
- A sewn edge clicked for a binding: not added, the reason is shown, the
  others stay.
- Two edges that do not touch, "follow the outline" unticked: Add greyed
  with the reason; the edge between them clicked, Add can be pressed.
- An elastic on three edges: three elastics, one ⌘Z removes them.
- Strap: front clicked, the back's button becomes active by itself; the
  front's button clicked again, another click moves the front point.
- Cancel after changing the selection: the pattern and what was picked
  are as before the dialog.
- An edge clicked in 3D counts like one clicked on the board.
- A corner under the click does not move while a dialog picks.
- A step tried and refused, or tried and accepted, leaves the project and
  its history unchanged.
