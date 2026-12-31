# 09 — MCP connector

Provenance: maintainer's functional brief (2026-11-14); Model Context Protocol specification (open).

## Status (2026-12-14)

Implemented: headless (M2) and attached (M9). Attached: the app's Agents
button opens a three-step guide: allow agents (off by default; nothing
listens before), the server's settings to copy into the agent (a JSON
`mcpServers` entry, or the command line of two common agents, naming
the `r3d` shipped next to the app by its full path; or an MCP Bundle,
`rustle3d.mcpb`, saved for desktop assistants that install extensions
from a file: a zip with `manifest.json` (MCPB manifest 0.3) and the
app's icon, whose server is that same `r3d mcp --attach`, so it follows
the app's updates and is made for this machine only), and the live
status with a Disconnect button. Once allowed, the app
then listens on a loopback TCP port and writes the port and a secret
token to `agent.json` in its support folder. `r3d mcp --attach
[--endpoint file]` (`r3d_mcp::relay`) reads it, sends
`R3D-ATTACH <token>` and passes the agent's calls on, with their progress
and cancellation; a wrong token is refused. That server lives as long as
the agent, whether the app is open or not (assistants start it on their
own, and take one that exits for a broken connector): it introduces
itself and lists the tools without the app, connects when it starts and
again at a call that finds no connection (the app opened later, or
restarted with a new port and token). A call that cannot reach the app is
a tool error: `agent.app_not_open` (open the project and allow agents),
`agent.connection_lost` (the app closed during the call, which is not
sent again: it may have been done) or `agent.disconnected`. Several agents may be connected at once (a
desktop assistant starts one server for its chat and another for its
coding sessions; served one after the other, the second timed out
waiting), their calls taking turns on the project; their changes are saved,
go into the app's undo history and show at once (pattern, inspector,
live drape). The board goes back to showing the whole pattern, in a
short glide, when an agent's change leaves a part of it out of view; a
change within the view does not move it, and it stays where the user
panned or zoomed it until **Show every piece**. While a call lasts (more
than 0.4 s), a card over the views says what the agent is doing, with a
bar and a Stop button once the call has reported progress (a drape, a
photo, a template in every size): stopped, the agent gets
`agent.stopped_by_user`. Disconnecting the agents stops their calls
too. The app shows "Agent connected" and Disconnect closes every
agent's session: they do not come back on their own, the app still
listening under the same token tells them so, until the user turns
**Allow AI agents** off and on or restarts the app or the agent. The app
asks for the status, the activity and the agent's changes on a timer,
and never waits for the project to ask.

Actions that only read the project (`simulate`, exports, fit and drape
reports, the online library) run on a copy of it, one at a time: the app
draws and edits meanwhile. When the project changed before the end, the
result has `project_changed: true`, and is of the project as it was at
the start. Changes hold the project while they run, a template graded in
every size included. `avatar_get` gives the body's waist, hips
and crotch heights, to place hand-drafted skirts and trousers.
`render_3d` and `render_photo` in attached mode draw the cached or
starting drape, not the app's live one.

The app's 3D view shows the agent's `simulate` frame by frame, with its
motion, in place of the app's own drape, which is paused. Finished or
stopped, the cloth stays where it is, paused, and the app's solver goes
on from there when the user runs it. The user takes the view back by
editing the pattern, running the drape or pulling the cloth; the agent's
drape then ends unseen. A drape of a project edited since it started is
not shown. The moving cloth of `export_usd` with a `motion` is not shown
either.

## User story
As an AI agent, I can inspect, create and modify garments, run the simulation
and look at the result, either headless or live in the user's open app.

## Behavior
- **Tools generated from the command and query registry**, with the same
  names, schemas and descriptions as `docs/commands.md`.
- **Read tools**: `project_summary`, `list_panels`, `list_seams`,
  `list_materials`, `get_panel_geometry`, `get_sim_state`, `measure`.
- **Write tools**: one per command, plus `batch` (one undoable transaction,
  with an optional `label` for the history), `history_undo`,
  `history_redo`, `history_list` and `history_go_to`.
- **Long tools** (M26): when the client sends a progress token, a graded
  template, a drape or a photo sends `notifications/progress` (parts done, total,
  and a message: the task code and the size). Cancelling the request
  (`notifications/cancelled`) stops the step; nothing is changed. Tool
  calls run off the server's async threads.
- **A drape outlives its call** (2026-12-29): clients give up on a call
  after a minute or so and cancel it, and an outfit takes longer. So
  `simulate` answers after `wait_s` at the latest (0 to 3600, default 45):
  the result, or `running: true` with `done`, `frames`, `crossings` and
  `crossed` as they are so far, the drape going on. The same call on the
  same cloth takes it up again; other parameters or an edit that changes
  the drape start a new one, which ends those no call waits for (agents
  waiting for theirs take turns). Cancelling a call that waits still stops
  its drape, and `simulate_stop` one left going on. The server adds
  `wait_s` itself: the CLI's `simulate` waits to the end.
  `render_turntable` (spec 89), which makes a video, works the same way.
