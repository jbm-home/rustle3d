# 74 — A drape that blows up stops

Provenance: maintainer's functional brief (ROADMAP M77; B1 of the
2026-12-15 report, from an agent's test over MCP); our own specs 04, 27
and 53, our solver's code and measurements made on it for this spec
(2026-12-28); general knowledge of cloth simulation. The solver's papers
are those already cited in docs/physics.md; nothing new is taken from one.

## Status

Approved 2026-12-28, after a critical review the same day (the
speed threshold, the return to an earlier state and the gradual pins of
the first version are dropped: see "Considered and left out"). Steps 1
and 2 coded the same day; the app not yet tried by hand. Step 3 waits for
the agent's project. Before M95 (pins that follow the body).

## User story

As an agent, I pin a neckline at points I estimated. One is 2 m too high:
`simulate` refuses at once and names the pin and the distance. If a
drape does blow up, it stops with an error that says which piece gave
way and where, and no ruined drape is kept.

In the app, the same thing pauses the drape with a message; I remove the
pin and start again.

## Today

- Only a position that is not a number stops a drape
  (`StepError::Diverged`, CPU and GPU). Cloth thrown metres away goes
  on.
- Headless, that stop is an internal error: "the simulation diverged",
  no piece, no place, no drape kept.
- In the app, the simulation thread stops stepping. The app then takes
  the stop for a graphics card failure: it rebuilds on the CPU, for the
  rest of the session. If the CPU fails too, the cloth stays still, still
  "running", with no message.
- A pin's cloth, the 3 cm around it, is put at the pin before the first
  frame, whatever the distance. Nothing checks where a pin is.

Measured on the CPU, on small projects made for it (speed: the farthest
move of a point in a frame, times 60):

| Drape | Frame 1 | Later | End |
|---|---|---|---|
| Sheath with straps, no pin | 7 m/s | 3 at most, 1 walking | sound |
| Hoodie, no body | 16 m/s | 4.5, falling | sound |
| Seven rough pins at the neckline, some inside the body | 14 m/s | 2.4 | hem 18 cm up, cloth inside the body, 23 crossings |
| Two pins 1.2 m apart for 26 cm of cloth | 31–39 m/s | under 3 | cloth stretched many times over, still |
| One pin 2 m too high | 122–143 m/s | 8 to 20 | the dress hangs in the air, `fallen` empty |
| Unsewn sheet, one pin 0.9 m above it | 117 m/s | 75, then calm | sound after 20 frames |

- Pins that make no sense ruin a drape quietly: most of these are slower
  than a sound garment's first frame. Our docs record seams snapping shut
  at 20 to 35 m/s on sound drapes (physics.md).
- **The report's blow-up is not explained.** Seven pins, 19 956 m/s: the
  worst jump above gives 143. Its project is not on this machine. Other
  causes are possible: the degenerate triangle of B4, in the same
  project; a pin added by an agent to a drape already running, past the
  quiet sewing phase. The 25 minutes may be drapes never stopped (B2).

## Behavior

### A pin that cannot be right is refused

| Pin | Limit | Code |
|---|---|---|
| Far from its cloth | over 1 m | `pin.far` |
| Inside the body | over 2 cm deep | `pin.in_body` |
| Too far from another pin of its piece | over 1.5 × their distance on the pattern | `pin.apart` |

- One check, made when a drape is prepared, for the app and `simulate`
  alike. Distances are from where the cloth starts or, in a drape that
  goes on after an edit, from where it is.
- `simulate` fails before the first frame. The error names every such
  pin, its piece and the distance in mm.
- The app pauses, the cloth as it was, with a message naming the pins and
  their pieces. Removing them is enough to go on.
- `pin.add` itself stays as it is: where cloth starts and where the body
  is depend on the rest of the project, which may change afterwards.
- 2 cm is as deep as the body pushes cloth out (its distance field's
  band). Telling a point deeper than that from one outside needs a test
  the field does not give.
