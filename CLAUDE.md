# Ratty's Cube

Our own 3x3 cube game for the terminal, a speedcubing game: Rust and
Ratatui, its own small 3D renderer in half blocks, runs in any terminal.
Started 2026-11-03; 0.3.1 playable, with a solver and sound (see Status).

## Name

**Ratty's Cube** (David, 2026-11-03), on purpose after Orhun Parmaksız's
Ratty (github.com/orhun/ratty, MIT), the GPU terminal whose
`widget/examples/rubiks_cube.rs` this game starts from: the name links
back to him. Folder and binary `rattys-cube`. Never "Rubik's Cube" (a
registered trademark). The mouse runner from the same family, if it
happens, would be Ratty's Runner.

Benjamin Jones' curses cube, ported to notcurses, is a separate title:
**Twistty** (`../twistty/`).

## Where it starts

`rubiks_cube.rs` in Ratty (about 1,070 lines, MIT, copyright 2026 Orhun
Parmaksız; keep his notice with whatever is taken from it):

- Taken: the cubie and sticker model (integer positions, orientation
  matrices), moves U D R L F B and their inverses, animated quarter
  turns, scramble without two turns on one axis in a row, undo, the small
  Vec3/Mat3 maths, mouse drag to orbit.
- Not taken: the drawing. The example builds an `.obj` mesh and hands it
  to the Ratty Graphics Protocol, which only Ratty draws; anywhere else
  the screen stays empty.
- Its "solve" only plays the history backwards, so it cannot solve a cube
  mixed by hand.

## The renderer

Our own triangle rasteriser (checked 2026-11-03: none of our games has
one; Calvary and Sleighride march rays over height maps, terminal-orbit
projects points, Tessera draws slices). Transform, project, a depth buffer
per pixel, flat shading by the light, into half-block cells with 24-bit
colour (two pixels per cell, square-ish; Braille's one colour per cell
loses sticker edges, as Calvary found for its units). Correct for the real
cell shape the terminal reports (Twistty's lesson: a cube drawn for square
pixels comes out about 40% too tall). A module with a clean edge, mesh in
and cells out; copied, not shared, if Möbius chess or En Prise wants it,
and a crate only after two games use it.

Not chosen: bevy_ratatui_camera (Apache-2.0, the whole Bevy and wgpu stack
for 54 stickers); the Ratty protocol (one terminal only).

## The game

- Turn faces by dragging them with the mouse (pick buffer of cubie and
  face per pixel; the drag direction against the face's two tangents picks
  the axis and the turn), and by standard notation keys; drag the
  background to orbit
- Speedcubing timer with WCA-style inspection, best times, averages of 5
  and 12, sessions
- Standard WCA-style scrambles
- A real solver for hints and "show me" (two-phase; which crate, if any,
  not checked yet)
- A flat net beside the cube, and alone when the terminal is small
- Later: 2x2 to 5x5
- Session logging (the Asciiverse convention)

## Status (0.3.1, 2026-11-03)

| File | What |
|---|---|
| `src/cube.rs` | 54 stickers (cubie, facing, colour); moves R L U D F B M E S x y z with ' and 2; solved check; random-move scramble (25, no two on one axis in a row) |
| `src/raster.rs` | the rasteriser: triangles to half-block cells, 2x2 samples per pixel, depth and pick buffers |
| `src/scene.rs` | 26 cubie bodies and 54 stickers as triangles, the turning layer swung (smoothstep), orbit camera, one light; `drag_turn` |
| `src/app.rs` | turns queued and animated (0.14 s, faster when they pile up), practice / scrambling / inspection / solving / solved, undo |
| `src/stats.rs` | times in `~/.local/share/rattys-cube/times`; best, WCA ao5 and ao12 |
| `src/solver.rs` | Kociemba's two-phase algorithm, our own code from his description (kewb, MIT, was the first choice, but running outside crates was not allowed here): cubie model, coordinates, move tables, four pruning tables by BFS, no symmetry reduction; tables in about 0.11 s and 4 MB, built in a thread at start; 100 random cubes: 19 to 23 moves (median 21), 2 ms median, 195 ms worst (`cargo test --release solver_report -- --ignored --nocapture`); random-state scrambles (a random reachable cube, at least 10 moves from solved, solved and played backwards) |
| `src/audio.rs` | synthesised sound after 1D-Pong's (rodio): a click as each layer settles (soft for scramble turns), the inspection calls at 8 and 12 s, a blip when the clock starts, a fanfare on solving and a longer one for a best; F8 toggles, `--mute` |
| `src/ui.rs` | the cube, a side panel (big clock, phase, times, net, last moves, keys) from 80 columns, two status lines below that, help |

- Mouse: press on a sticker and drag to turn its layer (the axis along
  the face whose turn moves the sticker most nearly the way of the drag,
  counting only motion along the face: 0.3.1 fixed corner stickers, which
  also swing toward the viewer and seen from above picked the crossing
  layer, D' for an upward drag on the front's bottom-left corner);
  press on the background and drag to orbit; the wheel zooms.
- Keys: lowercase clockwise, Shift the other way (R, Shift-R is R').
- h: a hint (the whole solution from here, in the panel; not on the clock);
  Enter: show me (the solution played at 0.32 s a turn, undoable; stops a
  timed solve). Space scrambles random-state once the tables are ready,
  random moves before.
- The panel shows the scramble during inspection and solving, a hint when
  asked, otherwise the last moves; the net steps aside when the text needs
  the room.
- The cell shape comes from the terminal's pixel size when it gives a
  believable one (half-block pixels then come out square).
- Session logging (`RUST_LOG=rattys_cube=debug`): every key and mouse
  event, moves, drags, scrambles, solve start (with inspection time and
  penalty), solved, undo, aborts, a snapshot every 500 ms.
- 17 tests: turns, notation, scramble, depth order, picking, the drag
  directions (R, U, M), averages, the solver's coordinates, its view of the
  cube against the sticker model move by move, 20 scrambles solved (half
  turned and sliced first), random-state scrambles.
- Checked 2026-11-03 in castrec: turns, a mouse drag, a seeded scramble
  played back inverted to a solve (clock started on the first turn after
  inspection, stopped on solved, 3.33 recorded as a best), help; a
  random-state scramble, Esc, a hint, show me solving it in 21 moves.
- Licence MIT (David, 2026-11-03: follow where it came from, orhun's MIT
  example); `LICENSE` with David's copyright, orhun's notice kept in
  `LICENSE-ratty`.

## Next

- A solve history page, sessions
- 2x2 to 5x5

## Release

- Tags `vX.Y.Z` (house versions: 1.0.0 when everything planned is in).
  `.github/workflows/release.yml`, copied from 1D-Pong's: glibc Linux
  x86_64 and ARM64 (Ubuntu 22.04, needs libasound2), macOS x86_64 and
  ARM64, Windows x86_64 and ARM64; archives carry README.md and
  LICENSE-ratty.
- Preview `asciiverse/rattys-cube.cast` by `asciiverse/record-preview.sh`
  (castrec, 24 s: sticker drags, a look around, keyboard turns, a scramble
  and its inspection, a few turns on the clock, Esc, a hint, show me
  solving it); still at 11 s, the clock running. Copy it to
  `hub/site/casts/` after re-recording.

## Related ideas from the same Ratty examples

- **Möbius chess**: `mobius_chess.rs` is a turning sculpture (the board on a
  Möbius strip, 32 lathed pieces), no rules. A playable variant would need
  our own rules across the seam and our own engine; would use this
  renderer.
- **A model viewer** for Art & Demos (`big_rat.rs`).