- **Visual feedback**: `render_board` and `render_3d` return PNG images
  (`width`, `height`; implemented in M4). `render_3d` shows the last
  `simulate` result if the document has not changed since, otherwise the
  starting positions, and says which. `render_photo` (M14, spec 14)
  path-traces the same garment in a photo studio: `quality`
  (quick/good/best), `lighting` (studio/soft/dramatic) or
  `environment` (a built-in name or a `.hdr` file in the project) with
  `turn_deg` and `brightness` (M42, spec 35), `camera`
  (front/three_quarter/side/back), `frame` (garment/body), and advanced
  `samples`, `bounces`, `denoise`; the text result gives the time taken.
  Highlighting of ids comes later.
- **Fit** (M24, spec 24): `render_3d` takes `fit_map` (`strain` or
  `gap`) to colour the cloth by how tight it is, a scale bar at the right
  edge; the text result gives the scale and the tightest value with its
  piece. `fit_report` and `fit_tape` are the `fit.report` and `fit.tape`
  actions: strain per piece, tight spots, ease at the chest, waist and
  hips; a tape at a height or a point.
- **Diagnosis** (M41, spec 34): `drape_diagnose` is the
  `drape.diagnose` action: where the drape goes wrong (regions on the
  pattern or the drape, or the worst faces) and why.
- **Prints** (M21, spec 25): `garment_set_print`, `garment_remove_print`
  and `panel_set_print_placement` are the commands; an image must
  already be in the project folder (the server reads and writes nothing
  outside it), e.g. `textures/name.jpg`. `render_board`, `render_3d`,
  `render_photo` and the glTF/OBJ exports show the print.
- **Game-ready export** (M15, spec 15): `export_game` writes a GLB with
  levels of detail, baked normal maps and the garment skinned to the
  avatar's skeleton with its motions, for a `preset` engine; on an
  imported body it needs `skin: false` (`export.no_skeleton`).
- **Imported avatars** (M31, spec 27): `avatar_import` reads an OBJ,
  glTF or GLB body already in the project folder (e.g.
  `avatars/scan.glb`) and drapes on it; `avatar_check` reports what to
  fix before draping; `avatar_orient`, `avatar_set_point`,
  `avatar_guess_points` and `avatar_remove_mesh` correct it. `simulate`
  adds `body_warnings` and refuses a `motion` on an imported body.
- **How the drape ended** (M93): `simulate` returns `settled` (over the
  last second no point strayed by 1.5 cm; `strayed_mm`) and `fallen` (the
  pieces 30 cm or more below where they started; the app names them over
  the 3D view). What only changes looks or names keeps the drape. Every
  command takes `confirm`; only the destructive ones need it.
- **Trims** (M20, spec 26): `button_add`, `button_set`,
  `button_set_closed`, `button_remove`, `zipper_add`, `zipper_set_open`,
  `zipper_remove` and `trim_list`; `simulate` reports `closures` and
  `max_closure_gap_mm`; `render_board` and `render_3d` draw buttons and
  zippers. An agent attached to the app opens or closes them while the
  drape runs.
- **Tech pack** (M30, spec 23): `export_techpack` is the
  `export.techpack` action with one more parameter, `views` (`3d`
  default, `photo`, `none`): the server renders the garment's front and
  back first and puts them at the top of the PDF.
- **Naming**: tool names are the operation names with underscores
  (`panel_create_rect`). Errors are tool results with `isError` and the
  structured error (`code`, `args`, `text`).
- **Modes**:
  - Headless (M2): `r3d mcp --project <dir>` over stdio; creates the
    project if missing and saves after every successful change.
  - Attached: `r3d mcp --attach` passes the calls to the running desktop
    app over a local socket. Changes appear live in the UI and are undoable there.
- **Safety**: file paths, read (`import.pattern`) or written (exports), are
  confined to the project folder; destructive
  commands require `confirm: true`; the app shows an indicator while an agent
  is attached, and the user can disconnect it.

## Acceptance criteria
- An end-to-end test drives a headless server through an MCP client: create a
  rectangle skirt, sew, arrange, simulate N steps, render a PNG, and get a
  non-empty image with the expected size.
- The tool list is identical to the registry (snapshot test).
- A path outside the project folder is refused with an explicit error.
- Attached, the server starts and lists its tools with the app closed;
  its calls go through once the app is opened, and again after it was
  closed and reopened; disconnected by the user, it stays so until
  allowed again.
- During an agent's `simulate`, the app's project can be read and edited;
  the card shows it, and Stop ends it and tells the agent who did.
- An agent's `simulate` shows in the 3D view while it runs, and ends with
  the cloth where the agent's result has it.
- An agent's piece drawn out of view is brought into view, unless the
  user zoomed or panned.
