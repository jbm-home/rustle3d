# Roadmap

Where each milestone stands, and what is still open. What a milestone
built, and why, is in its spec ([`docs/specs/`](docs/specs/README.md)),
in `docs/physics.md` or `docs/rendering.md` for the engine, in
`docs/architecture.md`'s change log and in the git history.

| Box | Meaning |
|:-:|---|
| ⬜ | To do |
| 🔨 | Started: a part is done, the rest is written down |
| 👀 | Done, to be tried by the maintainer in the app |
| ✅ | Done |
| ⏸ | Stopped or set aside: may come back |
| ❌ | Dropped |

**Keeping it up**: a milestone has one row, in the table of its state;
move the row when the state changes. A row stays one or two lines: the
detail goes to the spec, a point left open to
[Open points](#open-points). Milestones end with a green CI and updated
docs. The order can change as we learn (see "Firm vs. flexible" in
`CLAUDE.md`).

## Next, in order

| | # | Milestone | What it gives | Spec |
|:-:|---|---|---|---|
| ⬜ | M94 | Hats and neckwear | A beret, a hat and a choker, placed around the head and the neck, held up by the hair | none yet, [notes](#notes-for-the-milestones-without-a-spec) |

## Started, a part left

| | # | Milestone | Done | Left | Spec |
|:-:|---|---|---|---|---|
| 🔨 | M64 | App stores and package managers | AppImage, on AppImageHub since 2026-12-11; on winget since 2026-12-29 (26.12.28) | Flathub and Homebrew paused 2026-12-10 | [55](docs/specs/55-app-stores.md) |
| 🔨 | M68 | The garment in the usual 3D programs | One export dialog: glTF, USD (cloth moving too), OBJ, STL, FBX | The skeleton in USD, once Maya or 3ds Max is tried | [59](docs/specs/59-3d-export-formats.md) |
| 🔨 | M69 | Complex outfits stay fluid | The ball gown from 2–4 s to 32 ms a frame (2026-12-15) | [Speed](#speed), below | — |
| 🔨 | M77 | A drape that blows up stops | Wrong pins refused and named, a blow-up stops the drape (👀) | The cause of the first blow-up: needs the agent's project | [74](docs/specs/74-blow-up-stops.md) |

## To be tried by the maintainer

| | # | Milestone | What to try | Coded | Spec |
|:-:|---|---|---|---|---|
| 👀 | M90 | Picking from a tool's dialog | Open Binding with nothing picked, click two edges, empty with the cross | 2026-12-22 | [71](docs/specs/71-picking-from-a-dialog.md) |
| 👀 | M91 | Dialogs that can be moved | Drag a dialog by its title off the edge it hides, click that edge | 2026-12-22 | [70](docs/specs/70-movable-dialogs.md) |
| 👀 | M93 | Fixes from the agent's outfit tests | Change the hair's colour: the drape stays; a beret that falls is named | 2026-12-24 | — |
| 👀 | M96 | Photo views | **Top** in the app; the hair's gloss in photos | 2026-12-28 | [73](docs/specs/73-photo-views.md) |
| 👀 | M98 | A zipper across several pieces | A zipper over the waist seam of a dress; join two zippers | 2026-12-28 | [76](docs/specs/76-zipper-across-pieces.md) |
| 👀 | M100 | Facings and lapels in one piece | Pick a front’s edge, **Facing**, reshape the front; then **Lapel** on a jacket worn open, and walk | 2026-12-28 | [78](docs/specs/78-facings-and-lapels.md) |
| 👀 | M97 | Prints matched across seams | A checked shirt: **Match the print** in its Look tab; pick a side seam, drag the mark | 2026-12-28 | [79](docs/specs/79-matched-prints.md) |

Smaller things never seen on screen:

- [ ] A new piece joins the garment picked in the list (2026-12-28)
- [ ] **Measure on the body** for a strap (2026-12-28)
- [ ] The Face pictures (M72) and the 32 added hairstyles (M71)
- [ ] The seams' numbers on the board, **#** button (2026-12-11)
- [ ] The measured fabric's dialog (M62)
- [ ] The photo scene's panel and its live preview (M42b)
- [ ] The Relief row of a fabric (M43)
- [ ] The children's controls: Adult | Child, the age, the charts, the cards (M39)
- [ ] The fabrics of 2026-12-18 draped (linen, viscose, velvet…): only the
  satin was

M78, M79, M81, M82, M84, M87 and M88 were tried on 2026-12-22: small
adjustments will come later as change requests, nothing blocks.

## To do, not scheduled

| | # | Milestone | What it gives | Spec |
|:-:|---|---|---|---|
| ⬜ | M52 | Pattern refitting to a body | A pattern made for one body is altered for a scanned one: the pieces change so that the drape fits as it did | [54](docs/specs/54-pattern-refit.md), proposed, with a go/no-go gate |
| ⬜ | M80 | Grade rule tables (`.rul`) | A graded shirt goes out as a DXF and its `.rul`, and comes back with the same sizes | none yet |
| ⬜ | M83 | Freeze a piece, slash and spread | A draped bodice is frozen while the skirt is worked on; a panel is slashed and spread into a flare | none yet |
| ⬜ | M85 | Bustier template, with boning | A strapless sweetheart bustier stays up without straps or pins | none yet |
| ⬜ | M86 | Volume under a skirt | A petticoat or a hoop holds a ball gown's skirt off the legs, at rest and walking | none yet |
| ⬜ | M89 | Lace | A lace overlay shows the body through its motif, in 3D and in photos | none yet |
| ⬜ | M101 | Shoes on the avatar | Several kinds to choose from, for nicer renders and motions | none yet |
| ⬜ | M102 | Buttoned fronts with both facings | A jacket buttoned up, both fronts faced, drapes without a tangle, its lapels folded | none yet |

### Notes for the milestones without a spec

- **M80**: the ASTM rule table written next to the DXF-AAMA and read back
  with it.
- **M83**: a frozen piece keeps its drape and still holds the others;
  then a piece cut along a line and opened by an angle or a width.
- **M85**: sweetheart or straight, darts or princess seams; bones along
  seams or lines, stiff along their length. Off the shoulder also asked.
- **M86**: petticoat, crinoline, hoops, tulle that puffs.
- **M89**: a cut-out motif, not the even openness of the sheer fabrics.
- **M94**: placements with their own axes, not the body's; hair that
  holds a hat (a smooth volume around the hairstyle, not strands). Look
  first, and early, at why a band sewn to itself in one piece crossed
  itself (159 crossings).
- **M101** (2026-12-28): sneakers, pumps, boots, sandals…, shown like the
  hair and the underwear in the 3D view, photos and motions. To settle:
  models drawn by us or under a licence that allows commercial
  redistribution (`CLAUDE.md` §1, provenance in
  `assets/avatars/README.md`); fitted to the foot of every body, children
  included; heels, which change the foot's pose and the body's height, so
  hems too; the foot's roll in the walk; trouser hems and long skirts
  colliding with the shoe; the exports.
- **M102**: the order is facing, front, facing, front, which the layers of
  whole pieces cannot say (spec 68, Limits). Tried and failed: layers of
  its own for the faced part of the buttonholes’ front (docs/physics.md,
  "A folded lapel"). Also: a lapel laid flat on a front left open crosses
  the other front in the middle, and on the CPU a facing sometimes comes
  through the front at the waist over a walk.

## Stopped, set aside, dropped

| | # | Milestone | Why | Where |
|:-:|---|---|---|---|
| ⏸ | M45 | Self-collision by contacts | Stopped at its gate 2026-11-30: too costly, and our drapes start tangled | [39](docs/specs/39-self-collision.md) |
| ⏸ | M61 | Pieces that start apart | Closed 2026-12-07: step 1 and two fixes kept, steps 2–3 measured only | [48](docs/specs/48-start-apart.md) |
| ⏸ | M74 | Contacts that cannot cross (Divide and Truncate) | Stopped 2026-12-18 at its first measure: it could prevent 8 % of the crossings on the CPU, 17 % on the GPU, half was asked | [physics](docs/physics.md) |
| ⏸ | M75 | A finer cloth mesh | Set aside 2026-12-19: 12 mm judged no better by the maintainer; 25 mm kept | [physics](docs/physics.md), "Mesh size" |
| ❌ | M44 | Fabric presets from open measurements | Dropped 2026-12-02: the data found has no licence that allows commercial use. To reopen if some appears; the user's own measurements are M62 | — |

## Done

Tried by the maintainer or covered by tests; what is left on them is in
[Open points](#open-points).

| | # | Milestone | Done | Spec |
|:-:|---|---|---|---|
| ✅ | M0 | Bootstrap | 2026-11 | — |
| ✅ | M1 | Document, commands, CLI | 2026-11 | [06](docs/specs/06-project-files.md), [08](docs/specs/08-command-layer.md), [10](docs/specs/10-cli.md) |
| ✅ | M2 | Geometry, 2D export, headless MCP | 2026-11 | [07](docs/specs/07-import-export.md), [09](docs/specs/09-mcp-connector.md) |
| ✅ | M3 | Flutter + Rust, design system, 2D editor | 2026-11 | [01](docs/specs/01-pattern-editor.md) |
| ✅ | M4–M7 | Simulation, avatar, sewing, materials | 2026-11-15 | [02](docs/specs/02-sewing.md), [03](docs/specs/03-arrangement.md), [04](docs/specs/04-simulation.md), [05](docs/specs/05-fabric-materials.md) |
| ✅ | M8 | 3D → 2D editing | 2026-11-15 | [13](docs/specs/13-3d-to-2d-editing.md) |
| ✅ | M9 | glTF export, attached MCP | 2026-11 | [09](docs/specs/09-mcp-connector.md), [15](docs/specs/15-game-export.md) |
| ✅ | M10 | Templates, guided flow: **v0.1** | 2026-11-16 | [11](docs/specs/11-templates-guided-flow.md) |
| ✅ | M11 | Pattern drafting tools | 2026-11-16 | [01](docs/specs/01-pattern-editor.md) |
| ✅ | M12 | Drafting tools 2: curves, cut | 2026-11-16 | [16](docs/specs/16-cut.md) |
| ✅ | M13 | Pattern interchange: DXF, SVG, PDF | 2026-11-16 | [07](docs/specs/07-import-export.md) |
| ✅ | M14 | Photorealistic rendering | 2026-11-17 | [14](docs/specs/14-photoreal-rendering.md) |
| ✅ | M15 | Game-ready export | 2026-11-19 | [15](docs/specs/15-game-export.md) |
| ✅ | M16 | Zero-copy views on Windows and Linux | 2026-12-09 | — |
| ✅ | M17 | GPU cloth solver | 2026-11-17 | [physics](docs/physics.md) |
| ✅ | M18 | Trousers and shirt templates | 2026-11-17 | [11](docs/specs/11-templates-guided-flow.md) |
| ✅ | M19 | Layers and several garments | 2026-11-19 | [17](docs/specs/17-garments-layers.md) |
| ✅ | M20 | Trims: buttons and zippers | 2026-11-19 | [26](docs/specs/26-trims.md) |
| ✅ | M21 | Textures and prints | 2026-11-19 | [25](docs/specs/25-textures-prints.md) |
| ✅ | M22 | Grading and sizes | 2026-11-18 | [18](docs/specs/18-grading.md) |
| ✅ | M23 | Animated avatars | 2026-11-19 | [22](docs/specs/22-animated-avatars.md) |
| ✅ | M24 | Fit maps and virtual tape measure | 2026-11-19 | [24](docs/specs/24-fit-maps-tape.md) |
| ✅ | M25 | Maximized views | 2026-11-18 | — |
| ✅ | M26 | History, editing comfort, long steps | 2026-11-18 | — |
| ✅ | M27 | Constraints and symmetry | 2026-11-18 | [19](docs/specs/19-constraints.md) |
| ✅ | M28 | Parametric patterns | 2026-11-18 | [20](docs/specs/20-parametric.md), [28](docs/specs/28-parametric-import.md) |
| ✅ | M29 | Construction details | 2026-11-18 | [21](docs/specs/21-construction-details.md) |
| ✅ | M30 | Production: marker, yardage, tech pack, projector | 2026-11-19 | [23](docs/specs/23-production.md) |
| ✅ | M31 | Imported avatars | 2026-11-19 | [27](docs/specs/27-imported-avatars.md) |
| ✅ | M32 | Editor finishing | 2026-11-18 | — |
| ✅ | M33 | Body measurements | 2026-11-23 | [29](docs/specs/29-body-measurements.md) |
| ✅ | M34 | Construction details 2: elastic, topstitching, interfacing, quilting | 2026-11-24 | [31](docs/specs/31-construction-details-2.md) |
| ✅ | M35 | Sketching on the board: the action bar | 2026-11-24 | [30](docs/specs/30-action-bar.md) |
| ✅ | M36 | Natural motions | 2026-11-25 | [22](docs/specs/22-animated-avatars.md) |
| ✅ | M37 | Imported avatars in motion, game export checked | 2026-11-25 | [15](docs/specs/15-game-export.md), [27](docs/specs/27-imported-avatars.md) |
| ✅ | M38 | Pattern library | 2026-11-25 | [32](docs/specs/32-pattern-library.md) |
| ✅ | M39 | Children | 2026-11-26 | [33](docs/specs/33-children.md) |
| ✅ | M40 | Body scans in PLY and STL | 2026-11-26 | [27](docs/specs/27-imported-avatars.md) |
| ✅ | M41 | Diagnostic report | 2026-11-26 | [34](docs/specs/34-diagnostic-report.md) |
| ✅ | M42, M42b | The user's own HDRI, photo scene | 2026-11-26 | [35](docs/specs/35-environment-lighting.md) |
| ✅ | M43 | Fabric relief | 2026-11-30 | [40](docs/specs/40-fabric-relief.md) |
| ✅ | M46 | Objects: projects without a body | 2026-11-28 | [36](docs/specs/36-objects.md) |
| ✅ | M47 | The body at creation | 2026-11-28 | [37](docs/specs/37-body-at-creation.md) |
| ✅ | M48 | Sizes and units of the user's region | 2026-11-28 | [38](docs/specs/38-region.md) |
| ✅ | M49 | Pattern files (`.r3dp`) | 2026-11-30 | [41](docs/specs/41-pattern-file.md) |
| ✅ | M50 | Untangling the drape | 2026-12-02 | [42](docs/specs/42-untangling.md) |
| ✅ | M51 | A drape robustness corpus | 2026-12-02 | [43](docs/specs/43-garmentcode-corpus.md) |
| ✅ | M53 | Project versions | 2026-12-03 | [44](docs/specs/44-project-versions.md) |
| ✅ | M54 | Panning the 3D view | 2026-12-03 | [12](docs/specs/12-synced-views.md) |
| ✅ | M55 | Fitting and arranging the board | 2026-12-03 | [01](docs/specs/01-pattern-editor.md) |
| ✅ | M56 | Flared pieces start as cones | 2026-12-03 | [45](docs/specs/45-flared-starts.md) |
| ✅ | M57 | Sleeves of several pieces start as one tube | 2026-12-04 | [46](docs/specs/46-sleeve-starts.md) |
| ✅ | M58 | A waist that holds | 2026-12-09 | [53](docs/specs/53-waist-hold.md) |
| ✅ | M59 | Self-crossings in the corpus report | 2026-12-04 | [43](docs/specs/43-garmentcode-corpus.md) |
| ✅ | M60 | The online pattern library | 2026-12-04 | [47](docs/specs/47-online-library.md) |
| ✅ | M62 | The user's own fabric, measured | 2026-12-07 | [49](docs/specs/49-measured-fabric.md) |
| ✅ | M63 | Spanish, Italian and Chinese | 2026-12-07 | [50](docs/specs/50-ui-languages.md) |
| ✅ | M65 | Cloth stiffer while it is sewn | 2026-12-11 | [57](docs/specs/57-stiffer-while-sewn.md) |
| ✅ | M66 | Drawing pieces with ease | 2026-12-10 | [56](docs/specs/56-drawing-pieces.md) |
| ✅ | M67 | Underwear on the avatar | 2026-12-11 | [58](docs/specs/58-underwear.md) |
| ✅ | M70 | Show or hide a garment in the 3D view | 2026-12-15 | [60](docs/specs/60-hide-garment-3d.md) |
| ✅ | M71 | The body's appearance on a side of its own | 2026-12-15 | [61](docs/specs/61-body-appearance.md) |
| ✅ | M72 | Several faces for the avatar | 2026-12-15 | [62](docs/specs/62-faces.md) |
| ✅ | M73 | A sound cloth engine | 2026-12-18 | [physics](docs/physics.md) |
| ✅ | M76 | Cloth that folds and moves like cloth | 2026-12-20 | [physics](docs/physics.md) |
| ✅ | M78 | Colour in the app, contrast fabrics | 2026-12-21 | [65](docs/specs/65-colour-and-contrast-fabrics.md) |
| ✅ | M79 | Several layers sewn on one edge | 2026-12-21 | [68](docs/specs/68-layers-on-an-edge.md) |
| ✅ | M81 | An image placed on a piece | 2026-12-21 | [66](docs/specs/66-image-on-a-piece.md) |
| ✅ | M82 | Small drafting tools | 2026-12-21 | [64](docs/specs/64-small-drafting-tools.md) |
| ✅ | M84 | The right panel, redesigned | 2026-12-21 | [63](docs/specs/63-right-panel.md) |
| ✅ | M87 | Flounces, straps, bias bindings | 2026-12-22 | [69](docs/specs/69-flounces-straps-bindings.md) |
| ✅ | M88 | Necklines in the templates | 2026-12-21 | [67](docs/specs/67-necklines.md) |
| ✅ | M92 | Grading garments drawn by hand | 2026-12-29 | [72](docs/specs/72-grade-drawn-garments.md) |
| ✅ | M95 | Pins that follow the body | 2026-12-29 | [75](docs/specs/75-pins-follow-the-body.md) |
| ✅ | M99 | Add ease | 2026-12-29 | [77](docs/specs/77-add-ease.md) |

## Open points

Noted when a milestone closed or in a test report; **recheck one before
taking it up**, the engine has changed much since M73. Tick it or delete
it once settled.

### The maintainer's own

- [ ] Upload `target/makehuman-data-a8bc2d54-2.zip` (the faces) to the
  release `makehuman` of `jbm-home/rustle3d-resources`
- [ ] Give the agent's project of 2026-12-24 (M77's cause, the gathered
  point below)
- [ ] Try a USD and an FBX export in Maya, 3ds Max or Unreal (M68)
- [ ] The Spanish, Italian and Chinese texts reread by native speakers (M63)
- [ ] Should photos and exports leave out a hidden garment? (M70)
- [ ] Is 5 cm the right limit for a pin to follow the body? (M95)
- [ ] Do the hoodie, sweatshirt, joggers and leggings templates leave
  jersey for sweatshirting and stretch knit?

### Drape

- [ ] A piece pinned in front of the shoulders, the pin following the
  body: the cloth goes inside the body (M95, tried 2026-12-29)
- [ ] An open front with a facing: the fronts cross, the garment creases
  and rides up to the waist, to the chest in a walk; without the facing
  it hangs open (M100, seen 2026-12-29 on the shirt without its buttons)
- [ ] A silk hem caught by the leg while walking; seams left open at one
  point (M76)
- [ ] The earlier compensations (×12 while sewn, untangling), each tried
  off (M76)
- [ ] A gathered point that crossed itself 132 times, not reproduced: 12
  drapes on the CPU give none; the agent's ran on the GPU. 200 mm or more
  gathered onto a 30 mm strap leaves its seam 5 to 10 mm open
- [ ] An elastic on an edge also sewn to another garment brings the
  agitation back; agitation after an engine rebuild (`continue_at`); the
  waist landmark about 6 cm low (M73)
- [ ] Test.r3d (smocked top) still flutters a little under the arms:
  accepted 2026-12-18 (M73)
- [ ] The start poses of the corpus's patterns: most knots left at rest
  are born there (M74)
- [ ] Tops with one bare shoulder (the sleeve pulled into a rope); the
  shoulder tip 10–23 mm open on 3 patterns (M57)
- [ ] The corpus on several batches, and in CI (M51)
- [ ] The wide pleated trousers and other wide sizes: hold at the waist by
  friction only (a 52's trousers settle under the belly, a denim A-line
  skirt slides off Men L); a women's 52 shirt parts below its last button
  (no darts) (M18, M22)
- [ ] The 8 patterns of the night collection made before schema v32, whose
  pieces were deleted or added, are not drafted again for another body
- [ ] From the same collection, draped badly on 2026-12-04 and not said
  fixed since: the striped Bermuda (a leg rolled up), the cropped hoodie
  (twisted), the workwear overshirt (a fold at the hip)
- [ ] B5: drapes never `settled` after 600 frames (recheck: M73 and M93
  changed the measure)
- [ ] B7: circle skirts with no ease at the waist slide and drag what is
  under them (recheck: M73 holds the band)
- [ ] The start pose of a waistband over a circle skirt: its ends jump
  9 cm inward, the side seams start 24 cm open (recheck: left to M73)
- [ ] A circle skirt of two halves without a waistband slides off the
  hips, its waist on the bias (M51)
- [ ] Straps, or any seam, whose two sides start with the body between
  them: reported or refused when sewn
- [ ] A layer offset for skirts worn over each other at the same waist
- [ ] Edge–edge contacts between garments; point–triangle contacts within
  one (M19)
- [ ] Bending across seams: a collar turns freely at its neckline (M34)
- [ ] Gathers finer than about 8 mm (the mesh along an elastic); quilting
  with two simulated layers and a padding volume (M34)
- [ ] A signed distance to a moving body, in the diagnostic report (M41)
- [ ] An object resting on a table; stuffing per garment; a tote bag's
  handles wave a little (M46)

### Speed

- [ ] M69: the first 0.6 s of the ball gown (78 to 150 ms a frame), the
  body's preparation (one core, several seconds), a weak GPU, a smocked
  outfit, the drawing
- [ ] M69's leads not tried: contacts looked for less often, a coarser
  cloth while working and a fine one at rest or for photos, garments at
  rest put to sleep, frames drawn at a steady rate
- [ ] A shirt and trousers: contacts between garments take more than half
  of a step; a hash of its own for self-collision is the lever (M19)
- [ ] A graded template takes about 6 s to add on 9 sizes (M22)

### Tests

- [ ] `a_sleeve_hem_gathers_to_its_elastic` is red on the maintainer's Mac
  (0.80 of its elastic, 0.9 wanted), since M73 step 4 (`0f674b4`)
- [ ] `a_new_body_starts_the_drape_again` fails now and then: it should
  wait for the step, not 200 ms
- [ ] macOS: `trousers_fit_a_mens_body` and
  `edits_carry_the_drape_over_without_a_jump` were just under their
  threshold before M73
- [ ] Two bounds widened by the cup's body on 2026-12-08: a free sleeve
  hem at 0.95 of its elastic, the trousers' hem 7 mm above the floor
- [ ] A T-shirt at rest on an Intel Iris Xe:
  `cargo test -p r3d-sim-gpu --test garments a_t_shirt_comes_to_rest`
- [ ] `scripts/godot-check.sh`: its first run, in CI or locally; Unity,
  Unreal and Blender by hand with spec 15's list (M37)
- [ ] PLY and STL on a real scanner's file (M40)

### Agents (MCP and CLI)

From the ball gown of 2026-12-15 (B-numbers are the report's):

- [ ] B2, B3: a background `simulate` that really stops when cancelled,
  and tells its progress (recheck: the app's Stop came on 2026-12-14)
- [ ] B4: 15 940 % strain at a degenerate triangle, in `fit.report` and
  the app
- [ ] B6: the `dress` template's waist at the body's waist whatever its
  length
- [ ] B8: 170 to 360 ms a frame headless with 10 pieces and flounces (CPU)
- [ ] B11: `panel.place`'s `top_cm` is the bounding box's top: moving the
  top points moves the piece in 3D
- [ ] B13: `render_board` zoomed on a piece or a garment
- [ ] B16: a stiff crease at a hem 1 mm above the floor
- [ ] B17: a neckline deepened from 11 to 16 cm changed little in 3D
- [ ] A quick low-resolution preview, front and back, before the drape
  ends; points on the body's surface for pins; stiffness and weight
  settings for a fabric; swags
- Rule: what an agent can do and a person would want is offered in the app
  too, and the other way round (2026-12-24)
- What worked, to keep (2026-12-15): answers at once, a clear
  `project.summary`; `template.apply` sewn and placed in one call; `batch`
  as one undo step; partial seams; `drape.diagnose` and `fit.report`;
  photos in about 1 s; errors with stable codes
- [ ] Marking faces with the mouse in the 3D view and copying the report
  for an agent (M41)

### Drafting and sewing

- [ ] Constraints on internal lines (their points need an identity: a
  schema change); a notch as the end of a distance; construction lines
  moved by their constraints; a point snapped on a crossing that stays
  there; single-letter keys for the action bar; a named dimension graded
  without a formula (M35)
- [ ] A gathering curve; cutting a piece and its linked copy together;
  holes in mirror copies and symmetric pieces; seam allowance inside holes
  (M11, M12, M32)
- [ ] A waistband and darts on the trousers; darts on the shirt; an
  elastic-cuff shirt (M18, M34)
- [ ] Notches graded on their own (M22)
- [ ] Seamly2D and Valentina: `parallelCurve`, `graduatedCurve`,
  `ellipticalArcWithLength`, the union of pieces, their measurement files
  into ours; seam allowances that change along the outline (M28, M33)
- [ ] Elastics, topstitches, buttons and the like copied with a pasted or
  mirrored piece (M20, M34)
- [ ] A button's own colour and shape; vertical buttonholes drawn along
  the band; a button on the trousers' waistband; snaps and hooks; bands of
  a shirt that may cross near a button (M20)
- [ ] The Zipper tool on part of an edge: agents can (M20)
- [ ] Zippers opening from both ends, separating, invisible (M98)
- [ ] Prints: pieces placed by dragging over the print, stripes matched in
  the marker, another print inside the cloth, prints shared across
  projects (M21)
- [ ] Children: the bodysuit's envelope neckline, snaps, bound leg
  openings (M39)
- [ ] The picked garment lit up in 3D (M84)

### Body and motion

- [ ] The other measurements in the user's presets and at creation; wrist,
  knee, ankle, front waist length, waist height and crotch depth on the 3D
  body; the model's arms are short (51 cm at 168 cm, about 58 usual) and
  its joints thin (M33, M47)
- [ ] The shirt's sleeve is 2 cm shorter than the arm, because a tucked
  shirt showed through the trousers (M33; recheck since M73)
- [ ] Bodies from 14 to 18 mixed with the adult's; a baby's hip height
  wanders; a child's own gait (M39)
- [ ] Arms straight overhead; walking along a path; a deeper knee bend
  (7° for 15–20°); a narrower standing stance; feet that slide at the
  stop; a timeline and a video of a motion (M23, M36)
- [ ] Imported bodies: hands and feet keep the forearms' and shins' turn;
  extra bones follow ours; one body per size; arrangement points fitted
  as the garment drapes, or guessed on a T pose; templates placed from
  those points; the distance field of large scans kept on disk; compressed
  glTF; a silhouette (M31, M37, M47)
- [ ] Hair: a slightly dark crown from behind; not checked in a walk

### Photos and exports

- [ ] OpenEXR; light bounced off the garment onto the floor; the preview
  refreshed while the drape runs (M42)
- [ ] Hardware ray queries (unsafe, experimental in wgpu); cloth thickness
  at the edges (M14)
- [ ] Anisotropic highlights for satin; the relief in the OBJ and
  game-ready exports (M43)
- [ ] Trims in the glTF and OBJ exports (M20)
- [ ] Game export: `MSFT_lod`, roughness or sheen maps, stitches in the
  baked textures, engines' linear blend at elbows and shoulders (M15, M34,
  M36)
- [ ] Choosing Blender's program in the app, for FBX (M68)
- [ ] DXF: seams (the format has none), binary files, pieces with holes;
  PDFs whose pages hold different parts of a pattern; the tiling preview
  (M13)

### Production and fit

- [ ] Trims in the bill of materials; the projector full screen with
  keystone correction; points of measure named by the user (M30)
- [ ] The marker: true-shape nesting, a gap between pieces, one-way,
  folded or stacked fabric, several garments in one; PDF pages over 5 m
  for Acrobat (M30)
- [ ] A stress map and a pressure map; a tape that follows moving cloth;
  the length of a neckline or an armhole (M24)

## Later

Ideas kept in mind, the architecture ready, nothing scheduled:

- A community fabric library under CC0, from fabrics measured with M62
  (only data whose licence allows commercial use)
- A turntable video of the photo render, or a runway walk
- Step-by-step sewing instructions made from the seams (needs a sewing
  order)
- Bodies imported from OpenUSD (`.usda`; `.usdc` and `.usdz` need a binary
  reader)
- A finer cloth mesh, once the engine is faster (`docs/physics.md`, "Mesh
  size"), or finer only where the cloth folds (near seams, gathers,
  pleats), sized as in Zhang et al., SIGGRAPH 2025
- A learned cloth solver (NeDO, Zhou et al. 2026): not planned, its
  weights were trained on SMPL bodies (`CLAUDE.md` §1) and on much softer
  cloth. The first test would be a hanging cotton strip at 8 000 N/m
- Chinese garment sizes (GB/T 1335)
- Picking points and notches in 3D
- Signed packages

## Older briefs and reports

The maintainer's briefs that specs cite as "ROADMAP Mxx" and the test
reports of 2026-11-24 to 2026-12-24 were in this file until it was
rewritten on 2026-12-28: `git show ac30eff:ROADMAP.md`; the briefs before
2026-11-20 are further back in its history.
