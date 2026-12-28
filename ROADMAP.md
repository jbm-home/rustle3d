# Roadmap

Every milestone ends with a green CI and updated docs; the maintainer
tests it against its spec. The order can change as we learn (see "Firm
vs. flexible" in `CLAUDE.md`). What each closed milestone built is in
its spec (`docs/specs/`), `docs/architecture.md`'s change log and the
git history; this file keeps the plan and what is still open. The
maintainer's briefs that specs cite as "ROADMAP Mxx" in their
`Provenance:` line are in this file's history before 2026-11-20.

## Milestones

| # | Milestone | Goal |
|---|---|---|
| M0 | Bootstrap ✅ | `cargo build && cargo test` green, planning docs |
| M1 | Document + commands + CLI ✅ | CLI script builds panels, undo/redo, save/reopen |
| M2 | Geometry, 2D export, headless MCP ✅ | An agent drafts a skirt pattern via MCP and exports a tiled PDF |
| M3 | Flutter + Rust spike, design system, 2D editor ✅ | Draw and edit panels in a polished UI |
| M4–M7 | Simulation, avatar, sewing, materials ✅ (2026-11-15) | A skirt made from scratch, sewn and draped; the same T-shirt in jersey vs denim |
| M8 | 3D → 2D editing tools ✅ (2026-11-15) | Lengthen a hem and take in a seam directly in 3D; the pattern follows |
| M10 | Templates, guided flow, polish → **v0.1** ✅ (2026-11-16) | A first-time user makes a T-shirt in < 10 minutes |
| M9 | glTF export, attached MCP ✅ | An agent edits the garment live in the open app; the result opens in a game engine |
| M11 | Pattern drafting tools ✅ (2026-11-16) | Draw a bodice with the curve tool, set the distance between two points, gather a skirt into a waistband |
| M12 | Drafting tools 2: curve family, cut ✅ (2026-11-16) | Draw a curved piece in one go, cut a bodice along a princess line into two sewn pieces |
| M13 | Pattern interchange: DXF, SVG and PDF ✅ (2026-11-16) | A pattern drawn elsewhere is imported, edited, sewn and exported back |
| M14 | Photorealistic rendering ✅ (2026-11-17) | A path-traced studio image of the draped garment |
| M16 | Zero-copy views on Windows and Linux ✅ (2026-12-09) | The garment drapes as smoothly on Windows and Linux as on macOS |
| M17 | GPU cloth solver ✅ (2026-11-17) | A T-shirt drapes at 60 fps; a dress stays interactive |
| M18 | Trousers and shirt templates ✅ (2026-11-17) | A first-time user makes trousers and a shirt from templates |
| M19 | Layers and multiple garments ✅ (2026-11-19) | A shirt tucked into trousers, each in its own fabric and colour |
| M22 | Grading and sizes ✅ (2026-11-18) | A shirt graded from 36 to 52, each size draped on a matching avatar |
| M25 | Maximized views ✅ (2026-11-18) | The board fills the window, the drape pauses; one click brings both views back |
| M26 | History, editing comfort, feedback on long steps ✅ (2026-11-18) | Jump back ten steps from the history panel; paste two sewn pieces with their seam |
| M27 | Sketching 2: constraints and symmetry ✅ (2026-11-18) | Draw a half bodice against a symmetry axis with fixed dimensions; change one, the shape follows |
| M28 | Parametric patterns ✅ (2026-11-18) | A skirt whose waist is `waist / 4 + 10 mm` redrafts itself on another body |
| M29 | Construction details ✅ (2026-11-18) | A skirt with darts, a pleat and a patch pocket sewn on an internal line |
| M32 | Editor finishing ✅ (2026-11-18) | A patch pocket sewn on its line and a dimension drawn on the board, all with the mouse |
| M23 | Animated avatars ✅ (2026-11-19) | The avatar walks and the garment follows |
| M30 | Production: marker, yardage, tech pack, projector ✅ (2026-11-19) | A graded shirt nested on a 150 cm fabric, its yardage and cost, its tech pack PDF |
| M24 | Fit maps and virtual tape measure ✅ (2026-11-19) | Tight spots show in colour; the ease at the chest is read on the drape |
| M20 | Trims: buttons and zippers ✅ (2026-11-19) | A shirt that buttons and trousers with a fly zipper, draped closed |
| M21 | Textures and prints ✅ (2026-11-19) | A striped shirt whose stripes follow the grainline on every piece |
| M31 | Imported avatars ✅ (2026-11-19) | A body scan in OBJ/glTF is checked, the pieces placed around it and draped |
| M15 | Game-ready export ✅ (2026-11-19) | LODs + baked wrinkle normal maps + skinning, imported in Godot/Unity/Unreal |
| M33 | Body measurements ✅ (2026-11-23) | A project made with four measurements; later its arm length and neck are set, the avatar and a sleeve drafted from `arm_length` follow |
| M34 | Construction details 2 ✅ (2026-11-24) | A cuff gathered by elastic, a topstitched yoke, a collar that stands thanks to its interfacing, a quilted panel |
| M35 | Sketching on the board: the action bar ✅ (2026-11-24) | A half bodice drawn and constrained without the inspector: what fits the selection is offered above the board, one click applies it |
| M36 | Natural motions ✅ (2026-11-25) | The walk looks human: no hop, a supple trunk, relaxed arms |
| M37 | Imported avatars in motion, game export checked ✅ (2026-11-25) | A scanned body walks in its garment; the garment and its motion open in a game engine as exported |
| M38 | Pattern library ✅ (2026-11-25) | In an open project, a jean and a short are added from the library; a skirt saved there from one project is added to another, drafted for its body |
| M39 | Children ✅ (2026-11-26) | A 4-year-old girl's pyjama and a baby's bodysuit, drafted on children's bodies and graded by age |
| M40 | Body scans in PLY and STL ✅ (2026-11-26) | A body scan saved as PLY or STL is imported, checked and draped like an OBJ |
| M41 | Diagnostic report ✅ (2026-11-26) | An agent marks the faces where a drape goes wrong and reads why: stretch, contacts, seam gaps |
| M42 | The user's own HDRI ✅ (2026-11-26) | A photo render lit by an environment the user brings (`.hdr`) |
| M42b | Photo scene ✅ (2026-11-26) | The light's turn and brightness and the lens are set while the 3D view shows the photo as it will be; the scene is saved with the project |
| M43 | Fabric relief: normal and roughness maps ✅ (2026-11-30) | A denim's weave and a satin's sheen show in the 3D view and the photo |
| M44 | Fabric presets from open measurements ✖ (dropped 2026-12-02: no licence for the data) | Presets whose weights and thicknesses come from a published dataset, each value with its source |
| M45 | Self-collision by contacts ⏸ (stopped at its gate 2026-11-30, spec 39) | A folded skirt's layers lie on each other, without the puffy ~8 mm gap |
| M46 | Objects: projects without a body ✅ (2026-11-28) | A cushion drapes round and smooth, stuffed; a tote bag as an object hangs flat, without folds |
| M47 | The body at creation: size, silhouette, height ✅ (2026-11-28) | A project made for a women's 38 pear shape, 1.60 m; its size range starts around its own size |
| M48 | Sizes and units of the user's region ✅ 2026-11-28 (step 1: sizes, body measurements; step 2: every length) | A user in the US sees a 6 for the 38 and measurements in inches; every length of the app follows (step 2) |
| M49 | Pattern files (.r3dp), spec 41 ✅ (2026-11-30) | A library pattern exports as a .r3dp a pattern shop reads (name, kind, fabric, colour, sizes, yardage, a picture of the pieces) and the app imports back |
| M50 | Untangling the drape, spec 42 ✅ (2026-12-02) | A hoodie drapes without its hood and sleeves crumpled through themselves; Untangle frees cloth pulled through itself |
| M51 | A drape robustness corpus, spec 43 ✅ (2026-12-02) | Hundreds of varied open patterns drape headless on our bodies; the diagnostic report flags the ones that go wrong |
| M52 | Pattern refitting to a body | A pattern made for one body is altered for a scanned body: the pieces change so the drape fits as it did |
| M53 | Project versions ✅ (2026-12-03) | Before trying a new collar, the user saves a version "before the collar"; the list shows it with its date, and one click brings the project back to it |
| M54 | Panning the 3D view ✅ (2026-12-03) | Right-drag slides the view down to a trouser hem by the feet, zoomed in; a button puts back the default framing |
| M55 | Fitting and arranging the board ✅ (2026-12-03) | One button shows every piece on the board; another lays them out neatly in a square, the window's shape or an A4 page |
| M56 | Flared pieces start as cones, spec 45 ✅ (2026-12-03) | A circle skirt starts around the waist in folds, clear of the hands; the corpus's dresses of flounces drape instead of being thrown up |
| M57 | Sleeves of several pieces start as one tube, spec 46 ✅ (2026-12-04) | A sleeve cut in a front and a back starts round the arm as one tube, its cuff under its hem; on the corpus, seams open at a sleeve or a cuff on 13 patterns instead of 21 |
| M58 | A waist that holds, spec 53 ✅ (2026-12-09: closed seams welded; a waist ring under load moves to M65) | Skirts and trousers without a fitted waist stay on the hips |
| M59 | Self-crossings in the corpus report, spec 43 (done 2026-12-04) | Each corpus row says how much cloth went through itself |
| M60 | The online pattern library, spec 47 (done 2026-12-04, released in v26.12.4; catalogue of 8 patterns on the site) | The library's Online tab lists the site's patterns; one click adds the Robe Asym to the project, and it stays in My patterns offline |
| M61 | Self-collision 2: pieces that start apart, spec 48 ⏸ (closed 2026-12-07: step 1 and two fixes kept; steps 2–3 measured, may come back in this or another form) | A folded skirt's layers lie 3 mm apart and a hoodie drapes with no cloth through itself, its seams closed, at a cost mid-range PCs can take |
| M62 | The user's own fabric, measured, spec 49 (done 2026-12-07) | A denim measured at home with a scale, a ruler, weights and a table edge becomes a fabric that drapes like the sample |
| M63 | Spanish, Italian and Chinese, spec 50 (done 2026-12-07; translations to reread by native speakers) | A user picks Español, Italiano or 中文 in the language menu; every screen, error and number of the app reads in that language, nothing cut off or missing |
| M64 | In the app stores and package managers, spec 55 (step 1 done 2026-12-09; on AppImageHub since 2026-12-11; winget submitted, awaiting review; Flathub and Homebrew paused 2026-12-10) | A user installs Rustle3D with `winget install`, `brew install --cask`, from Flathub or AppImageHub, and gets each new version the usual way |
| M65 | Cloth that holds without folding through itself, spec 57 (done 2026-12-11: woven cloth stiffer while sewn; the sliding left is mostly physical; the hoodie's hood fixed 2026-12-14) | Trousers stay on the hips and a hoodie drapes with no cloth through itself, as many crossings as before M58 or fewer |
| M66 | Drawing pieces with ease, spec 56 (done 2026-12-10) | A yoke drawn with Line and Curve lines up with the other pieces' corners, takes a typed length, an arc dragged from a corner, closes on its first point and keeps its level sides when a corner is dragged |
| M67 | Underwear on the avatar, spec 58 (done 2026-12-11) | A dress shown on a body in a skin tone has charcoal underwear under it; one button in the 3D view takes it off |
| M68 | The garment in the usual 3D programs, spec 59 (2026-12-12: one dialog with the body, USD, STL, and FBX through the user's Blender and the simulated cloth in USD done; the skeleton in USD next, if Maya and 3ds Max read it) | A dress on its body, exported with the default settings, opens in Blender, Maya, 3ds Max and Unreal with its colours; its cloth moves as simulated in USD |
| M69 | Complex outfits stay fluid (step 1 done 2026-12-15: the ball gown hangs in place at 32 ms a frame, much more fluid in the app for the maintainer) | An outfit of several garments with pockets, trims and layers drapes and is worked on without the frame rate dropping |
| M70 | Show or hide a garment in the 3D view, spec 60 (done 2026-12-15; photos and exports still show a hidden garment: open question) | In a ball gown, the overskirts are hidden with one click to put the dress under them back in place or look at its details; hidden, they still drape and touch the others, and show again where they hang |
| M71 | The body's appearance on a side of its own, spec 61 (done 2026-12-15) | In the Body panel, Appearance opens a side for the skin, the hair and the underwear; the hairstyles are pictures of the body's own head in the colour chosen; 42 hairstyles in four groups (MakeHuman community packs, CC0 and CC-BY); the braid has no black patches |
| M72 | Several faces for the avatar, spec 62 (done 2026-12-15; not seen in the app yet) | In the appearance side, twelve faces drawn on the body's own head (MakeHuman CC0 targets, our own mixes, chosen by the maintainer); one click gives the body another face, its measurements unchanged |
| M73 | A sound cloth engine (done 2026-12-18) | On the templates and the corpus: no cloth through itself or another garment at rest, no whip at the start, a circle skirt's band held at the waist (about 3 %), the GPU frame time at most 15 % over today's |
| M74 | Trial: contacts that cannot cross, by Divide and Truncate (stopped 2026-12-18 at its first measure: at most 8 % of the crossings on the CPU and 17 % on the GPU are born after the sewing, physics.md) | After the sewing, no cloth goes through itself on the circle skirt, the hoodie and the ball gown, within a frame time fixed before starting |
| M76 | Cloth that folds and moves like cloth (physics.md, "Buckling", "Air") | Robe Asym without a knot at rest, after a pull and after a walk; a bare silk curtain hangs in folds; a sheet let go swings under 25° past the vertical; tight leggings stay where they are put on; no exception per fabric or garment |
| M77 | A drape that blows up stops, spec 74 (steps 1 and 2 done 2026-12-28, app try pending; step 3 waits for the agent's project) | A pin placed far from the cloth is refused and named before the drape starts; a drape that blows up stops and says which piece gave way |
| M78 | Colour in the app, fabric and colour per piece, done 2026-12-21, spec 65 (a garment's main cloth and named contrast ones) | A shirt gets its colour from the garment's card, and its collar and cuffs another fabric |
| M79 | Several layers sewn on one edge, spec 68 (done 2026-12-21, tried by the maintainer 2026-12-22) | A neckline sewn with its facing and its lining in the same seam, draped closed |
| M80 | Grade rule tables (`.rul`) with DXF-AAMA | A graded shirt goes out as a DXF and its `.rul` and comes back with the same sizes |
| M81 | An image placed on a piece, spec 66 (done 2026-12-21, tried by the maintainer 2026-12-22) | A logo is put on a T-shirt's chest, moved and scaled on the board, and shows in 3D, in photos and in the exports |
| M82 | Small drafting tools, spec 64 (done 2026-12-21, tried by the maintainer 2026-12-22) | Cut without sewing, duplicate, a row of pleats, an offset line, a plain grey 3D view |
| M83 | Freeze a piece, slash and spread | A draped bodice is frozen while the skirt is worked on; a skirt panel is slashed and spread into a flare |
| M84 | The right panel, redesigned, spec 63 (2026-12-21: done and tuned after the maintainer's first try; lighting up the picked garment in 3D left for later) | In an outfit of five garments, the list stays in view while a piece is set; any option is reached without scrolling past the other garments |
| M85 | Bustier template, with boning | A strapless sweetheart bustier drapes and stays up without straps or pins |
| M86 | Volume under a skirt | A petticoat or a hoop holds a ball gown's skirt away from the legs, at rest and walking |
| M87 | Flounces, straps, bias bindings, spec 69 (approved 2026-12-22, revised after a critical review; all four steps done and tried by the maintainer 2026-12-22) | A flounce, a strap or a binding is made from the edge it goes on, already sewn and placed |
| M88 | Necklines in the templates, spec 67 (done 2026-12-21, tried by the maintainer 2026-12-22) | A T-shirt or a dress is made with a round, V, square or sweetheart neckline, at the depth given |
| M89 | Lace | A lace overlay shows the body through its motif, in 3D and in photos |
| M90 | Picking from a tool's dialog, spec 71 (done 2026-12-22, to be tried by the maintainer) | Binding is opened with nothing picked, two edges are clicked while its dialog is open, the count follows, its cross empties it and greys the Add button |
| M91 | Dialogs that can be moved, spec 70 (done 2026-12-22, to be tried by the maintainer) | The Binding dialog is dragged by its title off the edge it hid, and that edge is clicked while the dialog stays open |
| M92 | Grading garments drawn by hand, spec 72 (approved and done 2026-12-23, to be tried by the maintainer) | An asymmetric dress drawn in 40 is graded 38 to 48 in one click and closes in every size |
| M93 | Fixes from the agent's outfit tests (done 2026-12-24, to be tried by the maintainer) | The hair changes colour and the drape stays; a beret that falls is named |

M90 and M91 are done and to be tried by the maintainer (2026-12-22). M78, M79, M81, M82, M84, M87
and M88 tried by the maintainer: small adjustments will come later as
change requests, nothing blocks. To decide: the 2026-12-15 test report's small fixes, M68 (the
skeleton in USD, spec 59 step 4, once tried in Maya or 3ds Max), M52 and
the rest of M77 to M89, planned below.

## Planned milestones (proposed 2026-11-26)

- **M40 — Body scans in PLY and STL**: PLY (ASCII and binary) and STL
  (ASCII and binary) read like OBJ (spec 27): the up axis detected,
  colours and normals ignored. No FBX: it is a closed format whose
  readers come from reverse engineering (CLAUDE.md §1); the user guide
  explains how to convert one to GLB with Blender.
- **M41 — Diagnostic report**: a command (CLI and MCP) that reports on
  the marked faces of a drape, or the worst ones: stretch and area per
  face, nearby contacts, seam gaps, the most strained faces, with the
  project and its drape state for replay.
- **M42 — The user's own HDRI**: an environment map in Radiance `.hdr`
  lights the photo render (spec 14), next to the three built-in
  studios; a default set under CC0 (e.g. Poly Haven). OpenEXR later.
- **M42b — Photo scene** (from the maintainer's use of M42): the photo
  set up with a live path-traced preview in the 3D view, a lens (focal
  length), the light's turn and brightness for the studios too, saved
  in the project (schema v28) and used by `render_photo` (spec 35).
- **M43 — Fabric relief**: normal and roughness maps for fabrics,
  alongside the colour texture (spec 25), in the 3D view, the photo
  render and the glTF export. Spec 40 (2026-11-30): the default set is
  drawn by our code (plain, twill, satin, knit at real thread counts)
  instead of a downloaded CC0 set; the user's own maps are read too.
  Done 2026-11-30.
- **M44 — Fabric presets from open measurements**: weights and
  thicknesses from published fabric datasets (e.g. the MIT Fabric
  Properties Dataset, Bouman et al., ICCV 2013), each value with its
  source. First check that the data's licence allows commercial use;
  without it, the milestone is dropped. **Dropped 2026-12-02**: the MIT
  Fabric Properties Dataset (30 fabrics, measured bending stiffness and
  area weight) states no licence on its page, and only the paper's
  record carries one (CC BY-NC-SA 4.0); no other open dataset of
  measured fabrics was found (Zenodo holds a single knit's tensile
  curves and reviews). The presets keep their usual weights from
  general textile knowledge. To reopen if such data appears under an
  open licence; calibration from the user's own measurements is M62.
- **M45 — Self-collision by contacts** (Offset Geometric Contact, Chen
  et al., SIGGRAPH 2025): point–triangle and edge–edge contacts with a
  no-crossing guarantee, instead of the particle spheres whose layers
  stay up to ~8 mm apart (physics.md §5), on the CPU and the GPU.
  Reimplemented from the paper. Spec 39 (2026-11-30): within a garment
  only, kept on XPBD, a CPU prototype as go/no-go gate. **Stopped at the
  gate** (spec 39, Status): fine on sheets, but our drapes start with
  pieces overlapping where they are sewn, and the cost on garments was
  too high for mid-range PCs. Needs a drape that starts untangled first.

Proposed 2026-12-02 by the maintainer, from a reading list of public
papers (ETH Zurich IGL):

- **M51 — A drape robustness corpus**: a local test bench that drapes
  a few hundred varied sewing patterns from GarmentCodeData
  (Korosteleva et al., ECCV 2024; data CC BY 4.0, GarmentCode code MIT)
  on our MakeHuman bodies, headless, and runs the diagnostic report
  (M41) on each: crossings, open seams, stretch, NaN. Only the patterns
  are used: the dataset's bodies come from a CAESAR-based model whose
  terms are unchecked, so they are neither used nor shipped. The
  patterns stay out of the repo unless their attribution is handled
  (`THIRD_PARTY_NOTICES.md`). Reading GarmentCode's JSON pattern format
  (open, documented, MIT) is the first step; an import of it in the app
  can follow if it proves useful.
- **M52 — Pattern refitting to a body**: a pattern drafted for one body
  is altered for another (a scan, M31): the pieces' outlines change so
  the drape keeps its fit and ease, giving a real altered pattern, not
  only a stretched drape. From the papers "Dress Anyone: Automatic
  Physically-Based Garment Pattern Refitting" (Chen et al., SCA 2025)
  and "Digital Garment Alteration" (Eggler et al., Pacific Graphics
  2024); neither publishes code, we reimplement from the papers. A spec
  first, with a go/no-go gate on cost. Spec 54 proposed 2026-12-08:
  a target drape carried to the new body, then a simulate-and-flatten
  loop (Bartle et al., SIGGRAPH 2016) under smooth per-piece
  deformations; gate on the T-shirt, skirt and shirt, 60 s on the GPU.

Proposed 2026-12-03 by the maintainer:

- **M53 — Project versions**: the project is saved as you work and
  that stays; on top of it the user saves a version when they choose,
  named (a date by default), lists the versions and goes back to one.
  Going back first keeps the current state as a version too, so
  nothing is lost. The undo history (M26) is per session and stays as
  it is. To decide in the spec: what a version holds (the pattern and
  the body, not the drape cache), where it lives in the project folder
  (plain JSON, so it works with version control), a command for agents
  (save, list, restore), and how a version older than the schema is
  migrated. Done 2026-12-03 (spec 44: `versions/<id>/` with the
  project file as saved and `version.json`; `version.save`, `.list`,
  `.restore`; Versions beside the project's name).
- **M54 — Panning the 3D view**: holding the right button and dragging
  slides the view (the point it turns around moves with it), so the
  user can zoom in on a hem by the feet or a cuff; today the view only
  turns about the body and zooms towards its middle. A button,
  proposed at the bottom of the view, puts back the default framing
  (the keys 1–4 keep their views). The right button is unused in the
  3D view today; a trackpad needs its own gesture (two-finger drag with
  a modifier, to choose in the spec). Done 2026-12-03 (spec 12: right or
  middle drag, ⇧ + two fingers, Frame the body again; the view still
  turns about the body after a slide, at the maintainer's request).
- **M55 — Fitting and arranging the board**: two buttons, proposed at
  the bottom of the pattern board. **Fit** zooms and pans the board so
  every piece shows, with a margin. **Arrange** lays the pieces out
  without overlap, in rows, as tight as possible within a shape chosen
  by the user: a square, the window's shape or an A4 page (portrait or
  landscape); it moves pieces on the board only (since 2026-12-02 their
  place on the board no longer changes the drape) and is one undoable
  command. The PDF export's row layout (pieces laid out for print)
  may serve as a start. Done 2026-12-03 (`pattern.arrange`, spec 01).

Proposed 2026-12-03 by the maintainer, from the corpus's first run
(M51, open points below); each is checked by running the corpus again
on the same 100 patterns (35 clean today):

- **M56 — Seams far apart at the start**: two long dresses of stacked
  ruffles start with seams 20–40 cm apart; the solver throws them up
  (strain 3000 % after one frame). They must sew and drape without
  blowing up. A drape that starts untangled is also what M45 waits for.
  Done 2026-12-03 as **Flared pieces start as cones** (spec 45): the
  flounces are ring sectors, started on the cylinder with their ends
  57 cm under the floor and their seams 4 m apart, and the floor threw
  the cloth up at 170 m/s. The floor no longer gives cloth the speed of
  its push, and a piece whose top is an arc (a circle skirt, a flounce)
  starts on its cone, fluted past 30°. Our own circle skirt (Shapes)
  started the same way.
- **M57 — Sleeves that close**: the most frequent problem (41 of 100
  with a seam open over 10 mm), under the arm, at the armhole and the
  cuffs; flared and puffed sleeves start as a wing beside the arm.
  Done 2026-12-04 (spec 46): the wing was each half of a sleeve wrapped
  as a whole turn of its own; the pieces of a sleeve now share the turn
  and its cuff starts under its hem. 47 clean of 100 (39). Open points:
  tops with one bare shoulder (that sleeve pulled into a rope, 4
  patterns), the shoulder tip 10–23 mm open on 3.
- **M58 — A waist that holds**: 19 of 100 slid down the body (skirts
  and trousers without a fitted waist), the weak hold also seen on our
  templates (open points of M12, M18, M22).
  Done 2026-12-09 (spec 53): the stiff seams, solved after the
  membranes, stretched the waist again at every substep; closed seams
  are now welded into one particle. Corpus: 12 sliding (16), 23 seams
  open (29), 39 clean (38), same cost. Open: a waist ring under load
  stays about 10 % long with one membrane pass (M65).
- **M59 — Self-crossings in the corpus report**: M50's measure of
  cloth pulled through itself in each row, which the diagnostic report
  cannot give today (it does not build the drape's model). It measures
  what M50 untangles and whether M45 is worth taking up again.

Proposed 2026-12-04 by the maintainer:

- **M61 — Self-collision 2: pieces that start apart**: M45 (spec 39)
  taken up again where it stopped. Its prototype failed because our
  pieces start overlapping where they are sewn (418 crossings on an
  A-line skirt), so OGC's bounds either held the seams 3–15 cm open or
  came too late. Three changes, all within OGC's own assumption that
  the cloth starts separated (Chen et al. 2025, §3.7): the pieces
  start clear of the body (about 8 mm) and of each other (about 6 mm),
  with no crossing; the seams pull them together with a stiffness
  raised in a few stages; contacts between points joined by the same
  seam are ignored near that seam, so contacts no longer hold seams
  open. A spec first, with spec 39's go/no-go gate again: no crossing
  after sewing on the T-shirt and the hoodie (M59's measure, and on the
  corpus), the default shirt's fronts lapped in order down to the hem
  (today the lower one shows through below the last button), seams
  closed, and the cost measured on the GPU against
  today's drape. Reimplemented from the paper; the cost is what
  decides.
- **M62 — The user's own fabric, measured**: what M44 could not do
  with published data, the user does with their own sample. Workshop
  tests with a scale, a ruler or caliper, weights and a table edge:
  area weight (a weighed square), thickness, stretch of strips cut on
  the warp, the weft and the bias under a few loads, bending by
  Peirce's cantilever (a strip pushed over an edge until it bends to a
  set angle), friction on a tilted board (optional). The readings are
  typed in the fabric panel (and given by a command for agents); the
  fabric's parameters are then fitted by running the same tests in our
  solver, at the app's mesh size, so the result does not depend on how
  our model is written. Sources: F. T. Peirce, "The 'handle' of cloth
  as a measurable quantity", J. Textile Inst. 21, 1930; S. Kawabata,
  The Standardization and Analysis of Hand Evaluation, 1980 (KES);
  CSIRO's FAST (Fabric Assurance by Simple Testing) papers; general
  textile knowledge. Clean room: the spec comes from these sources
  only.

Proposed 2026-12-07 by the maintainer:

- **M63 — Spanish and Chinese** (Italian added by the maintainer the
  same day; done 2026-12-07, spec 50): two more UI languages beside English
  and French (docs/architecture.md §7.7: the code is ready for more).
  `app_es.arb` and `app_zh.arb` translate the whole catalogue (about
  1 240 messages, with the core errors of `i18n.dart`), and both are
  offered in the language menu, named in themselves. A test checks
  that every catalogue has every key of `app_en.arb`. Decided with the
  maintainer (2026-12-07):
  - simplified Chinese (`zh-Hans`) and a neutral Spanish (`es`) for
    Spain and Latin America;
  - Chinese characters from a bundled open font, Noto Sans SC (SIL OFL
    1.1, as Manrope; in `THIRD_PARTY_NOTICES.md`), whole and variable,
    as Manrope's fallback in every language (a Chinese piece name shows
    in English too), not the system's fonts: Linux often has none, a
    Windows outside China may fall back on a Japanese font (Han
    unification), and metrics and weights would differ from machine to
    machine, so screens could not be checked. Its size in the packages
    (about 10 MB) is measured in the spec; no subset, so rare
    characters in user names still show;
  - the user guide stays in English (and French) for now;
  - translations drafted by us, reread by a native speaker before the
    release if possible.
  Also in the milestone: Spanish runs about a quarter longer than
  English, so the action bar, the inspector, menus and dialogs are
  captured in each language and checked for text cut off or
  overflowing; numbers take the decimal comma in Spanish, the point in
  Chinese (the locale formatting already in place).
  Not in this milestone: Chinese garment sizes (GB/T 1335, e.g.
  160/84A) in the size systems of M48.

Proposed 2026-12-09 by the maintainer:

- **M64 — In the app stores and package managers**: Rustle3D listed on
  AppImageHub, Flathub, winget and Homebrew (cask), each new release
  reaching them without hand work. The packaging files and the release
  workflow live in this repo; the site's download page then shows each
  install command (rustle3dweb, with the maintainer's OK). What each
  needs, to check against their current rules before starting:
  - Linux, both: an AppStream metainfo file (id `com.rustle3d.Rustle3D`,
    description, screenshots, releases), a `.desktop` file and icons.
  - AppImageHub: an AppImage built by `scripts/release.sh` beside the
    `.tar.gz`, then a pull request to AppImageHub's catalogue pointing
    at the latest release.
  - Flathub: a manifest built from source on Flathub's builders, offline
    (the Rust crates vendored, the Flutter SDK as a source), in a
    `flathub/com.rustle3d.Rustle3D` repo, the app id's domain verified;
    each release updates the manifest (pull request on that repo).
  - winget: a manifest (installer URL, SHA-256, Inno Setup's silent
    switches) sent to `microsoft/winget-pkgs` at each release, from the
    release workflow (e.g. `wingetcreate`).
  - Homebrew cask: a cask in `Homebrew/homebrew-cask` (the universal
    `.dmg`), bumped at each release. Homebrew is dropping casks that
    fail Gatekeeper, and asks for some notability: likely the
    Developer ID signing and notarization first.
  Step 1 (2026-12-09, spec 55): the Linux app id becomes
  `com.rustle3d.Rustle3D` (its support folder moved at first launch);
  desktop entry, metainfo and icon in `packaging/linux`; an AppImage with
  update information in each release (Linux built on Ubuntu 22.04);
  winget manifests sent by the release workflow once `WINGET_TOKEN` is
  set. Left to the maintainer: the AppImageHub pull request (merged
  2026-12-11), the winget token, the site's page. Checked against the rules: Flathub forbids
  AI-written manifests and AI-opened submissions, so its manifest is the
  maintainer's to write (or Flathub dropped); homebrew/cask refuses apps
  failing Gatekeeper and asks 75 stars, so a cask waits for notarization,
  or goes to a tap of our own. Both paused by the maintainer
  (2026-12-10).
- **GitHub page** (done 2026-12-09): download buttons for Windows,
  macOS and Linux at the top of the README, pointing at the latest
  release's packages under names without the version (the release
  workflow adds those copies); topics to set by hand in the
  repository's About (`gh` is not used here).
- **M66 — Drawing pieces with ease** (maintainer, 2026-12-10: drawing
  a piece was not pleasant in use; the ease of a mechanical CAD
  sketcher wanted): Line (replacing Polygon) and Curve on one outline,
  the pointer drawn to the outline's points, dotted lines level or
  upright with the corners passed over, square and parallel edges,
  length and angle shown and typed with Tab, Backspace, tangent arcs,
  the closing shown, and the constraints the drawing showed kept on the
  piece (spec 56).
- **M65 — Cloth that holds without folding through itself**: two open
  points of M58 that turned out to be one. A waist ring under load (a
  trousers' waist on the hips, held by the body and the garment's
  weight) stays about 10 % longer than on the pattern: one Gauss–Seidel
  membrane pass a substep does not bring a ring of a hundred triangles
  back. Every change tried that holds it (a second pass, a pass in
  tension only, a rigid stretch limit, stiffer bending while sewing)
  also made the cloth fold through itself while it is sewn: the
  corpus's median crossings per garment went from 26 (38 with the
  welds) to 50–60. The maintainer's leads: cloth stiffer while it is
  sewn (bending ×10 over 0.3 s brought the crossings back to 29 but cut
  a shirt into the body), and fabrics that may be too thin or too soft
  (to check). Measurements in docs/physics.md, "Welded seams"; the
  tried code is kept as a patch outside the repo, to redo cleanly.
  Done 2026-12-11 (spec 57): the trousers still sliding drop to where
  the body is as wide as their waist (physical); the crossings lay in
  tight folds made while the seams pull the garment shut, which
  untangling no longer undid. Woven cloth now bends twelve times stiffer
  while it is sewn, then eases back to its own. The hoodie's
  ~50 crossings left were its hood's start, fixed 2026-12-14 (3 on
  average, docs/physics.md §5).

- **M67 — Underwear on the avatar** (maintainer, 2026-12-11: the
  bodies in a skin tone are naked under the cloth): briefs, boxers and
  a bra painted on the skin, chosen by the body (a bra from 11 for
  girls), in six colours, charcoal by default; a switch in the Body
  panel and a button in the 3D view's bar show or hide them; nothing
  changes in the drape (spec 58).

- **M68 — The garment in the usual 3D programs** (maintainer,
  2026-12-12: FBX, OBJ, STL, USD and glTF; a test in Blender brought the
  garment in without its body): one export dialog with the body ticked,
  STL, OpenUSD, the simulated cloth in USD, and FBX converted by the
  user's own Blender (spec 59).

- **M69 — Complex outfits stay fluid** (maintainer, 2026-12-14: as soon
  as the outfit gets a little complex, the frames per second drop and
  the simulation becomes hard to use). Measure first: a few reference
  outfits (the maintainer's own if possible, a layered one, a smocked
  one), on a strong and on a weak GPU, each frame split into the solver
  step, self-collision, contacts between garments, untangling and
  drawing, to see which one grows with what (particles, layers,
  details). Known so far: a shirt and trousers (5 052 particles) step in
  13.9 ms on an RTX 2080, more than half of it contacts between garments
  (physics.md §7), and draws share that GPU. Leads, to weigh against the
  measurements: a spatial hash of its own for self-collision, contacts
  looked for less often, a coarser cloth while working and a fine one at
  rest or for photos, garments at rest put to sleep, frames drawn at a
  steady rate whatever the solver does. Set a target (outfit, GPU,
  frames per second) before optimising; no loss on the drape corpus.
  Step 1 (2026-12-15): the maintainer's ball gown (five garments) took
  2 to 4 s a frame and flew up in a knot; it hangs in place at 32 ms a
  frame on an RTX 2080 (physics.md §5 and §7). Left: the first 0.6 s
  (78 to 150 ms a frame), the body's preparation (one core, several
  seconds), a weak GPU, a smocked outfit, the drawing. On a MacBook Pro
  M5 Pro the maintainer found it faster still than on the RTX 2080
  (2026-12-15).

- **M70 — Show or hide a garment in the 3D view** (maintainer,
  2026-12-15): a show/hide toggle per garment in the 3D view, to reach
  a garment under others (put it back in place, look at its details).
  Not the same as taking a garment out of the drape (v26 `draped`): a
  hidden garment is only not drawn, and maybe not picked; it keeps
  draping and touching the others. Decided by the maintainer
  (2026-12-15): hidden only for the session (not saved in the project);
  the eye stays on a folded card. Done 2026-12-15 (spec 60): the eye on
  each garment card, not drawn nor picked in the 3D view; not seen on
  screen by the maintainer yet. Open question: photos and exports
  still show a hidden garment (leaving it out needs a parameter on
  those commands, since the hiding is not in the document).

- **M71 — The body's appearance on a side of its own** (maintainer,
  2026-12-15): the Body panel keeps the measurements; Appearance opens
  a side on its right for the skin, the hair and the underwear, which
  must be intuitive; a preview of each hairstyle (a grid of pictures
  drawn by the app with the body, skin and colour of the project); the
  braid's dark patches fixed with it. Done 2026-12-15 (spec 61), tried
  in the app. Then more hairstyles: 32 from the MakeHuman community's
  packs, chosen from a contact sheet, in four groups (short, bob, long,
  tied up), the archives pinned and mirrored in the release `makehuman`
  of `jbm-home/rustle3d-resources`; not seen in the app yet.

- **M72 — Several faces for the avatar** (maintainer, 2026-12-15):
  several faces on the same principle as the hairstyles, the same
  slight smile for all. A prototype's contact sheets, sorted by
  averageness, facial proportions and dimorphism; the maintainer kept
  all thirteen (face 6 for men, 13 for women). Done 2026-12-15 (spec
  62): `face-NN` targets in the body pack, `avatar.set_face` (schema
  v39), the Face pictures in the appearance side, the measurements
  unchanged. Not seen in the app yet. To do by the maintainer: upload
  `target/makehuman-data-a8bc2d54-2.zip` to the release `makehuman`
  of `jbm-home/rustle3d-resources` (its README and SHA256SUMS updated
  locally).

- **M73 — A sound cloth engine** (first "a solver that holds stiff cloth"; decided with the
  maintainer 2026-12-15, after the ball gown of the 2026-12-15 test
  report fell): woven cloth in tension is not held by the solver. One
  Gauss–Seidel membrane pass a substep cannot bring a ring of cloth
  under load back to its length, whatever the fabric: a silk waistband
  cut at 93 % of the waist ends stretched 27 % on average (silk locks
  up near 3 %) and 5 to 11 cm down the hips, and ten times the silk's
  stiffness changes nothing (iteration-bound, not material-bound). It
  is M65's "waist ring under load", and most of the solver's
  compensations (welded seams, stiffer while sewn, friction on seams
  and elastics) work around it. A converged solver would also undo the
  violent start: a band that cannot stretch past 3 % cannot stay on
  hips wider than it, the body pushes it back up to the waist. The
  stretch limits tried in M65 failed because stiffness was added on top
  of an unconverged solve (the cloth folded through itself while sewn),
  not because a converged solve would.
  - **Step 1, spike** (CPU, outside the backends): prototype a solver
    that converges on stiff cloth, first candidate Vertex Block Descent
    (Chen, Liu, Yang, Yuksel, SIGGRAPH 2024; check the paper before
    relying on it), against XPBD on: the built-in circle skirt at 104 cm
    on the 168 cm women's body (bust 100, waist 74, hips 100), the
    joggers and trousers on the hips, the T-shirt at rest, the hoodie,
    and the corpus (spec 43). Gate: band strain about 3 %, no more
    crossings or open seams than today, a frame time the GPU can
    afford.
  - **Step 2, if the gate passes**: the new solve on both backends,
    the compensations it makes useless removed (no stacked fixes),
    docs/physics.md rewritten where it changes, a change-log entry in
    docs/architecture.md. If it fails, the measurements go to
    docs/physics.md and we choose again.
  - **Step 1 done 2026-12-15, gate not passed** (docs/physics.md,
    "Holding stiff cloth: the M73 spike"; code on the local branch
    `m73-spike`). Four membrane passes a substep hold the band at
    +3.2 % (today +13.9 %, 10 cm down), +32 % on the GPU, but the
    corpus's crossings double (3 453 → 4 594 to 6 627) and clean
    patterns fall 42 → 37. The VBD prototype (membranes and bending
    only) was unstable on garments; a fair VBD needs contacts and
    friction as energies, a new solver. The gate's 93 % band cannot
    meet 3 %: at the waist it needs about 10 % (1/0.93 plus the skin
    margin); the 100 % band of the template is the meaningful case.
    Options offered then: (a) the converged solve plus a start that
    closes without crossing, (b) a full VBD with energy contacts,
    (c) fix the circle skirt's start pose alone.
  - **Refocused 2026-12-16 by the maintainer**: none of (a), (b), (c).
    Cloth crossing and passing through itself must go, not be
    tolerated; the start's whip and the fabric's behaviour cause
    trouble too; performance cannot be given away. These faults are
    linked and come from the engine, and there are surely causes we do
    not know yet: study them seriously before choosing a fix. M73
    becomes "a sound cloth engine" (gate in the table above).
    What we know of the causes so far (docs/physics.md):
    - Contacts cannot rule out crossings: self-collision is spheres on
      the particles (gaps between them, no side, no edge–edge, no
      motion check between substeps); crossings are undone afterwards
      (M50 untangling), not prevented.
    - The start injects energy: start poses stretched up to ×4 (hood,
      the circle skirt's band +9.9 %, edges +360 % on a band over a
      circle skirt), seams that snap shut within a substep (up to
      20–35 m/s) and pull pieces through the body and each other.
    - The solve does not converge on stiff cloth (one sweep a substep,
      iteration-bound): bands stretch 14–27 %; converging it alone
      doubles the crossings, because the whip and the closing then fold
      stiff cloth through itself.
    - Compensations stacked on these (welded seams M58, stiffer while
      sewn M65, friction on seams and elastics, the untangling, the
      settling damping): each may hide or cause faults of its own.
    - The CPU and GPU part ways on violent starts (the bustier).
  - **Step 2, the study** (no fix kept in this step): one bench of
    scenes and measures that every later change is judged on (the
    templates, the 2026-12-15 ball gown, the corpus; CPU and GPU), and
    for each fault its measured causes, ranked:
    - Crossings: when each is born (in the start pose, while sewing,
      at rest, while moving), where (seam, fold, layer, between
      garments), how (moved further than a particle's radius in a
      substep, through a gap between spheres, pushed by a seam, a
      contact or the untangling), and whether it lasts.
    - The whip: energy and speed per frame in the first second, and
      where they come from (start stretch, seams closing, contacts,
      gravity ramp); what a start that adds no speed would give
      (positions corrected without velocity, as pre-stabilization in
      Macklin et al. 2014; rest lengths relaxing from the start pose).
    - The fabric: strain, bending and sag measured against simple
      physical tests (cantilever, drape coefficient, a band under
      load) at today's step count; where convergence is lost.
    - The compensations: each turned off in turn on the bench, kept
      only if it still earns its place.
    - Cost: time per phase on CPU and GPU, what the 30 substeps buy.
    - Papers for the end state, read before choosing (clean-room:
      papers only): intersection-free contacts at a GPU price
      (codimensional IPC, Li et al. 2021; Offset Geometric Contact,
      Chen et al. 2025, and why M45 stopped; continuous collision
      checks), stiff solves (Augmented VBD, Giles et al. 2025; strain
      limiting; multigrid or hierarchical PBD), untangling (Volino and
      Magnenat-Thalmann 2006; Ye et al. 2017).
    Output: a diagnosis section in docs/physics.md and one engine plan
    with its own steps and gates, chosen with the maintainer.
    Done 2026-12-16 (docs/physics.md, "The engine's faults"; the probes
    on the local branch `m73-study`): the crossings come from the
    start's whip moving cloth faster than the self-contact pairs are
    refreshed (once a frame), from the repulsion pushing slanted layers
    through, and from start poses already crossed (the corpus); woven
    cloth stretches 30 times its fabric (one sweep), bends 1.1 to 3.3
    times too stiff. A quasi-static sewing plus pairs gathered again
    when the cloth has moved 5 mm: no template crosses itself at rest,
    the 14 corpus patterns 1 086 → 110 crossings, CPU time unchanged.
    Proposed: plan A (mend XPBD, six gated steps), plan B (contacts
    that cannot cross) only after it. Plan A chosen by the maintainer
    2026-12-16, steps 1 and 2 first.
  - **Step 3 and on**: the plan chosen, on both backends, the
    compensations it makes useless removed. On the branch
    `m73-plan-a` (pushed, not merged), 2026-12-17: plan A steps 1–2
    (quiet sewing, fresh pairs), 4 (converged membranes: 60 substeps,
    velocity from the prediction, hinges at a plate's stiffness, every
    fabric stiffer while sewn) and 5 (the GPU's soft hinges at once,
    untangling until what is left lasts). Full corpus against main:
    crossings 3 453 → 309, slid 17 → 9, seams open 26 → 17; CPU about
    ×1.7, GPU about +20 % over main on the templates (T-shirt 7.5 →
    8.8 ms), the M69 gown 48.5 → 81.6 ms (12 fps, the maintainer's
    floor is 10). Left: the GPU bodysuit's crossings after untangling
    (self-collision pushes), welded armpit points that jitter at rest
    ("not settled" 34 → 47), the waist landmark about 6 cm low, then
    step 3 (start pose) and 6 (between garments) if still needed.
    Details: docs/physics.md, "Converged membranes".
  - **Test 2026-12-17, walking then standing still** (maintainer, project
    DemoProm: leggings, a cotton dress, three circle-skirt veils in tulle,
    tulle and organza): the drape is good, but after two walk cycles,
    back to standing with the simulation on, the veils fly up, go through
    each other and end in a ball that never settles. Reproduced headless
    on the GPU (the app's backend): no crossing after the drape, 34 585 at
    the end of the walk, millions after; not caused by the stop (walking
    on, or not restarting the untangling, gives the same). Cause: contact
    candidates go stale while cloth moves fast. The GPU checks whether
    the cloth moved 5 mm only every 5th substep (the CPU every substep),
    for self-collision and between garments alike. Checking both every
    substep: the walk ends with 0 crossings, the bodysuit's 22 go to 0,
    the templates cost 10–15 % more, but DemoProm goes 80 → 180 ms a frame
    (one moving particle rebuilds the whole scene's candidates: 5–7 times
    a frame at rest, about 35 walking, each set off by one or two
    particles). Separately, the untangling restarted when the app rebuilds
    the solver at a motion switch creates about 60 crossings on clean
    cloth. Choice (maintainer, 2026-12-17, after two independent reviews):
    **option C**, keep the contacts but make their refresh correct and
    cheap, before any contact model that cannot cross (plan B, or a
    side-aware hybrid within a garment if a residue remains). Steps, each
    measured: refresh only around the particles that moved, checked every
    substep with a trigger that allows for speed (alone, at every 5th
    substep: 34 585 → 407, free); full candidate lists keep the nearest,
    not the lowest indices; contacts between garments found by distance,
    their crossings counted too; pushes between garments that keep
    momentum, and a speed limit on pushes out of an overlap; then 30 s of
    walking, turning and raised arms on DemoProm and the M69 gown, three
    nudged starts. Experiment knobs and the probe: local branch
    `m73-walk-probe`, not to merge.
    **Outcome (2026-12-17):** measured over several nudged starts, stale
    candidates were not the main cause (the "0 crossings" was one lucky
    run); the pulls bringing cloth back through another garment after the
    sewing were. Fixed: cloth comes back only until it is *dressed*, a
    per-particle latch set after the sewing once it lies on its side of
    every other garment (docs/physics.md). DemoProm walk then stop: 0
    crossings on 3 starts; shirt and trousers walking 4 / 22 / 0 (was
    about 2 000); tucked shirt 10 starts of 10. Open: Test.r3d (smocked
    top over an A-line skirt) stays agitated in the M73 engine with or
    without this (main is calm): the skirt sits 2 cm higher and the
    shirred bodice never settles, its armpit seam stays open.
    **Test.r3d (2026-12-18):** the skirt's 2 cm is right (its waist
    stretched less, 0–3 % against 3–6 %). The bodice's agitation came
    from the contacts between garments pushing out, as speed in one
    substep, cloth that was already too close when it began; friction
    locked on that push. Now pre-stabilised (Macklin et al. 2014 §4.4,
    both backends; GPU friction bounded on the averages). Fast particles
    at 8 s are 1–90 on 5 starts (were 765–3 311; main 15–30), and the
    armpit seam closes on 4 of 5. During the quiet sewing these contacts
    now only keep the garments apart. Tucked shirt 30 of 31 starts,
    walks and two circle skirts as before (docs/physics.md, "Too close at
    the start"). Left apart: the armpit side-seam gap (also in main),
    agitation after an engine rebuild (`continue_at`), and the GPU
    counting a welded partner's layer push twice.
    **Step 6, the GPU's self-collision (2026-12-18):** the GPU kept about
    1.7 times the CPU's crossings on hard patterns because it pushed
    every pair at once. Pushed in batches (8 while sewing, 2 after):
    crossings 777 → 513 on 96 drapes, GPU about +10 to 14 %
    (docs/physics.md, step 6). The bodysuit's crossings came mostly from
    draping a baby's template on an adult.
    - Done 2026-12-18: a self-collision radius per garment (the skirt of
      Test.r3d had spheres of 1.9 mm, now 9), and on the GPU contacts
      between garments averaged by weight, once for a whole welded group.
      Tucked shirt 60 starts of 60 (was 28 of 30), shirt and trousers
      walking without a crossing, DemoProm 67 → 57 ms a frame. The full
      corpus is as after step 5 (docs/physics.md, "Several garments after
      step 6").
    - Tried in the app by the maintainer 2026-12-18, passed: Test.r3d
      draped several times (flutters less, still a little under the arms,
      acceptable), DemoProm walking then stopped (no visible change since
      the day before), a shirt tucked into trousers. Merged into main the same day.
    - Done after the merge (2026-12-18): the armpit side seam open on some
      starts of Test.r3d and the garment draped through the arms of the A
      pose had one cause, a smocked top starting on a circle wide enough
      to go through both arms. It now starts between the torso and the
      arms (docs/physics.md, "Between the torso and the arms"). And no
      contact where a garment is sewn onto another: DemoProm2's veils
      floated on that push.
    - Left out of M73: `continue_at`, the waist landmark, and an elastic
      on an edge also sewn to another garment, which brings the
      agitation back (seen on a copy of DemoProm2).
      Step 3 of plan A (the start pose) only if something asks for it.

- **M76 — Cloth that folds and moves like cloth** (maintainer,
  2026-12-19: the cloth of a single piece crumples from the first
  simulation, is hard to straighten and does not behave like cloth). A
  bare curtain, without body, seam or contact, crumpled too: the faults
  were in the cloth's own laws.
  - **Buckling**: a thread pushed holds its triangle's buckling load, no
    more; it resisted a push as hard as a pull. Replaces the elastics'
    own rule.
  - **Air**: drag across the cloth; there was none, and every fabric
    swung like a heavy rubber sheet.
  - **Edges against the body** hold the cloth by friction and give it no
    speed; they had no friction, so tight cloth slid.
  - **Mesh kept at 25 mm** (maintainer, 2026-12-20): 16 mm folds more
    finely, but nearly doubles the ball gown's time and brings crossings
    back. Figures and how to take it up again once the engine is faster:
    physics.md, "Mesh size".
  - **Next**: the silk hem caught by the leg while walking, the seams
    left open at one point; then the earlier compensations (×12 while
    sewn, untangling), each tried off.
- **M74 — Trial: contacts that cannot cross, by Divide and Truncate**
  (decided with the maintainer 2026-12-18, after a look at NeDO, Zhou
  et al. 2026, a learned cloth solver that uses it). A short, isolated
  trial on the M73 engine, which stays; not a new solver.
  - **Idea**: Divide and Truncate (DAT; A. H. Chen, J. Hsu, Y. Ayman,
    M. Macklin, SIGGRAPH 2026; read the paper first, so far known only
    through NeDO's paper and code) puts a plane between two nearby
    pieces of cloth and cuts only the motion that would go through it.
    M45 bounded each vertex in every direction, which froze cloth; here
    layers should still slide on each other.
  - **Limits known**: it needs a start without crossings (pairs already
    crossed are ignored, not undone), so it acts only after the sewing,
    with untangling (M50) kept. Finding the contacts is the cost: 53 %
    of NeDO's step.
  - **Trial**: CPU prototype on a branch, on the circle skirt, the
    hoodie and the M69 ball gown, several nudged starts each, against
    today's engine.
  - **Gate**: fewer crossings at rest, seams as closed, nothing frozen
    or shaking, and a frame time under a limit agreed before starting
    (M45's was 1.3 times the CPU's). Otherwise stop, and write the
    numbers in docs/physics.md.
  - **Stopped 2026-12-18, before any contact code** (physics.md, "Contacts
    that cannot cross"): the knots left at rest are born in the first
    frame, from tangled start poses; after the sewing, the method could
    prevent 8 % of them on the CPU and 17 % on the GPU, where the gate
    asked for half. Leads instead: the start poses of the corpus's
    patterns, and the gown's veils going through each other in the GPU's
    first six frames (27 → about 640 crossings, 35 on the CPU).
  - **NeDO itself is not planned**: its published weights were trained
    on SMPL bodies (CLAUDE.md §1), and on cloth of 5 to 50 N/m where our
    wovens are 4 000 to 20 000. If taken up again, the first test is a
    hanging cotton strip at 8 000 N/m.

Proposed 2026-12-21 by the maintainer, in this order. None has a spec
yet; each is written first, from the maintainer's brief, general
garment-making knowledge and open standards:

- **M77 — A drape that blows up stops** (spec 74, approved 2026-12-28;
  B1 of the 2026-12-15 report):
  pins far from their cloth, inside the body or too far apart are refused
  and named, and cloth thrown out of reach stops the drape with the piece
  that gave way (steps 1 and 2, done 2026-12-28; the app to be tried by
  the maintainer). Left: the cause of the report's blow-up (step 3), once
  the agent's project is at hand.
- **M78 — Colour in the app, fabric and colour per piece**: a control
  for `garment.set_color`, which only agents and scripts reach today;
  then a piece may have its own fabric and colour, the garment's
  otherwise (a schema change: migration and golden file). To follow
  through: the drape, the marker (one per fabric), the tech pack, the
  exports.
- **M79 — Several layers sewn on one edge** (lining, facing):
  `free_to_join` refuses a stretch already sewn. To settle in the spec:
  the order of the layers, contacts between them near the seam, the
  welding of closed seams (spec 53), and how the board shows and picks
  one seam among several. Settled (maintainer, 2026-12-21): the user says
  which layer is over or under. A trial drape (neckline, facing and
  lining, on the CPU and the GPU) comes before any interface.
- **M80 — Grade rule tables**: the ASTM rule table (`.rul`) written next
  to the DXF-AAMA and read back with it ("not yet" in spec 18).
- **M81 — An image placed on a piece** (a logo, a motif): its place,
  size and turn on the piece, apart from the garment's repeated print
  (spec 25), in the 3D view, photos, exports and the tech pack.
- **M82 — Small drafting tools**, each its own commit: cut without
  sewing; duplicate (Ctrl+D); several pleats at once; a line offset from
  an edge; a plain grey 3D view to judge the shape.
- **M83 — Freeze a piece, slash and spread**: a frozen piece keeps its
  drape and still holds the others; then slash and spread, a piece cut
  along a line and opened by an angle or a width.
- **M84 — The right panel, redesigned** (spec 63): the garments listed on
  top, always in view, the settings of what is picked under them; the
  body is the first line, its window goes. M78,
  M81 and M83 add controls to that panel: it comes before their
  interface.

All to be done too (maintainer, 2026-12-21), from the wishes of the
2026-12-15 report; each needs its spec:

- **M85 — Bustier template, with boning**: strapless, sweetheart or
  straight, darts or princess seams; bones along seams or lines, stiff
  along their length, so that it holds by itself.
- **M86 — Volume under a skirt**: petticoat, crinoline, hoops.
- **M87 — Flounces, straps, bias bindings**: made from an edge, sewn and
  placed; tiered skirts. Settled (maintainer, 2026-12-21): a bias binding
  is a finish of the edge, not a piece. It follows a contour over several
  pieces, in its own cloth (M78), shows in 3D, photos and exports, may be
  a little shorter than the edge, and its strip (length, unfolded width,
  cut at 45°) is in the tech pack and the marker. What leaves the edge
  (ties, a strap going on) needs a real piece.
- **M88 — Necklines in the templates**: shape and depth as parameters
  (spec 67).
- **M89 — Lace**: a cut-out motif, not the even openness of the sheer
  fabrics.
- **M90 — Picking from a tool's dialog** (spec 71, in three steps): a
  button in the dialog says how many things are picked, a cross empties
  it, clicks on the views add and take back; two buttons for Strap, Join
  and Cut out.
- **M91 — Dialogs that can be moved** (spec 70): dragged by the title,
  their place not remembered; the tools' dialogs let clicks through to
  the views.

## Test report 2026-12-24 (an agent made five garments over MCP)

A dress, a choker, a shirt, jeans and a beret. What an agent can do and a
person would want is offered in the app too, and the other way round.

- **M93 — Fixes** (done 2026-12-24): a change of looks keeps the drape;
  `settled` true for cloth at rest whose layers tremble; fallen pieces
  named, in the app too; a pin off its piece refused; the most pixels of
  a photo said by the tool; `confirm` taken by every command.

Order settled with the maintainer 2026-12-28: the small points and M96,
then M77 before M95 (both touch pins), then M98, M99, M100, M97 (after
M100, to match the lapels too) and M94 last, the largest. Specs 75 to 79
are proposed (2026-12-28), each to be reviewed and measured before its
code; M94's waits for its first look, below, to be done early:

- **M94 — Hats and neckwear**: placements around the head and the neck
  (their own axes, not the body's), hair that holds a hat up (a smooth
  volume around the hairstyle, not strands), beret, hat and choker
  templates. Look first at why a band sewn to itself in one piece
  crossed itself (159 crossings).
- **M95 — Pins that follow the body** (spec 75, done 2026-12-28, to be
  tried by the maintainer): held to the moving skin and to the same place
  on it in every size, with a radius (3 cm by default).
- **M96 — Photo views** (spec 73, done 2026-12-28, to be tried by the
  maintainer): any side, from above, close up or on a piece as arguments
  of `render_photo` and `render_3d`; **Top** in the app; the hair's gloss
  along the strands in photos.
- **M97 — Prints matched across seams** (spec 79, proposed): fronts, pocket and side seams.
- **M98 — A zipper across several pieces** (spec 76, done 2026-12-28, to be
  tried by the maintainer): it passes over the seams between them, which
  stay sewn; two zippers end to end joined into one.
- **M99 — Add ease** (spec 77, coded 2026-12-28, to be
  tried by the maintainer): at the hips or the chest, the waist kept.
- **M100 — Facings and lapels in one piece** (spec 78, proposed), made from the front's edge.
- **M101 — Shoes on the avatar** (asked by the maintainer 2026-12-28, not
  scheduled, no spec yet): several kinds to choose from (sneakers, pumps,
  boots, sandals…), shown like the hair and the underwear in the 3D view,
  photos and motions, for nicer renders. To settle in the spec: models
  drawn by us or under a licence that allows commercial redistribution
  (CLAUDE.md §1, provenance in `assets/avatars/README.md`); fitted to the
  foot of every body, children included; heels, which change the foot's
  pose and the body's height, so hems too; the foot's roll in the walk;
  trouser hems and long skirts colliding with the shoe; the exports.
- **Small** (2026-12-28, to be tried by the maintainer):
  - Done: a new piece joins the garment named when it is made (`garment`
    on `panel.create_*`; in the app, the one picked in the list).
  - Done: a strap measured again on the body between its two ends
    (`strap.set` with `on_body`, **Measure on the body** in the app).
  - Open: the gathered point that crossed itself 132 times, not
    reproduced. 12 drapes of 4 s on the CPU, cotton, 100 to 400 mm
    gathered into 30 to 120 mm at a waist, under the bust and onto
    straps: no crossing. The agent's drape ran in the app, on the GPU,
    not tried: its project is needed. Seen on the way: 200 mm or more
    gathered onto a 30 mm strap leaves its seam 5 to 10 mm open.

## Test report 2026-11-24 (open points: to take up next)

The maintainer had an agent build a hoodie and joggers over MCP, then
used the app.

- **Bugs**:
  - Done: the 3D view became unusable after pulling the garment in
    the 3D view (project "ProjetTest").
  - Done: the trousers fell because no elastic held anything up
    (friction did not count an elastic's tension, physics.md, Elastic).
    `seam.add` had chosen the right direction for the crotch; the
    flipped one twisted it, which held the trousers by the twist (118–131
    %). "Not settled" came from the last substep's speed (now the
    frame's).
  - Done: the seams beside an elastic waist stayed open (36 mm on a
    jersey tube): the elastic pulled their ends apart and its pressure
    made friction hold each end where it was. The elastics are solved
    before the seams, and friction holds a seam's two ends by their
    common motion where an elastic pulls on it (physics.md §5,
    "Friction on a seam").
- **Annoyances** (all done): templates no longer rename the project; a
  range's end within 0.05 mm of the path's length is its end; a new
  piece joins the newest garment with a 10 mm allowance; an allowance set
  on a linked copy goes to its piece.
- **Missing**:
  - Done: hoodie and joggers templates (spec 11).
  - Done: a garment taken out of the drape and put back
    (`garment.set_draped`, spec 17).

## Test report 2026-12-11

An agent built a demo outfit over MCP in the app (a wrap top held by two
buttons over a mid-calf pantacourt; the wrap fronts are a piece and its
linked mirror copy).

- **Bugs** (fixed 2026-12-11):
  - Done: `panel.translate` on a linked mirror copy now carries its
    buttons and buttonholes, pins and placement abscissa; on a source it
    moves the source alone (the copies' offsets take the reflected move
    back). `pattern.arrange` moves each piece that way, so it no longer
    opens buttoned fronts (the copy used to follow its source's move
    without its buttons and placement). A new copy's placement abscissa
    is the source's, reflected.
  - Done: `edge.split` (and any topology change) on a source keeps the
    copy's points, edges and seams that still mirror the same source
    ones; splitting an edge whose mirror is sewn is refused, like a sewn
    edge.
- **Wanted** (done 2026-12-11, not yet seen on screen by the maintainer):
  - Done: the seams' numbers on the 2D view (each seam's two sides carry
    the same number, in the seam's colour), shown or hidden by the **#**
    button at the board's bottom left.
  - Done: in the right-hand panel, each garment is a card set apart with
    a header band (name, layer, under / over arrows); clicking the header
    folds the card, the arrows stay.
- **Tooling** (done 2026-12-14): the `r3d.exe` in the Windows release
  build folder was older than the app (copied there by hand), so a
  headless prototype draped with another solver than the app. `cargo
  xtask run` and `build` now put the one just built next to the app.

## Test report 2026-12-14

The maintainer had an agent work in the open app through the MCP
connector.

- **Following the agent** (spec 09):
  - Done: the board follows the agent's pieces; a card says what the
    agent is doing, with its progress and Stop; the app stays usable
    during its drapes, photos and exports.
  - Done: the agent's drape shown in the app's 3D view as it is
    computed, then left there for the user to go on from.
- **Missing, done 2026-12-14**:
  - Fabrics: tulle and organza, seen through in the 3D view, photos and
    exports (spec 05).
  - Templates: leggings, and a circle skirt on a waistband (spec 11).
    Accepted by the maintainer (2026-12-15): the leggings sit on the hips,
    about 10 cm under the waist (a mid rise), and the circle skirt has no
    opening.

## Test report 2026-12-15

An agent built a yellow cosplay ball gown over MCP in the open app
(project "DemoProm2": a sweetheart bustier from the `dress` template cut
to 52 cm with straps of four 12 cm pieces, a lace-like tulle flounce,
organza shoulder drapes, two circle skirts on waistbands tightened to
93–94 %), then the maintainer saw it in the app: **the top does not
hold and the dress falls**.

- **Diagnosis** (2026-12-15, headless on a copy of the project):
  - The skirts fall: the built-in `circle_skirt`, untouched, slides on
    this body too (band 4.6 cm under the waist at the default length,
    11 cm at 104 cm). In the first four frames, gravity still off, the
    skirt springs out of its start cone and throws its waist and band
    5.5 cm down (the waist starts 3 cm off the body, nothing holds it);
    then the band slides down the hips, stretched 27 %. The band alone
    stays at the waist. Root cause and fix: M73.
  - The top falls: on the GPU the bustier's top drops from 1.365 m to
    1.11 m (under the bust) in 0.1 s, its straps to 0.95 m; the CPU
    keeps it at 1.27 m (the two backends part ways on so violent a
    start). The agent placed the straps upright in front of the neck
    (1.38–1.50 m) and sewed front to back across the head: the seam
    snaps shut through the body in the first frame (25 m/s) and the
    straps drag the bustier down. Without them it holds at 1.25 m.
  - The `dress` template's waist is about 7.5 cm above the body's
    (B6 below): a fitted bodice slides down to the real waist.
  - The start pose of a waistband over a circle skirt is broken: the
    top row's ends jump 9 cm inward (arc lengths kept on a circle about
    an axis the body is not centred on), edges up to +360 %; the skirt's
    side seams start about 24 cm open at the waist. Left to M73 rather
    than patched; to look at again if M73 does not settle it.
- **To fix outside M73**:
  - A seam whose two sides start with the body between them (straps
    sewn across the head) is reported, or refused, when sewn or placed;
    the agent never learnt its straps could not close.
  - B6: the `dress` template's waist at the body's waist whatever its
    length (with `length_cm: 52` the narrowest part was at 116 cm for a
    108.5 cm waist).
- **Bugs reported by the agent, to take up** (B-numbers are the
  report's):
  - B1, critical: seven pins at estimated 3D points blew the drape up
    (19 956 m/s, cloth thrown 2 m high, a seam 88 mm open, 438
    crossings) and the app then froze; later drapes ran 25 min instead
    of 2. Wanted: pins that pull in gradually, an explosion or a
    non-number stops the drape with a clear error, a pin inside the body
    or far from the cloth refused or reported.
  - B2, critical: stopping a background `simulate` from the connector
    did not stop the app's computation (fire and forget, no
    confirmation); the app had to be restarted.
  - B3, critical: no progress for a long background `simulate` (frames
    done, time spent, time limit): slow and stuck look the same.
  - B4: `fit.report` gives 15 940 % strain at the sweetheart's dip
    (point:239), shown in the app too; a degenerate triangle or a
    diverging computation should be reported as such.
  - B5: never `settled`, even after 600 frames (max speed 1–7 m/s).
  - B6: see above.
  - B7: circle skirts with no ease at the waist slide to about 102 cm
    (waist 108.5) and drag what is under them (M73).
  - B8: slow, 170 ms a frame with 10 pieces, 360 ms with the tulle
    flounces (200 frames in about 70 s; CLI, CPU).
  - B9: `simulate` counts crossings (62 to 438) without saying which
    pieces or layers cross, nor where.
  - B10: `point.remove` keeps the old curve handles; the merged edge
    goes flat without warning.
  - B11: `panel.place`'s `top_cm` is the bounding box's top: moving the
    top points moves the piece in 3D without warning.
  - B12: pieces made with `panel.create_rect` join the right garment
    only after a manual `panel.set_garment`.
  - B13: `render_board` frames the whole board (18 pieces: unreadable);
    no zoom on a piece or a garment.
  - B14: a linked mirror copy does not show in `project.summary`; it is
    found only through the `linked_mirror` error.
  - B15: `avatar.set_underwear top: none` shows a bare chest in renders;
    the agent should know before sharing a render.
  - B16: a stiff crease at the skirt's hem 1 mm above the floor (the
    floor, probably).
  - B17: deepening the front neckline from 11 to 16 cm on the pattern
    changed little in 3D.
- **Wanted by the agent** (to weigh, none decided):
  - Garment tools: a bodice/bustier template (strapless, off the
    shoulder, sweetheart, bust darts or princess seams); boning or
    inner support so a bustier holds without pins or straps; skirt
    volume (petticoat, crinoline, hoops, tulle that puffs); generators
    for a flounce, a strap, a bias binding, a tiered skirt, swags; a
    neckline's shape and depth as template parameters.
  - Fabrics: satin, taffeta and brocade done 2026-12-18, with nine common
    ones the maintainer chose (linen, viscose, gabardine, sweatshirting,
    stretch knit, chiffon, crepe, corduroy, velvet; schema v40; only
    the satin seen draped in the app); a list of fabrics by family, with
    pictures, in place of the colour swatches (2026-12-18). Open: whether
    the hoodie, sweatshirt, joggers and leggings templates leave jersey
    for sweatshirting and stretch knit; lace (a cut-out motif, not an even
    openness); stiffness and weight settings.
  - Drape: pins placed on the drape rather than at 3D coordinates (or a
    tool giving points on the body's surface); a layer offset for skirts
    worn over each other at the same waist; where the crossings are; a
    quick low-resolution preview, front and back views before the drape
    ends; progress and a reliable cancel (B1–B3).
  - Board: `render_board` zoomed on a piece or a garment (B13); mirror
    links in `project.summary` or `panel.get` (B14).
- **What worked** (keep): the connector answers at once and
  `project.summary` is clear; `template.apply` gives sewn, placed pieces
  in their fabric in one call; `batch` with a single undo step; an
  internal line plus a gathered seam makes a convincing flounce; partial
  seams (`from_mm`/`to_mm`); `drape.diagnose` and `fit.report` explained
  the sliding bustier; `render_photo` quick in about 1 s; errors with
  stable codes.

## Open points of closed milestones

- **T-shirt at rest on an Intel GPU (2026-12-09)**: slow cloth damped
  since 2026-12-14 (docs/physics.md §4, "Coming to rest"), which settles
  it on an RTX 2080; still to check on the Iris Xe:
  `cargo test -p r3d-sim-gpu --test garments a_t_shirt_comes_to_rest`.
- **Two tests to mend (2026-12-18)**: `a_sleeve_hem_gathers_to_its_elastic`
  is red on the maintainer's Mac (green on Windows): the hem closes to
  0.80 of its elastic, 0.9 wanted. Over five sleeve lengths the hem came to
  0.91–1.03 of it before M73, 0.80–0.90 since, the last drop at M73 step 4
  (`0f674b4`). `a_new_body_starts_the_drape_again` fails now and then (6
  runs of 12): it gives the rebuilt solver a fixed 200 ms to step; it
  should wait for the step.
- **Elastics and the cup (2026-12-08)**: two elastic and trousers tests
  had their bounds widened by the cup's body: a free sleeve hem at 0.95
  of its elastic (0.997 before), the trousers' hem 7 mm above the floor
  (12 before).

- **Avatar hair (spec 52, 2026-12-08)**: the braid's dark patches
  are gone (M71, spec 61: its image's light evened out); a slightly
  darker crown remains in a back view. Not checked: the hair in a
  walk.

- **The night collection on today's drape (2026-12-04)**: of the 26
  patterns made with 26.12.1 (`Documents/Rustle3D-Collection`), drapes
  of 5 s with the current app: the striped Bermuda (a leg rolled up),
  the daisy blouse and the long shirt dress (open, off the shoulders),
  the tartan shirt (a sleeve thrown up, particles ejected) and the
  cropped hoodie (twisted) drape badly, while their photos of
  2026-12-01 were clean. Bisected 2026-12-04: no single commit; the
  buttoned tops flip between clean and not from a0cd694 on (a new
  mesh), and the default shirt's lower front already showed through
  the upper one below the last button at 26.12.1. Cause: the first
  frame's seams tear the fronts apart between the buttons, and they
  close again through each other. Fixed 2026-12-07: buttoned bands are
  stacked point for point from the pattern (docs/physics.md,
  "Closures"); the six front-buttoned ones drape in order on CPU and
  DX12, the workwear overshirt keeps a fold at the hip. The wide pleated
  trousers fall (M58). The 8 patterns whose pieces were deleted or
  added before ranks (schema v32) are still not drafted again for
  another body. Seven good ones are in the online library (M60).

As noted when each milestone closed; recheck before taking one up.

- **Drape robustness corpus (M51)**: first run, 2026-12-02, 100
  GarmentCodeData patterns (one batch, `garments_5000_15`), 5 s each on
  the dataset's mean measurements: 35 clean; no import error, no NaN,
  no body pierced; 41 with a seam open over 10 mm at the end (median
  widest gap 7.7 mm, 90th percentile 26 mm), mostly around sleeves:
  under the arm, at the armhole and the cuffs (flared and puffed
  sleeves start as a wing beside the arm); 19 slid down the body
  (skirts and trousers without a fitted waist: the known weak hold at
  the waist, Templates below); 2 thrown up by the solver (long dresses
  of stacked ruffles whose seams start 20–40 cm apart: strain 3000 %
  after one frame, the top 70 m up); 38 not settled after 5 s. To take
  up in that order (M56, M57, M58): seams far apart at the start,
  sleeves, the waist.
  The patterns come from the AIpparel repository on Hugging Face
  (`garment_specifications_archive.tar.gz`, 132 000 patterns of
  GarmentCodeData, data CC BY 4.0), unpacked outside the repo. Not yet:
  self-crossings in the report (M59), several batches, a run in CI.
  Run again on 2026-12-03 on the same 100 patterns: main before M56
  gave 19 clean (not 35), 42 slid, 50 open seams, 46 not settled, 2
  thrown up: the drape changed between the two runs (commits of
  2026-12-02 and 2026-12-03, seams closing at `SEWING_SPEED` among
  them). With M56: 21 clean, 41 slid, 50 open, 41 not settled, none
  thrown up. Found the same day: the whole fall came from seams closing
  at 1 m/s (5003558; pieces closing slowly got caught on the body), now
  dropped (docs/physics.md §4), and `slid` is measured from the garment
  sewn, not from its flat pieces (spec 43). Main with both: 39 clean, 14
  slid, 37 open seams, 37 not settled, none thrown up. A circle
  skirt of two half circles without a waistband slides off the hips:
  its waist on the bias stretches 67 % at the sides (M58).

- **Fabric relief (M43)**: the Relief row not yet clicked by hand in
  the app; anisotropic highlights for satin; the relief in the OBJ and
  game-ready exports.

- **Environment lighting (M42, M42b)**: OpenEXR; light bounced off the
  garment onto the floor; the photo scene's panel and its live preview
  not yet seen on screen by the maintainer; the preview shows the drape
  as it was when the scene opened (no refresh while the drape runs).
- **Diagnostic report (M41)**: marking the faces with the mouse in the
  3D view and copying the report for an agent; a signed distance to a
  moving body.
- **Body scans (M40)**: PLY and STL tested on files we wrote, not yet
  on a real scanner's file.
- **Children (M39)**: the app's new controls (Adult | Child and the age
  in the Body panel, the five charts in the sizes dialog, the children's
  cards on the start screen and in the library) were not seen on screen
  (captures came back white): to review. The bodysuit's envelope
  neckline (lapped shoulders), snaps as a trim (its crotch is sewn),
  binding on its leg openings; bodies from 14 to 18 are mixed with the adult's
  (MakeHuman has no teenager); a baby's hip height wanders between belly
  and hips (its estimate is not checked); a child's own gait (an adult's
  walk scaled to its legs).

- **Imported bodies in motion, game export (M37)**: the Godot check
  (`scripts/godot-check.sh`, a CI job) has not run yet: its first CI
  run, or locally with Godot installed; Unity, Unreal and Blender by
  hand with spec 15's check list. An imported body's hands and feet
  keep the turn of its forearms and shins (a few centimetres at the
  fingertips), and its file's extra bones (fingers, twist bones) follow
  ours.
- **Natural motions (M36)**: arms straight overhead (the body takes it
  with dual quaternion skinning, but the shoulders' skin carries a
  T-shirt's neckline in and up and it rolls over at the chest; the
  motion stops at a V); walking forward along a path (on the spot, as
  on a treadmill); the knee bends about 7° as the foot takes the weight
  where published curves give 15–20°; standing keeps the rest pose's
  wide stance; the stop back to rest blends poses, so the feet may
  slide during that second; the game export skins by glTF's linear
  blend (an engine's elbows and shoulders differ a little from ours).

- **Construction details 2 (M34)**: elastics, topstitches and the like
  copied with a pasted or mirrored piece; bending across seams (a collar
  turns freely at its neckline seam, the shirt's stands by its ring
  shape); quilting with two simulated layers and a padding volume; the
  game export's baked textures do not draw stitches (the meshes carry
  the puffs); an elastic-cuff variant of the shirt; gathers finer than
  about 8 mm (the mesh along an elastic).

- **Sketching (M35)**: constraints on internal lines (their points
  need an identity first: a schema change); a notch as the end of a
  straight distance; construction lines moved by their constraints
  (today they are references the corners follow); a point snapped on a
  crossing stays there only through constraints added after;
  single-letter keys for the action bar's buttons; a named dimension
  without a formula gives the drawn size's value in every size of a
  range.
- **Drafting (M11, M12, M32)**: a gathering
  curve; cutting a piece and its linked mirror copy together (refused
  today: unlink first); holes in mirror copies and symmetric pieces;
  seam allowance inside holes.
- **Interchange (M13)**: sizes and grading (AAMA RUL files), seams in
  the exchange (DXF-AAMA has none), PDFs whose pages hold different
  parts of the pattern, binary DXF, pieces with holes, the tiling
  preview.
- **Photo render (M14)**: hardware ray queries (an unsafe, experimental
  wgpu feature), the user's own HDRI, weave normal maps, cloth thickness
  at the edges.
- **Templates (M12, M18, M22)**: a waistband and darts on the trousers
  and shirt; trousers hold at the waist by friction only (a 52 settles
  under the belly, its hem on the floor); a women's 52 shirt parts a
  little below its last button over the belly (no darts); on the Men L
  body an A-line skirt in denim slides off the hips (weak waist grip;
  solver convergence, physics.md §7). On macOS two tests fail just
  under their threshold, the same weak hold: `trousers_fit_a_mens_body`
  (top at 1.029 m for 1.03) and, since the avatar is fitted to every
  chart size (52a8621), `edits_carry_the_drape_over_without_a_jump` (a
  hem 5 cm longer hangs 1.9 cm lower, 2 asked).
- **Grading (M22)**: notches graded on their own; an ASTM rule table
  (`.rul`) and grading read from imported files; a graded template
  takes about 6 s to add on 9 sizes.
- **Parametric (M28)**: Seamly2D/Valentina steps `parallelCurve`, `graduatedCurve`,
  `ellipticalArcWithLength` and the union of pieces; seam allowances
  that change along the outline.
- **Body measurements (M33)**: the other measurements in the user's
  own presets; Seamly2D/Valentina measurement files giving them
  (`neck_base_circ`… still become variables); wrist, knee, ankle, front
  waist length, waist height and crotch depth on the 3D body (no
  MakeHuman targets in the pack: `measure-wrist-circ` and the like could
  be added); the body model's own proportions, which the estimates copy,
  are short in the arm (51 cm for a 168 cm woman, about 58 usual) and
  thin at the wrist, knee and ankle; the shirt's sleeve is `arm_length -
  2 cm` because the whole length let a tucked shirt show through the
  trousers.
- **Several garments (M19)**: edge–edge contacts between garments, and
  point–triangle contacts within a garment (its own folds stay a
  particle diameter apart); on the GPU a shirt and trousers step in
  13.9 ms (6.2 ms without contacts between garments), a hash of its own
  for self-collision is the lever.
- **Trims (M20)**: trims in glTF/OBJ exports (photos show them since
  M34); buttons kept when pieces are copied and pasted, or mirrored;
  the Zipper tool on part of an edge (agents can); a button's own colour
  and shape; vertical buttonholes drawn along the band; a waistband with
  a button on the trousers; snaps, hooks and elastic; the overlapping
  bands of a shirt may pass through each other near a button
  (self-collision is off there, physics.md).
- **Prints (M21)**: placing pieces on the print by dragging them over
  it, stripe and check matching in the marker, weave relief (normal and
  roughness maps), transparency, a different print on the inside of the
  cloth, a user library of prints shared across projects.
- **Motion (M23)** (arms overhead: see M36): walking along a path, a
  timeline and a video of a motion.
- **Production (M30)**: trims in the bill of materials; the projector in
  the operating system's own full screen and keystone correction; points
  of measure named by the user; true-shape nesting (no-fit polygons) and
  a gap between pieces, one-way fabrics (nap, prints), folded fabric and
  several plies, a marker of several garments in one fabric, PDF pages
  longer than 5 m for Acrobat.
- **Fit (M24)**: a stress map (force per width: strain times the
  fabric's stiffness per direction) and a pressure map; the tape
  following the cloth as it moves; the length of an opening's edge (a
  neckline, an armhole).
- **Imported avatars (M31)**: an imported body per
  size of a range,
  automatic fit of the arrangement points as the garment drapes, points
  guessed on a T pose, templates placing their pieces from the points
  rather than from fractions of the height (on the built-in body raised
  to a T pose, its arm points moved, a T-shirt's seams stay 8–9 mm open
  instead of 1), a disk cache of the distance
  field of large scans, compressed glTF.
- **Game export (M15)**: the `MSFT_lod` extension; roughness or sheen
  maps.
- **Objects (M46)**: an object resting on a table (gravity and a floor:
  a bag standing on its base); stuffing per garment; a weightless tote
  bag's handles wave a little (two strips joined only at their ends).
- **Body at creation (M47)**: the fifteen other measurements at
  creation; a silhouette for an imported body.

## Later (architecture kept ready, not scheduled)

A community fabric library under CC0, from fabrics measured with M62
(only data whose licence allows commercial use) · turntable video of the photo render (a runway walk) ·
step-by-step sewing instructions generated from the seams (needs a
sewing order) · OpenUSD export, and bodies imported from OpenUSD
(`.usda`; `.usdc`/`.usdz` need a binary reader) · finer cloth mesh with a strain limit
(smaller folds; physics.md §7), finer where the cloth folds (near
seams, gathers, pleats), sized per the physics-inspired estimate of
Zhang et al., SIGGRAPH 2025 · picking points and notches in 3D ·
signed packages.
