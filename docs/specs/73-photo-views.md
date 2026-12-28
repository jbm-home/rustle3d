# 73 — Views from any side, for photos and renders

Provenance: maintainer's functional brief (ROADMAP M96, 2026-12-24, from
an agent's test over MCP: a hat could not be looked at from above without
setting the photo scene; any angle and a zoom as arguments; a view from
above in the app; the hair's gloss along the strands in photos, a rim
light leaving a white edge on it); our own specs 14, 35, 52 and 61;
general photography knowledge; Kajiya and Kay 1989 and Scheuermann,
SIGGRAPH 2004 sketches (already cited in docs/rendering.md).

## Status

Approved and implemented 2026-12-28 (M96), to be tried by the
maintainer, who settled `top` at 80°. Builds on spec 35. The text result
gives the camera used as `photo_camera`. Nearer than 30 cm, a zoom goes
on through a longer lens.

## User story

As an agent (or a person), I look at a beret from above, then at its band
close up from the back left, in one call each, without changing the
project's photo scene. In the app, I click **Top**.

## Today

- `render_photo` takes four named sides (`front`, `three_quarter`,
  `side`, `back`) and two framings (`garment`, `body`). Anything else goes
  through `photo.set_scene`, which changes the project.
- `render_3d` has one view: three quarters, the whole body.
- The app's camera bar has Front, Side, Back and ¾ (keys 1 to 4).

## Behavior

The same arguments on `render_photo`, `render_3d` and `r3d render`:

| Argument | Values | Meaning |
|---|---|---|
| `camera` | the four sides, and `top` | a named side; `top` is from the front, 80° up |
| `yaw_deg` | any | the turn around the body, 0 from the front, 90 from its left, as in the photo scene |
| `pitch_deg` | −80 to 80 | the height angle, positive from above |
| `frame` | `garment`, `body`, `head`, or a piece's id | what fills the image and what the camera turns about |
| `zoom` | 0.25 to 8, default 1 | closer (over 1) or farther than that framing |

- `yaw_deg` and `pitch_deg` replace the angles of `camera`, each on its
  own: `camera: back, pitch_deg: 40` is the back seen from higher.
- **With a photo scene** (`render_photo`): `camera` or `frame` replace its
  camera, as today. `yaw_deg`, `pitch_deg` and `zoom` alone turn it or
  bring it closer, about the point it looks at.
- Defaults do not change: the same call as today gives the same image.
- Nothing is written in the project. The text result gives the camera
  used, in the photo scene's own terms (`target_mm`, `yaw_deg`,
  `pitch_deg`, `distance_mm`, `focal_mm`), to go on from or to keep with
  `photo.set_scene`.
- An unknown piece, or one not in the drape, is refused; `head` without a
  body too.

**In the app**: **Top** at the end of the camera bar, key 5.

**Hair in photos**: its gloss runs along the strands, as in the 3D view:
two highlights, the second in the hair's colour, in place of the round
one, which turns white at grazing angles under a rim light. The path
tracer samples it as it does its other lobes, without adding energy.

## Steps

1. The arguments, in MCP and the CLI.
2. **Top** in the app.
3. The hair's gloss in photos.

## Not in this spec

- Straight down (90°): the views' up direction is undefined there.
- A camera inside the garment, several views in one image.

## Acceptance criteria

- `render_photo` and `render_3d` without the new arguments give the same
  bytes as before.
- From `top`, a mark on the crown of the head is nearer the camera than
  the feet and in the middle third of the image.
- `zoom: 2` makes a piece about twice as large; `frame` on a piece keeps
  it whole in the image from every side.
- The camera of the text result, given to `photo.set_scene`, makes the
  same photo.
- A render leaves the project and its history unchanged.
- Hair: under each studio, no white edge on black and brown hair; a white
  furnace returns no more light than it gets.
