# 92 — The marketplace's version: a garment on a web page, its PDF

Provenance: maintainer's functional brief (2026-12-31: on a marketplace, look
at a garment before downloading it; the same day: a reduced web version,
which shows a possible buyer the garment in 3D, and which the marketplace
uses to make the PDF when a product's page is created); our own specs 07,
15, 41 and 47; Khronos glTF 2.0; the public documentation of wgpu.

## Status

Accepted 2026-12-31 (M107), after M106 (spec 91). Built 2027-01-02: the
protected export, the `.r3dp` in version 2 and the listing module. Left: the
buyer's page, once its viewer is chosen (see the trial).

## User story

As a possible buyer, I turn the garment around, worn on a body, before I
download its pattern.

As a pattern maker, I give the marketplace one file, the `.r3dp` my app
exports, and the product's page is filled in: name, sizes, yardage, picture,
3D view, and the PDF the buyers will get.

## Behavior

A reduced version of Rustle3D for the web, with two uses kept apart:

| Use | For | Is given | Gives |
|---|---|---|---|
| **View** | the buyer | the 3D view only | the garment to turn around |
| **Listing** | the marketplace, when a product's page is created | the `.r3dp` | the manifest, the picture, the 3D view, the PDF |

**The buyer's page never receives the `.r3dp` nor the PDF**: what a page
loads, its visitor has. The marketplace hands them over after the purchase.

### The buyer's view

- The garment as it was draped when exported. Drag: turn. Wheel or pinch:
  zoom. Nothing is simulated.
- It loads only when the visitor asks for it; until then, a picture.
- Without a usable GPU, the picture stays, with no error message.
- It can be set in another page (an `iframe`).
- Phones included: a shop's visitors are often on one.
- It asks for its own files only, sends nothing and stores nothing.

### The file

A `.glb`, from the exporter the app already has, made for viewing: the
garment, the body if wanted, the looks. Any glTF viewer can open it, ours
shows it best. Buttons, zippers and topstitches, missing from the glTF
export today (ROADMAP, M20), are added to the exporter, for all its uses.

The body is the plain form, without face or hair. A body imported from a
file, which may be someone's scan, is left out of a pattern file's view.

**A 3D export gives the pattern away.** The texture coordinates of our glTF
are the flat pieces at full scale, and the game export's atlas is the pieces
laid flat. So the export for viewing has a choice:

| Choice | The file |
|---|---|
| **Free pattern** | As today |
| **Protected** | One mesh for each look of cloth, no piece names, no seams, no relief, no texture coordinates that follow the pieces; the print baked at the size of a screen |

How it is made (`r3d_commands::viewing`): sewn points are welded, so that a
piece is no longer a separate mesh; the triangles and points are put in an
order found from the 3D shape, since the pieces could be told by theirs;
the print is baked on patches of the draped surface, each seen from in
front, so that the texture coordinates say nothing the shape does not.

An attack was tried on it (2027-01-02, by an agent with the source code
and scripts of its own). On the striped T-shirt, the front piece came back
2.8 mm off on average, 24 at most: the stripes break at the seams, as
they would in a photo. With nothing but the shape, about 5 mm off on
average. What our file adds to a scan is small: points evenly spaced along
straight seams, left as they are. So this keeps the pattern from who opens
the file, not from a specialist.

"Protected" keeps the flat pieces out of the file. It does not stop someone
from flattening the 3D shape again, and the app says so.

### The 3D view in the pattern file

A `.r3dp` holds no drape today, and draping on the marketplace's side would
be slow and could differ from what the maker saw. So the app puts the view
in the file: `preview/garment.glb`, always **protected**, from the garment
as it is draped when exported. Not draped: no view, and the export says so;
the product's page then shows the picture alone.

Readers refuse an entry they do not know (spec 41): this is version 2 of the
pattern file, which older apps ask to be updated for. The new app reads both.

### Creating a product's page

The listing module is given a `.r3dp` in memory. It checks it as an import
does and returns the manifest, the picture, the 3D view if any, and the PDF:

- the same PDF as `export.pdf`, from the same code;
- A4, US Letter or one large page; the base size, one size, or several
  nested, as the marketplace asks.

It needs no GPU, no folder and no network. It does not alter the pattern and
does not draft it again for a body: that is the web app's (M109).

## Design

- A small crate, `r3d-web`, over `r3d-render`: the canvas, the camera, the
  file. The page around it is plain HTML and JavaScript. Spec 93 adds the
  solver to it.
- The listing module, `r3d-listing`, is a build of its own, over
  `r3d-commands` and `r3d-io`, without `r3d-render`: the buyer's page does
  not load it. `pattern_file::read` reads a `.r3dp` without a folder, with
  the checks of an import; `actions::pdf` is what `export.pdf` writes.
