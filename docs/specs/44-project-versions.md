# 44 — Project versions

Provenance: maintainer's functional brief (roadmap M53, 2026-12-03);
JSON (RFC 8259); RFC 3339 dates; the date conversion from H. Hinnant,
"chrono-Compatible Low-Level Date Algorithms" (public domain).

## User story
Before trying a new collar, I save a version "before the collar". If
the collar does not work, the list of versions shows it with its date,
and one click brings the project back to it, without losing what I
did meanwhile.

## Behavior
- The project is saved as you work (spec 06) and that stays. On top of
  it, the user saves a **version** when they choose: the document as it
  is then, named or not (an unnamed version is shown by its date).
- A version holds the document: the pattern, the body, the sizes, the
  fabrics, the photo scene, every setting saved in `project.json`. Not
  the drape: it is computed again from the pattern, as on opening.
  The files the document names (imported bodies, print and relief
  images, imported patterns) stay in their folders: the app never
  overwrites a file there (a different file gets a numbered name), so a
  version finds them where it left them. A file removed by hand is
  missing for every version alike (a missing print shows the plain
  colour, a missing body is reported, as for the project itself).
- **Where**: `versions/<id>/` in the project folder, two files:
  - `project.json`: byte for byte the project file as it would have been
    saved then (pretty-printed, stable key order), so a version diffs
    against the project and against another version, and commits with
    the project in version control;
  - `version.json`: `{"name"?, "saved_at", "before"?}`, the name given
    (absent: none), the time saved (UTC, RFC 3339, `2026-12-03T14:05:22Z`)
    and, for a version kept on going back, the id of the version gone
    back to.
  The id is the folder's name: the UTC time saved, file-name safe
  (`2026-12-03T14-05-22Z`), with `-2`, `-3`… when that second is taken.
  A folder without a readable `version.json` is not a version (the
  document is written first, so a version cut short is not listed).
- **List**: the versions, the newest first.
- **Going back** to a version: the document as it is now is first kept
  as a version (with `before` set), unless a version already holds that
  exact document; then the version's document takes its place and is
  saved as the project. Nothing is lost: the state left is one click
  away. Going back is not an undo step: the undo history (M26, per
  session) starts again, as when the project is opened.
- **Older versions**: a version's `project.json` keeps the schema it was
  saved with. Going back migrates it like any project file (spec 06);
  the version's own file is left as it is. A version newer than the app
  is refused with the usual message (`file.too_new`), and nothing
  changes. The project's own backup on migration
  (`project.vN.json.bak`) is not made for versions: they are never
  rewritten.
- Versions travel with the project: in its folder, in a `.r3dz` export,
  in a copy. Deleting or renaming a version is not offered yet; a
  version's folder can be deleted by hand.

## Commands (actions, CLI and MCP)
- `version.save {name?}`: returns the version (`id`, `name`, `saved_at`).
- `version.list`: `{"versions": [{id, name?, saved_at, before?}]}`,
  newest first.
- `version.restore {id}`: returns `restored` and `kept`, the version
  holding the state left. An unknown id: `version.missing`.
They are actions (they read and write files in the project folder), on
`Workspace`, in `r3d_commands::versions`.

## UX
- **Versions**, beside the project's name in the top bar, opens a
  window: a short explanation, a name field (optional) with **Save a
  version**, and the list: each version's name (or date), its date
  under a name, and **Go back**. A version kept on going back is named
  "Before going back to “…”".
- **Go back** asks first ("the project as it is now is kept as a
  version, so nothing is lost"), then the window closes, the board
  fits the pieces, and a message says which version the project is back
  to.

## Acceptance criteria
- Save, list (newest first, names trimmed, blank names absent), go back:
  the document is the version's, the undo history is empty, and the
  state left is kept as a version naming the one gone back to.
- Going back to a state a version already holds keeps no new version.
- A version saved with schema v1 comes back migrated; a version newer
  than the app is refused and changes nothing; ids that are not a
  version's (`..`, paths, unknown) are refused with `version.missing`.
- The three actions run through `Workspace::run_step` (CLI and MCP).
