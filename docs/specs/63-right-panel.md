# 63 — The right panel

Provenance: maintainer's functional brief (2026-12-21: the panel is badly
sorted, its sections are unclear, one must scroll or fold every garment
to reach an option, garments cannot be folded all at once; the list of
garments and every available action stay; layout chosen among three
proposals: the list fixed on top, the settings of what is picked under
it; then: the tabs approved, the body's settings moved here too, lighting
up the picked garment left for later); general conventions of desktop applications (a tree list, tabs, a
draggable divider, a row's menu); our own app and its code.

## Status (2026-12-21)

Layout and tabs approved by the maintainer; the body's settings added at
their request. The five steps are done, to be tried by the maintainer:
`right_panel.dart` (the panel), `garment_list.dart` (the list),
`settings_tabs.dart` (tabs and rows), `body_panel.dart` (the body) and
`panel_memory.dart` (what is remembered, in `panel.json` of the library
folder) in `app/lib/src`. Left for later: lighting up the picked garment.

## User story

A designer works on an outfit of five garments. The list on the right
shows the five on five lines. They unfold the bodice, click its left
back: the list stays where it is, and the settings under it are those of
that piece. They click the skirt's line and change its fabric, without
scrolling past the other garments.

## Layout

Two parts, each scrolling on its own, with a divider to drag between:

- **Items** (the body and the garments), on top: always there, whatever is picked.
- **Settings**, under it, with that title: one set, of what is picked. The line under the title says
  of what: `Bodice › Back left`, `Bodice`, `Body`, or `Project`.

The panel is 300 px wide (264 today) and its left edge drags from 264 to
420. Width, divider and folded garments are kept for the next session.
In a low window, the list keeps at least three lines. The photo scene's
panel still takes the whole place while it is open.

## Garments

- Header: **Items**, an eye (shows every garment again when at least one
  is hidden, else hides them all; the body stays), **+** (from the
  library, blank garment), **Fold
  all** (**Unfold all** once every garment is folded).
- One line per garment, from the body out: a fold arrow, a swatch of its
  fabric and colour, its name, the eye (spec 60), **⋯**. Garments come
  folded. A garment out of the drape is greyed, with its icon.
- Unfolded, its pieces, one line each: name, and a sign on a linked
  mirror copy.
- **⋯**, also on a right click: Rename, Wear under, Wear over, Save to
  library, Take out of the drape / Put back, Draft again for the avatar
  (a garment with a source), Delete.
- **Dragging a garment's line** changes its layer (`garment.set_layer`);
  dragging a piece onto another garment moves it there
  (`panel.set_garment`). The menu does the same without dragging.
- Clicking a piece selects it, as on the board; ⌘-click (Ctrl) adds or
  takes away. A piece picked on the board or in 3D is shown in the list:
  its garment unfolds and the list scrolls to it.
- Clicking a garment shows its settings and deselects the pieces. The
  Delete key never deletes a garment: only its menu does.
- Clicking the picked line again, or an empty spot of the list, goes back
  to the project.

## The body

The body is the list's first line, above the garments: the list goes from
the body out. It cannot be dragged, folded or deleted.

- Its line: a small picture of its head as it looks (face, skin, hair;
  a person icon until it is drawn),
  **Body**, its nearest size (`40`), a red
  dot when an imported body has something to check, **⋯**.
- Clicking it shows its settings below, in tabs. They replace the Body
  window (520 px and its 400 px side): the body changes in the 3D view
  beside its settings, no longer behind a window.
- **⋯**: Import body, Make it an object; for an imported body, Show
  arrangement points and Use the built-in body.
- The **Body** button leaves the top bar: one place for the body. The
  Learn panel and the tour point to the line instead.
- **Apply** stays for the size and the four main measurements: fitting
  the body takes about two seconds and starts the drape again. It shows
  at the foot of the tab once something is typed, with **Cancel**; what
  is typed is kept while another line is looked at. Skin, face, hair and
  underwear apply at once, and each of the other measurements when
  entered, as today.
- In a project without a body, the line reads **Object**: its settings
  are the stuffing, its menu has Wear it on a body.
- The body's motion stays with Simulate, over the 3D view.

## Settings

Tabs, an icon with its name under it as in the action bar. The tab stays
the same from one piece to the next. A tab with nothing to set is not
shown.

| Picked | Tab | Holds |
|---|---|---|
| Project | Sizes | Size range, size shown in 3D, sizes on the board |
| | Variables | Variables and formulas |
| | Drape | Arrange around the body, pins |
| Body | Size | Presets (choose, save, delete), adult or child, kind, age, height, bust, waist, hips, cup, nearest size, cm or in |
| | Measurements | The sixteen others, by group |
| | Appearance | Skin, face, hair, underwear: four sections that fold |
| | Check | An imported body only: what to look at, units, up axis, turn, arrangement points |
| Object | Object | Stuffing |
| Garment | Fabric | Fabric, Measure my fabric |
| | Look | Print, relief (and the colour, M78) |
| | Buying | Weight, width, price, totals, notes |
| Piece | Piece | Seam allowance, grainline, constraints, figures (area, perimeter, cut area, mass), mirror link |
| | Fabric | The garment's fabric, print on this piece |
| | Details | Buttons, zippers, elastics, topstitching, interfacing, quilting |
| | Placement | Around what, angle, height |

- **A corner or an edge picked** opens the Piece tab, with its card first
  (length, seam, ease, grade).
- **Several pieces**: how many, their total area and mass, and the
  settings that apply to all (seam allowance, grainline), as one undo
  step.
- **Scope said in words**: until M78, a piece's Fabric tab reads "Fabric
  of the whole garment: Bodice". With M78 it offers "As the garment" or
  "Its own".
- **Compact rows**: name on the left, value on the right, on one line;
  the slider shows under the row being changed. Help texts go to
  tooltips; the large icon and text of the empty panel go away.
- Nothing available today is lost; the table above and the menus of the
  garments and of the body hold all of it.

## Room for what comes

M78 (colour, fabric per piece): Look and Fabric. M79 (layers on an
edge): the edge's card. M81 (image on a piece): the piece's Fabric tab.
M83 (freeze): an icon on the piece's line and its menu.

## Steps

1. The panel leaves `shell.dart` for a file of its own, unchanged on
   screen.
2. The garments list, with folding, menu and both-way selection.
3. The settings by tabs, compact rows, several pieces.
4. The body: its line, its tabs; the Body and Object windows and the top
   bar's button go.
5. Dragging lines, resizing, what is remembered.

Each step leaves the app usable. No new command is expected, except if
the settings of several pieces need more than a `batch`.

## Tests

- App integration tests: fold and unfold all; a piece picked on the board
  is shown in the list; the list stays when a piece is picked; layer
  changed by the menu and by dragging, then undone; the Delete key with a
  garment or the body picked deletes nothing; a body size typed, another
  line looked at, then applied; the pictures of faces and hairstyles three
  to a row at 300 px; the existing panel tests, moved to the
  new places.
- In five languages and both themes, at 264 px: no label cut off.
- The user guide (English and French) says "in the panel on the right" in
  many places: each is read again.

## Later

- A garment picked in the list lit on the board and in 3D (maintainer,
  2026-12-21: later). It touches both renderers.