- It is WebAssembly, so it runs in the maker's browser as well as on the
  marketplace's server. A server that can run programs may use the command
  line instead: same code, same PDF.
- Our 3D view needs WebGPU: it reads its materials from a storage buffer
  (since M105), which wgpu's WebGL2 backend does not have (see the trial).
- `cargo xtask web` builds the page and its files into a folder; the site's
  repository takes it up, as for the online library (spec 47).
- The page shows its version, a link to the source of that commit (GPL) and
  the notices. Hair under CC-BY needs its credit next to the picture: the
  export writes it in the file (`asset.copyright`), and the page shows it.

## Steps

1. **Trial**: the T-shirt and the ball gown, exported today, in a bare page.
   Compared, on the same files, with an open-source glTF viewer under a
   compatible licence.

   **Gate**: 30 frames a second on a laptop's integrated GPU and on a
   three-year-old phone; at most 3 MB of program and 5 MB of garment,
   compressed; the first picture within 3 s, files in cache. And **ours must
   look clearly better** (weave, sheer cloth, lace): if not, use the other
   viewer, keep only the export, and `r3d-web` waits for spec 93.
2. The export for viewing, both choices, in the app, the command line and
   for agents; the protected one in the `.r3dp`.
3. The listing module.
4. The buyer's page, on the site's online library first.

The gate is about the view only: steps 2 and 3 are worth doing whatever
viewer is used.

## The trial (2027-01-02)

Chrome on the maintainer's PC (RTX 2080), the same files in our 3D view
compiled to WebAssembly and in model-viewer 4.4 (Apache-2.0, three.js):
the ball gown with three sheer skirts, a lace dress, a striped T-shirt.

| | Ours | model-viewer |
|---|---|---|
| Program, compressed | 0.71 MB | 0.24 MB |
| The gown, free, compressed | 1.8 MB | the same file |
| First picture, served from this PC | 0.3–0.9 s | 1.2–3.4 s, of which 0.7 s is a wait in the test page |
| The gown turning | 36 ms a picture, 18 ms of it computing | not measured |
| Without WebGPU | fails | made for WebGL2 |

An agent was shown the pictures in pairs without being told which was
whose: neither is clearly better. Ours shows folds and volume better;
model-viewer keeps the colours, and lights the back. Most of the gap is
light and framing. Not measured: a laptop's integrated GPU, a phone.

By the gate's own rule, model-viewer is the one to use. To be decided by the
maintainer.

## The listing module, measured (2027-01-02)

318 KB compressed. In Node on the maintainer's PC, four patterns (a
T-shirt, a lace dress, two garments of the ball gown), before the limits
above were added: 9 to 32 ms to read one, 10 to 34 ms for its A4 PDF, 26 MB
of memory at most; the PDFs were those of the app, byte for byte.

## Not in this spec

The marketplace itself (accounts, payment, moderation); changing the fabric
or the size on the page; the garment moving; views of the 2D pieces.

## Choices (maintainer, 2027-01-02)

- The online library shows the 3D view for every pattern: they are all free.
- **The client computes, the server checks and keeps.** The drape and the 3D
  view are made by the maker's app. The listing module, one file, runs in
  the maker's browser for a preview, and on the marketplace's server (Node,
  already there) once, when the product is published: what is sold comes
  from the `.r3dp`, and can be made again without its maker.
- The files come from strangers. The module bounds what it reads (spec 41)
  and refuses more than 2000 pages before laying them out, but a file made
  for it can still be slow: the server reads each in an instance of its
  own, with a limit of time and memory. The page puts the manifest's words
  in as text, never as HTML, and allows no address but its own
  (`Content-Security-Policy: default-src 'self'`).
- No server version of the app. Draping in series or photos in number would
  call for one: `r3d` in a container of its own, taking its work from the
  marketplace's database, no port open.
- The body: a plain form, without face or hair.

## Acceptance criteria

1. The trial's measures and the gate's outcome are written here.
2. The export for viewing passes the Khronos validator, with and without
   the body.
3. A protected file holds no piece name and no texture coordinates from
   which a piece's outline can be found: a test looks for them.
4. The page works in the current Chrome, Edge, Firefox and Safari, on a
   computer and a phone, and shows the picture where it cannot draw.
5. A `.r3dp` in version 2 gives its view back; one in version 1 is still
   read, by the app and by the listing module.
6. The listing module's PDF is the same, byte for byte, as `export.pdf`'s for
   the same pattern, paper and sizes: the jeans in 34–48, nested and one by
   one. A `.r3dp` an import would refuse is refused with the same error code.
7. The buyer's page asks for neither the `.r3dp` nor the PDF. No request but for the page's own files; nothing stored.
8. The user guide, in both languages, says how to export the view and what
   "protected" does and does not do.
