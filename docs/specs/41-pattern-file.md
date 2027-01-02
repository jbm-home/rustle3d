# 41 — Pattern files (.r3dp)

Provenance: maintainer's functional brief (2026-11-30: a pattern shared
from the library is a file of its own, with its own extension, instead of
a plain .zip, so that a pattern shop can tell it from any other archive;
the file says what the pattern is, so a shop can fill its listing from
it: name, kind, fabric, colour, sizes, yardage; a picture of the pieces
instead of a generic drawing; one export, the one the app already has,
which the app reads back; servers have no graphics card; no backward
compatibility, the library export being new); open formats: ZIP (PKWARE
APPNOTE), JSON (RFC 8259), PNG.

## Status

Done (2026-11-30, M49).

## User story

As a designer, I export a pattern of my library and get a `.r3dp` file.
People who sew add it to their own library; a pattern shop reads it to
fill the listing's name, kind, fabric, colour, sizes and yardage, and
shows the picture of its pieces.

## Behavior

### The pattern file

A pattern file is a ZIP archive with the extension `.r3dp`, holding:

```
manifest.json        what the pattern is (below); the first entry
preview/pieces.png   the pattern's pieces on a white background
preview/garment.glb  the garment in 3D, protected (spec 92); only when it
                     is draped
pattern/…            the library pattern's folder (spec 32): project.json,
                     library.json, the images its print and relief use
```

`manifest.json` (version 2) is the part a shop reads; it never needs
`pattern/`, whose format follows the app's.

| Field | Value |
|---|---|
| `format` | `"rustle3d.pattern"` |
| `version` | `2` (`1` before the 3D view, M107; still read); a reader refuses a version it does not know |
| `app_version` | the app that wrote it (`"26.12.1"`) |
| `name` | the pattern's name |
| `kind` | `tops`, `bottoms`, `dresses_and_skirts`, `accessories`, `children` |
| `template` | the built-in pattern it was drafted from (`"jeans"`), or `null` |
| `object` | `true` for an object without a body (spec 36) |
| `to_measure` | `true` when it is drafted again for each body: from a template, a Seamly2D or Valentina pattern, or formulas (spec 32) |
| `fabric` | `cotton`, `denim`, `jersey`, `silk`, `wool` |
| `color` | `"#RRGGBB"`, the garment's colour (or its fabric's usual one) |
| `print` | `true` when the fabric has a print |
| `chart` | `women`, `men`, `girls`, `boys`, `babies`, or `null` without a size range |
| `sizes` | the range's size names, smallest first, as stored (`["34", …, "48"]`); `[]` without a range |
| `base_size` | the size it is drawn in, or `null` without a range |
| `yardage` | `{ "width_mm": 1500, "by_size": { "34": 0.68, … } }`: metres of fabric to buy for one garment in each size, from the marker (spec 23) of the pattern as saved, on its fabric's width (else 1500 mm); without a range, one entry, `"base"`; `null` when a piece is wider than the fabric |
| `pieces` | the number of pieces |

No translated text: the name is the user's, the rest are codes.

The pieces picture: every piece of the base size, laid out in rows,
tallest first, whatever its place on the board, the rows' width chosen
so that they fill a square; each piece filled with the garment's colour
lightened, its cutting line dark, its sewing line dashed, its internal
lines, notches and grainline thinner; 1200 × 1200 pixels with a margin. It is drawn on the processor, with no graphics card, so the
command line and servers write the same file as the app.

Limits a reader checks, and the app keeps to: the manifest at most
64 KB; the picture a PNG of at most 2048 × 2048 and 8 MB; the 3D view a GLB
of at most 32 MB, whole in itself (no address of another file, no extension
but the fabric's sheen, PNG pictures of at most 2048 × 2048);
`pattern/project.json` at most 16 MB, the whole of `pattern/` at most
256 MB and 10 000 entries. Entries only `manifest.json`,
`preview/pieces.png`, `preview/garment.glb` and under `pattern/`; no
absolute path, no `..`, no link, and no two names that some system takes
for the same file (case, a dot or a space at the end, `:`, `\`).

The app's import and the marketplace's module (spec 92) read a file through
the same checks, so that what is listed is what opens. Who lists a file
gets a manifest made again from its pattern (but for its version, the
app's and the kind): a file can say anything of itself.

### Writing one

The library's **⋯ › Export** on a pattern writes it (`library.export`;
default `exports/<name>.r3dp`). A garment of the open project writes it
directly (2026-12-04, maintainer's request: the export was hard to
find): **Export › Rustle3D pattern (.r3dp)…**, first in the Export
menu, asks for the garment, a name and a kind (`export.pattern_file`),
the same file as saving it to the library and exporting it from there,
the library untouched. The Export menu is sorted into four groups:
share the pattern, print or cut, garment in 3D, production. Its marker takes a few
milliseconds a size (0.06 s for the jeans in eight sizes).

The pattern's PDF, DXF-AAMA and photos stay the exports they are
(Export, Photo): a shop takes them as files of their own.

### Reading one

The library's **Import…** (`library.import`) takes `.r3dp` files only:
the plain `.zip` of spec 32 is no longer read or written. It checks the
manifest's `format` and `version` (a newer version: made with a newer
Rustle3D, update the app), the limits above, and adds `pattern/` to the
library as spec 32's import did, under the manifest's name.

A project still exports and imports as a `.zip` (spec 06): a project is
not a pattern.

## UX

File dialogs name the type "Rustle3D pattern (.r3dp)".

## Acceptance criteria

1. A pattern exported from the library is a `.r3dp` whose manifest has
   the fields above, and a pieces picture.
2. Importing it in another library gives the same pattern (spec 32's
   round trip). A `.zip`, a `.r3dp` without a manifest, with another
   `format`, a newer `version`, an entry outside the three allowed or
   over the limits is refused with a clear error, and nothing is added.
3. The jeans in women's 34–48: the manifest's sizes and `by_size`
   yardage match `marker.compute` for each size.
4. The export works the same from the command line without a graphics
   card (`r3d run … --library`), picture included.
