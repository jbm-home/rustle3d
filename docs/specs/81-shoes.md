# 81 — Shoes on the avatar

Provenance: maintainer's functional brief (ROADMAP M101, 2026-12-28:
several kinds to choose from, for nicer renders and motions); the CC0
MakeHuman system assets already used for the skins and the hair
(`assets/avatars/README.md`), whose shoes were looked at on 2026-12-29; our
own specs 22, 52, 58 and 61; general knowledge of footwear.

## Status

Proposed 2026-12-29; the maintainer's choices of the same day are in.

## User story

As a designer, I give my avatar shoes that go with the outfit, so that a
photo or a walk no longer ends on bare feet, and trousers break on the shoe
as they will when worn.

## Today

- The body is barefoot. Its feet are placed first and the legs reach them
  (spec 22); each foot rolls from the heel to the ball over a step.
- The cloth meets the bare foot.
- The archive `cargo xtask fetch-makehuman` already downloads has six pairs
  under CC0, all flat, with socks, on three meshes of about 1 600 to 2 100
  faces: a lace-up town shoe (brown, black), a plain black shoe, a trainer
  (camouflage, white, blue). The white trainer has three stripes that
  recall a brand: it is left out.

## Behavior

### Step 1: flat shoes

- **Shoes** in the body's appearance: none (default), **Town**, **Plain**,
  **Trainers**, each in a few colours, tinted as the hair is.
- They fit every body of ours, children too, as the hair does: tied to the
  skin's vertices. An imported body has none.
- **Socks** are hidden. A switch shows them, if parting them from the shoe
  proves easy; else there are none.
- They bend at the ball of the foot in the walk, with the foot's bones.
- The body is raised by the sole, so that the shoe stands on the floor and
  not in it. The garment goes up with it: heights stored in the project
  (`top_cm`, pins) stay measured on the bare body.
- The cloth meets the shoe: the foot's part of the collider is the shoe's.
- Photos, the tech pack, renders for agents and the 3D exports show them.

### Step 2: more kinds

Ballerinas, ankle boots, sandals: none in the archive. Either drawn by us,
from a sole's outline and the foot's own surface, or taken from a pack
whose licence allows commercial redistribution. To be chosen after step 1.

### Step 3: heels

- A heel height (0 to 10 cm) for pumps and boots. The foot points down, the
  ankle rises, the body stands higher: hems are judged at that height.
- The walk's strike and push-off angles change with the heel.

## Commands

- `avatar.set_shoes { style, colour?, socks? }`; `avatar.get` gives them and the
  sole's height.
- Schema: `shoes` on the avatar, absent: barefoot. Migration, golden file.

## App

A **Shoes** section in the appearance panel (spec 61), one picture per kind,
as for the hair. They wait for a skin tone, as the hair does.

## Risks

- The distance field of the body is made once per body; one more per pair of
  shoes is about the cost of a hat's (spec 80), kept the same way.
- The sock is part of the mesh: it has to be parted from the shoe, and the
  shoe's opening must look finished without it.
- A foot planted by its bare sole's points must be planted by the shoe's.

## Not in this spec

Shoe design, laces simulated, tights and socks as garments.

## Choices (maintainer, 2026-12-29)

- Socks hidden; showing them is an option, not a must.
- Not answered, so as proposed: the flat shoes first; the source of the
  other kinds is chosen after step 1.

## Acceptance criteria

- On women's 34 to 54, men's, a child of 4 and a baby: no toe through the
  shoe, the sole on the floor within 2 mm, standing and over a walk.
- Barefoot projects drape as before, to the bit, on the CPU.
- Long trousers and a floor-length dress over shoes: no cloth inside the
  shoe beyond 3 mm after a walk, on both solvers.
- Every command round-trips.
