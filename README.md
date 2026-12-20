<p align="center"><a href="https://asciiverse.sh"><img src="https://asciiverse.sh/img/logo.png" alt="Asciiverse: where text comes alive" width="396"></a></p>

> Part of [Asciiverse](https://asciiverse.sh), a free collection of over 400 terminal games and programs, old and new, installed and launched by one small client, [av](https://asciiverse.sh/get-av.html). To play this one: `av install rattys-cube`

# Ratty's Cube

A 3x3 twisty cube in your terminal, drawn in real 3D in half blocks with
24-bit colour, with a speedcubing timer.

Grab a sticker with the mouse and drag it to turn its layer, or use the
notation keys. Press Space for a scramble from a truly random position, as
in competition: you get 15 seconds of
inspection, your first turn starts the clock, and solving stops it. Your
best time and averages of 5 and 12 are kept.

## Keys

- **R L U D F B**: turn a face clockwise; with **Shift**, the other way
- **M E S**: turn a middle slice; **x y z**: turn the whole cube
- **Space**: scramble and start a timed solve; **Esc**: stop the solve
- **Backspace**: undo; **n**: a solved cube to practise on
- **h**: a hint, the moves that solve it from here (not on the clock)
- **Enter**: show me: the cube solves itself, slowly enough to follow
- **Arrows**, or drag the background: look around; **0**: look home;
  **+ -** or the wheel: zoom
- **Tab**: the net beside the cube; **F8**: sound on or off; **?**: help;
  **q**: quit

Sounds are made by the game: the click of each layer settling, the
judge's calls at 8 and 12 seconds of inspection, a fanfare when it is
solved. `--mute` starts with the sound off.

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
MIT, like the example it started from (`LICENSE`; orhun's notice in
`LICENSE-ratty`). The drawing, the game, the timer and the solver (Herbert Kociemba's
two-phase algorithm, written from his description at kociemba.org) are
Asciiverse's own.