- Pins on two pieces sewn together are not compared.
- A pin far off or inside the body is not compared with the others, which
  are not at fault.
- The distance on the pattern goes round a slit, a notch or a hole when
  the straight line between the pins leaves the piece: the two sides of a
  slit, side by side on the pattern, may be pinned well apart.
- In a drape that goes on, the body is taken as it stands then, and a pin
  the drape already had is not looked for in it again: a leg may walk
  into a pin that was right.

### A blow-up stops the drape

A drape has blown up when, after a frame, a position is not a number or
**a point is where no cloth can be**: outside the box around the body
(over its whole motion), the start, the pins, the pointer pulling the
cloth and the floor, grown on every side by the longest dimension of the
largest piece and, over a floor, sideways by the box's own height too.
The second part was added when it was coded: a loose 15 cm patch dropped
from the chest glances off the body and slides 30 cm behind it, out of
the first box.

- It says nothing of speed, so no sound drape can come near it: cloth
  falling to the floor, a train or a veil stay well inside.
- It catches cloth that is thrown away (70 to 167 m in M56, 332 m a frame
  in the report) in a frame or two. It does not catch a drape ruined on
  the spot: refusing the pins does that, and `crossings`, `settled`
  and `fallen` report it.
- What gave way is the point farthest out: its piece, the place on the
  pattern (mm), and the time.

**`simulate`** fails with `simulate.blew_up` (`panel`, `name`, `at`,
`time_s`). It writes no drape: kept, it would pass for up to date in
renders and exports.

**The app** puts the cloth back where it starts, paused, with a message
where fallen pieces are named: "The drape blew up at *Front*. Check its
pins, its seams and its size, then start again." It never changes to the
CPU for that: only a graphics card that fails does.

## Steps

1. The refusals, in the app and headless.
2. The stop, on both backends, and the app's message.
3. The report's blow-up, once the agent's project is at hand: find its
   cause and fix it where it is. Until then M77 limits the harm and does
   not claim the cure.

## Considered and left out

- **A speed limit** (1 m in a frame): in the cases above it fires only on
  a pin's jump, once on a drape that recovers by itself, and misses four
  ruined ones. The first frame is not a speed either: it is the start's
  gaps closed at once, larger on larger garments. After frame 3, sound
  drapes stay under 5 m/s and the bad ones run at 8 to 50, but on four
  garments: a rule of that kind would need the templates, every size,
  the motions and the corpus first.
- **Stretch**: a sound sheath reads 1 106 % at one triangle of a strap; a
  dress hanging in the air, 12 %.
- **Going back to the last sound state**: a drape is deterministic, so
  playing on from there blows up again, and the solver cannot be set back
  without losing its welds and its untangling.
- **Pins that pull in gradually**: a pin at the wrong place ruins the
  drape as surely slowly, and the cloth it holds would go through the
  body on its way. A right one, up to 1 m away, settles today. To be
  looked at with M95, which changes how pins hold.

## Not in this spec

- Pins that follow the body, and their radius (M95).
- Progress and cancelling of a background `simulate` (B2, B3).
- Strain figures at a degenerate triangle (B4).

## Acceptance criteria

- Every template gives the same drape as before, to the bit; none, in any
  size or built-in motion, is refused or stopped. The tote bag still hangs
  from its pins.
- The corpus: no pattern is stopped.
- A pin 2 m too high, one 5 cm inside the body, two 1.2 m apart for 26 cm
  of cloth: each refused before the first frame, and named. A pin 60 cm
  from its cloth is accepted.
- A test scene with a point thrown out of reach stops on both backends at
  the end of that frame and names its piece; no drape is written, and an
  earlier one is left as it was.
- In the app: a refused pin added by an agent to a running drape pauses
  it, and removing the pin lets it go on; after a blow-up, play starts
  again and the backend is still the GPU.
- The pointer can pull cloth as far as the view goes without stopping it.
- The project and its history are unchanged by any of it.
