# 47 — The online pattern library

Provenance: maintainer's functional brief (2026-12-04: a library of
patterns to download, not built into the app, so that it grows without a
release; a folder of pattern files and an index on the website; an
"Online" tab in the library; what is downloaded stays in "My patterns"
and works offline; nothing asked of the site until the tab is opened;
only patterns that need no licence attribution: the maintainer's own and
patterns we draft ourselves; the maintainer's "Robe Asym" first); open
formats: JSON (RFC 8259), HTTPS, SHA-256 (FIPS 180-4), PNG, and the
pattern files of spec 41.

## Status

Done (M60, 2026-12-04, released in v26.12.4): `library.online`,
`library.download`, `cargo xtask online-library`, the Online tab. The
catalogue is on the site (the website repo's `site/public/library/v1/`,
checked before every site build): the Robe Asym and seven patterns of the
night collection.

## User story

As a designer, I open the library's Online tab, see the patterns the
Rustle3D site offers, by kind, with a picture of their pieces and their
sizes, and one click adds one to my project, drafted for my body. It is
now one of My patterns: I use it again without a connection.

## Behavior

### The catalogue

The site serves a folder: an index and, beside it, the pattern files
(`.r3dp`, spec 41) and their pictures. The app reads
`https://app.rustle3d.com/library/v1/index.json`; `v1` changes only if
the index changes in a way an older app cannot read.

`index.json`:

| Field | Value |
|---|---|
| `format` | `"rustle3d.library"` |
| `version` | `1`; a reader refuses a version it does not know |
| `patterns` | the patterns, in the order to show them |

Each pattern:

| Field | Value |
|---|---|
| `id` | its stable name in the catalogue (`robe-asym`): lower-case letters, digits and `-` |
| `file` | the pattern file, relative to the index (`robe-asym.r3dp`) |
| `picture` | its pieces picture (spec 41's `preview/pieces.png`), relative to the index |
| `view` | the garment in 3D (`<id>.glb`, spec 92), relative to the index; absent when the pattern file has none |
| `bytes` | the pattern file's size |
| `sha256` | the pattern file's SHA-256, in hex |
| `manifest` | the pattern file's manifest (spec 41), as is: name, kind, sizes, fabric, colour, the app that wrote it… |

No translated text: the name is the pattern's own (spec 41).

The index is built from a folder of pattern files by
`cargo xtask online-library <folder> --out <folder>`: each `.r3dp` is
checked as an import would check it, its id is its file name made
lower-case with `-` for spaces, and the index, the files and their
pictures are written to the output folder, ready to upload under
`library/v1/` on the site.

Limits the app keeps to: the index at most 1 MB, a picture a PNG of at
most 4 MB, a pattern file at most 64 MB (and the size the index gives);
each request gives up after 30 s.

### Reading the catalogue

`library.online` asks for the index and lists each pattern with its
manifest's name, kind, sizes, chart, fabric, colour and pieces, and:

- `added`: the name of the pattern in My patterns that came from it, if
  any; `update`: `true` when the catalogue's file has changed since;
- `newer_app`: `true` when the pattern was written by a newer Rustle3D
  than this one (its manifest's `app_version`); it is listed, but
  cannot be added until the app is updated.

Patterns with an id or a field the app cannot read are left out; an
index of another `format` or a newer `version` is refused (update the
app).

### Adding one

`library.download` downloads a pattern of the catalogue, checks its size
and SHA-256, and imports it into My patterns (spec 41's checks) under
its name, numbered if the name is taken. The pattern remembers where it
came from (`library.json`: its catalogue id and SHA-256), so the
catalogue shows it as added. Downloading it again (an update) replaces
it in My patterns, under the name the user gave it. Nothing is left
behind when a step fails.

The app's Online tab downloads and adds in one click: a pattern not yet
in My patterns is downloaded, then added to the project like any of My
patterns (`library.add`); one already there is added from My patterns
without a download. On the start screen (no project) the click only
downloads.

### Privacy

The site is asked only while the Online tab is open (the index and the
pictures shown) and when a pattern is added. The requests carry nothing
but the file asked for: no version, no system, no identifier. Offline,
the tab says the catalogue cannot be reached and offers to try again;
My patterns are unaffected.

### Agents

`library.online` and `library.download` (CLI and MCP) take the
catalogue from `r3d --online-library <url or folder>`, by default the
site's. A folder holding an `index.json` is read without a network:
the maintainer checks a catalogue before uploading it, and tests use
one. The environment variable `RUSTLE3D_ONLINE_LIBRARY` replaces the
site's catalogue the same way, in the app too.

## UX

- The library dialog has two tabs: **Library** (My patterns and the
  built-in patterns, as before) and **Online**.
- The Online tab shows the catalogue's patterns by kind, as cards like
  the others: the picture of the pieces, the name, a line with the size
  range (`34–48`, or the chart's name without sizes), and a mark on
  those already in My patterns. A pattern needing a newer app is greyed
  out with "Needs a newer Rustle3D".
- While the catalogue loads, a spinner; offline, a short message and
  **Try again**. While a pattern downloads, its card shows a spinner.
- A short line under the tabs says where the patterns come from: the
  Rustle3D site, free to use.

## Acceptance criteria

1. A catalogue built by `cargo xtask online-library` from exported
   pattern files lists them with `library.online`, each with its
   manifest; `library.download` adds one to My patterns, and the list
   then shows it as added.
2. A pattern file whose size or SHA-256 does not match the index, an
   index of another format or a newer version, and an id with `/` or
   `..` are refused with a clear error, and nothing is added.
3. A pattern written by a newer app is listed with `newer_app` and its
   download is refused.
4. Downloading a pattern again after the catalogue's file changed
   replaces it in My patterns under the user's name for it.
5. In the app, the Online tab lists the catalogue, one click adds a
   pattern to the open project, and offline the tab says so without
   blocking the library.
6. The maintainer's "Robe Asym" is the first pattern of the catalogue;
   added on another body, it keeps its asymmetric hem.
