# 70 — Dialogs that can be moved

Provenance: maintainer's functional brief (ROADMAP M91, 2026-12-22: move
a dialog to see and pick what it hides; its place is not remembered; some
dialogs let clicks through); general desktop conventions (a window is
dragged by its title).

## Status

Approved by the maintainer, 2026-12-22, who settled: a tool's dialog
opens at the top right of the pattern, not in the middle; while it is
open, only the views answer. Implemented 2026-12-22 for the tools that
have a dialog today; Strap, Join and Cut out get theirs, and the count of
what is picked, with [spec 71](71-picking-from-a-dialog.md) (M90). Until
then a click on a view picks as usual, and the tool takes the edges picked
when it is confirmed.

## User story

As a beginner, I open Binding and its dialog covers the neckline I want.
I drag the dialog aside, and I click the edge without closing it.

## Today

Every dialog opens in the middle of the window, cannot be moved, darkens
the rest and blocks it.

## Behavior

Two kinds of dialog, with the same look and the same title to drag.

**Blocking dialogs** (all of today's but the tools' below: exports,
marker, versions, libraries, names, confirmations):
- Dragged by the title; the rest of the window stays darkened and does
  not answer: a click beside the dialog does nothing, and does not close
  it (maintainer, 2026-12-22). Escape closes it.
- They open in the middle, as today.

**Tool dialogs** (those of spec 71):
- Dragged by the title. Nothing is darkened: the colours of the board and
  of the 3D view stay true.
- The board and the 3D view answer the mouse: clicks pick (spec 71), and
  both views pan, zoom and turn as usual.
- The rest of the window (top bar, action bar, tools on the left, panel
  on the right) does not answer until the dialog closes, and is slightly
  faded to say so. So nobody changes tool or project under an open
  dialog.
- They open at the top right of the pattern view (of the 3D view when it
  is the only one shown), not in the middle, where they would hide what
  is to be picked.

**Both kinds**
- The pointer over the title says it can be dragged.
- A dialog stays whole inside the window. When the window shrinks, it is
  pushed back in; higher than the window, its content scrolls.
- Its place is not remembered: it opens where its kind opens. While it is
  open, it stays where it was put, even when its content grows.
- One dialog at a time, except a confirmation over the one that asks it.

**Keys, a tool dialog open**
- The keyboard belongs to the dialog, also after a click on a view:
  Escape cancels, Enter confirms when the button can be pressed, Tab goes
  through the fields.
- The app's shortcuts (tools, Delete, Space, views) wait. ⌘Z undoes the
  typing in a field, not the project.

**The project changes under a tool dialog** (an agent working at the same
time):
- What is picked and no longer exists leaves the selection; the dialog
  stays open.
- If the project is closed or replaced, the dialog closes with nothing
  done.

A simulation that runs goes on.

## Not in this spec

- Resizing a dialog; remembering its place; several tool dialogs at once.
- The small fields typed on the board (a dimension, the next point) and
  the menus: they stay where they are.

## For the code

- One widget for the frame and its title, used by every dialog: no dialog
  keeps a frame of its own.
- A tool dialog is part of the shell's window, not a route over it: a
  route takes the clicks of all it covers.
- No command, no schema change.

## Acceptance criteria

- The Export dialog dragged by its title follows the pointer; a click
  beside it on the board picks nothing.
- The Binding dialog dragged off an edge: the edge is clicked, and picked,
  with the dialog still open.
- Dragged hard against each side of the window, a dialog stays whole
  inside; the window made smaller, too.
- Moved, closed and opened again, it is back at its usual place.
- A tool dialog open: V, Delete and Space change nothing; Escape closes it
  with nothing done, also after a click on the board.
- An agent removes a piece whose edge is picked: the count goes down, and
  no error shows.
