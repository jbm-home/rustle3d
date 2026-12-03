# 06 — Project files

Provenance: maintainer's functional brief (2026-11-14, project options
2026-11-17, a project file of its own, `.r3dz`, 2026-12-02); JSON (RFC 8259); zip (PKWARE APPNOTE).

## User story
As a user, I save my work and reopen it later, even with a newer version of
the app, and I can read or version the file with ordinary tools.

## Behavior
- A project is a **folder** `Name.r3d/` containing `project.json`, `avatars/`,
  `exports/` and a disposable `.r3d-cache/` (see `docs/architecture.md` §3);
  `imports/` holds the pattern files imported (M13), `textures/` the
  print images the user added (M21, spec 25) and `avatars/` the bodies
  imported (M31, spec 27); `versions/` the versions the user saved
  (M53, spec 44).
- Prints (schema v16): a garment's `print` is `{"source": {"builtin":
  "stripes"} | {"image": "textures/name.jpg"}, "width_mm", "height_mm"?,
  "angle_deg"?}`; a piece's `print` is its shift and turn of it
  (`{"offset_mm": [x, y], "angle_deg"}`), absent when zero. An image is
  referenced by a relative path with forward slashes inside the folder,
  never copied into the JSON, so the file stays small and diffable and
  the image can be replaced by hand; a missing image shows the plain
  colour.
- Trims (schema v17, spec 26): `buttons` (`{"panel", "at", "diameter_mm",
  "hole": {"panel", "at", "angle_deg"}, "closed"}`) and `zippers`
  (`{"a", "b"` as seam sides, `"open_mm"}`), absent when empty, so
  projects without trims keep the same file.
- Imported bodies (schema v18, spec 27): the avatar's `mesh` is
  `{"file": "avatars/name.glb", "hash", "scale", "up", "turn_deg",
  "points"}`: the file inside the folder by relative path (never in the
  JSON), its FNV-1a 64 fingerprint (16 hex digits), how to read it
  (metres per unit, up axis `y|z|x|-y|-z|-x`, a turn about the vertical)
  and the arrangement points (mm, by name); absent with the built-in
  body, so other projects keep the same file.
- Parametric sources (schema v19, spec 28): a garment imported from a
  Seamly2D or Valentina pattern has `source`: `{"file":
  "imports/skirt.val", "pattern", "measurements", "body", "pieces":
  [{"panel", "piece"}]}`, the pattern's and measurement file's text
  (kept in the JSON, so the garment can be drafted again even if the
  files are gone), the body it was drafted for (absent: the measurement
  file's own values) and which panel is which piece of the file; absent
  for other garments.
- `project.json` is pretty-printed with a stable key order, so diffs stay small.
- A `schema_version` field; older versions are migrated on load. Files newer
  than the app are refused with a clear message, never half-loaded.
- Save, Save As (copies assets), Open, Recent projects, autosave to
  `.r3d-cache/autosave.json` every 2 minutes, and recovery after a crash.
- Imported assets (avatars, pattern files, print images) are copied into
  the project folder and referenced by relative path.
- Project options, from a project's card on the start screen (the project
  is closed):
  - **Rename**: `project.rename`, then the folder is renamed `Name.r3d`
    (or `Name 2.r3d`, … when taken). A project already in one of those
    folders stays where it is.
  - **Delete**: removes the folder for good, after a confirmation whose
    Delete button stays disabled until an unticked "I understand" box is
    ticked. A folder without `project.json` is never deleted.
  - **Export as .r3dz**: the folder as `Name.r3d/…` in a project file,
    a zip archive with the extension `.r3dz` (so it is told from any
    other archive, as a pattern's `.r3dp`, spec 41), without
    `.r3d-cache/` nor temporary files.
- **Import project** unpacks a `.r3dz` into the projects folder (a free
  `Name.r3d`) and opens it; a `.zip` exported before 26.12 is read the
  same way. The archive holds one `project.json`, at the
  top or in one folder. Entries that would land outside the folder,
  links, and more than 2 GiB unpacked are refused; a project that does
  not open is removed again, so nothing half-imported is left.
- Implemented in `r3d_commands::projects`, used by the app through
  `r3d-ffi`.

## UX
- An unsaved-changes dot in the title. Closing with unsaved changes asks
  Save / Don't save / Cancel.
- Opening a project from an older version is silent. A backup of the original
  file is kept as `project.v{N}.json.bak` (to implement together with the
  first real migration, schema v2).

## Acceptance criteria
- Golden-file tests: each schema version's sample loads and migrates to the
  current model; save → load → save is byte-identical.
- A corrupted `project.json` produces an error message and leaves the file
  untouched; the app does not crash (fuzzed loader).
- Moving or renaming the project folder keeps it valid.
- Export then import gives a byte-identical `project.json`; archives that
  are not zip files, hold no project, or escape the folder are refused
  with an error code (`archive.invalid`, `archive.no_project`,
  `archive.too_large`) and leave nothing behind.
