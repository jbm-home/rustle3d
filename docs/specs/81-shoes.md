# 81 — Shoes on the avatar

Provenance: maintainer's functional brief (ROADMAP M101, 2026-12-28:
several kinds to choose from, for nicer renders and motions); the CC0
MakeHuman system assets already used for the skins and the hair
(`assets/avatars/README.md`), whose shoes were looked at on 2026-12-29, and
its community's shoe packs, looked at the same day; our
own specs 22, 52, 58 and 61; general knowledge of footwear.

## Status

Step 1 (flat shoes) done, tried in the app on 2026-12-29. Step 2: ballet
flats and ankle boots done and tried in the app the same day; tall boots
and sandals are left. Step 3 is not started.

The maintainer found that the shoes worked but did not look good. Their
looks were redone on 2026-12-31 (see "Looks"), to be tried in the app;
other kinds come after.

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
  recall a brand, and the blue one's image is a photo of a branded shoe:
  both are left out. The trainer is the camouflage one, in grey.

## Behavior

### Step 1: flat shoes

- **Shoes** in the body's appearance: none (default), **Town**, **Plain**,
  **Trainers**, each in a few colours, tinted as the hair is.
- They fit every body of ours, children too: a shoe takes the shape its
  foot took from the pack's own body, its sole kept level
  (`r3d_avatar::shoes`). An imported body and the dress form have none.
- **Socks**: none. They part easily from the shoes, but only their top
  would be seen, and the ankle is skinned as it is.
- They do not bend at the ball of the foot: our skeleton has one bone per
  foot. The foot rolls over the step in one piece, barefoot too.
- The shoe stands on the floor and not in it: the floor is lowered by the
  sole instead of the body being raised, which comes to the same, and every
  height stored in the project (`top_cm`, pins) stays measured on the bare
  body. The 3D exports put the floor back at 0.
- The cloth meets the shoe: the foot's part of the collider is the shoe's.
- Photos, the tech pack, renders for agents and the 3D exports show them.

### Step 2: more kinds

None in the system archive; the community's three packs have 59 pairs
(shoes01 under CC0, shoes02 and shoes03 under CC-BY).

- **Ballet flats**, **Flats with a bow**, **Ankle boots** and **Long-toe
  boots**, all four CC0 and by one author, tinted and fitted as step 1's.
- An ankle boot bends at the ankle: each of its points goes with the foot
  and the lower leg as the skin near it does. The others stay in one piece
  with the foot.
- The body's skin is in large triangles there and came through at the
  opening: when the pack is made, the shoe is moved 2.5 mm out of the skin
  that shows, a boot 5 mm. Since 2026-12-31 step 1's are too.
- Left: tall boots (riding boots, CC-BY) and sandals (crossed flip-flops,
  CC-BY). A sandal is open between its straps, and has to be made a solid
  for the cloth.
- Not used: about ten pairs whose file says AGPL3 where the pack says CC0
  or CC-BY (the strappy sandals among them); trainers that recall a brand;
  pairs of 15 000 to 150 000 faces; cloth shoes with a strap, too coarse.

### Looks

- A shoe keeps the shape its author drew: laid on the pack's body by one
  affine map, not hung from the skin point by point, which printed the toes
  in it and buckled the soles. What moves it out of the skin is spread over
  2 cm, and what makes it follow another body's foot over 1.2 cm (less, the
  toes show; more, a man's heel comes out).
- Leather with its bumps: the packs' normal maps for the town shoes and the
  boots, in the 3D view, photos and exports. The ballet flats' holds a weave
  too fine to be seen; the plain shoes and the trainers have none.
- The upper's image keeps a contrast of 2.5 at most, so that a pair drawn
  black does not look stained in tan or white.
- Every sole keeps its own colour: dark, off-white under the trainers.

### Step 3: heels

- A heel height (0 to 10 cm) for pumps and boots. The foot points down, the
  ankle rises, the body stands higher: hems are judged at that height.
- The walk's strike and push-off angles change with the heel.

## Commands

- `avatar.set_shoes { style, colour? }`; `avatar.get` gives them (`shoes`)
  and the sole's height (`sole_cm`).
- Schema v52: `shoes` on the avatar, absent: barefoot. Migration, golden file.
- The kind changes the drape (its fingerprint), the colour does not.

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

- Socks hidden; showing them is an option, not a must (left out, see step 1).
- The flat shoes first; the other kinds from the community's packs rather
  than drawn by us (changed after step 1).

## Acceptance criteria

- On women's 34 to 54, men's, a child of 4 and a baby: no toe through the
  shoe, the sole on the floor within 2 mm, standing and over a walk.
- Barefoot projects drape as before, to the bit, on the CPU.
- Long trousers and a floor-length dress over shoes: no cloth inside the
  shoe beyond 3 mm after a walk, on both solvers.
- Every command round-trips.
