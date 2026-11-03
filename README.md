# Ratty's Cube

A 3x3 twisty cube in your terminal, drawn in real 3D in half blocks with
24-bit colour, with a speedcubing timer.

Grab a sticker with the mouse and drag it to turn its layer, or use the
notation keys. Press Space for a scramble: you get 15 seconds of
inspection, your first turn starts the clock, and solving stops it. Your
best time and averages of 5 and 12 are kept.

## Keys

- **R L U D F B**: turn a face clockwise; with **Shift**, the other way
- **M E S**: turn a middle slice; **x y z**: turn the whole cube
- **Space**: scramble and start a timed solve; **Esc**: stop the solve
- **Backspace**: undo; **n**: a solved cube to practise on
- **Arrows**, or drag the background: look around; **0**: look home;
  **+ -** or the wheel: zoom
- **Tab**: the net beside the cube; **?**: help; **q**: quit

Times are kept in `~/.local/share/rattys-cube/times`.

## Running

```bash
cargo run --release
RUST_LOG=rattys_cube=debug cargo run --release 2>rattys-cube.log
```

## Credits

Named after Orhun Parmaksız's Ratty (https://github.com/orhun/ratty), the
GPU terminal whose cube example this game started from: its model of
stickers and turns follows that example (MIT, notice in `LICENSE-ratty`).
The drawing, the game and the timer are Asciiverse's own.
