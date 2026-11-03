//! The cube itself: 54 stickers, each with the cubie it sits on, the way it
//! faces and its colour. A turn rotates the stickers in its layers; nothing
//! else is stored, so a solved cube is one where every face's stickers share
//! a colour.
//!
//! Coordinates: x to the right, y up, z toward the viewer, cubies at -1, 0
//! and 1 on each axis. A quarter turn of +1 is +90 degrees about the axis by
//! the right-hand rule. The model follows the one in Orhun Parmaksız's
//! Ratty cube example (widget/examples/rubiks_cube.rs, MIT).

use crate::rng::Rng;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub struct V3 {
    pub x: i8,
    pub y: i8,
    pub z: i8,
}

impl V3 {
    pub const fn new(x: i8, y: i8, z: i8) -> V3 {
        V3 { x, y, z }
    }

    pub fn get(self, a: Axis) -> i8 {
        match a {
            Axis::X => self.x,
            Axis::Y => self.y,
            Axis::Z => self.z,
        }
    }

    /// Rotated `q` quarter turns about `a` (right-hand rule).
    pub fn rotate(self, a: Axis, q: i8) -> V3 {
        let mut v = self;
        for _ in 0..q.rem_euclid(4) {
            v = match a {
                Axis::X => V3::new(v.x, -v.z, v.y),
                Axis::Y => V3::new(v.z, v.y, -v.x),
                Axis::Z => V3::new(-v.y, v.x, v.z),
            };
        }
        v
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Axis {
    X,
    Y,
    Z,
}

impl Axis {
    pub const ALL: [Axis; 3] = [Axis::X, Axis::Y, Axis::Z];

    pub fn unit(self) -> V3 {
        match self {
            Axis::X => V3::new(1, 0, 0),
            Axis::Y => V3::new(0, 1, 0),
            Axis::Z => V3::new(0, 0, 1),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Colour {
    White,
    Yellow,
    Green,
    Blue,
    Red,
    Orange,
}

impl Colour {
    pub fn rgb(self) -> [f32; 3] {
        match self {
            Colour::White => [240.0, 240.0, 236.0],
            Colour::Yellow => [255.0, 213.0, 0.0],
            Colour::Green => [0.0, 158.0, 96.0],
            Colour::Blue => [0.0, 81.0, 186.0],
            Colour::Red => [200.0, 20.0, 50.0],
            Colour::Orange => [255.0, 100.0, 0.0],
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Sticker {
    pub pos: V3,
    pub normal: V3,
    pub colour: Colour,
}

/// One turn: which layers along which axis, by how many quarter turns.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Move {
    pub axis: Axis,
    /// layers -1, 0 and 1
    pub layers: [bool; 3],
    pub quarters: i8,
}

/// The base moves of the notation: letter, axis, layers, quarter turns of
/// the plain (clockwise) move.
const BASES: [(char, Axis, [bool; 3], i8); 12] = [
    ('R', Axis::X, [false, false, true], -1),
    ('L', Axis::X, [true, false, false], 1),
    ('M', Axis::X, [false, true, false], 1),
    ('U', Axis::Y, [false, false, true], -1),
    ('D', Axis::Y, [true, false, false], 1),
    ('E', Axis::Y, [false, true, false], 1),
    ('F', Axis::Z, [false, false, true], -1),
    ('B', Axis::Z, [true, false, false], 1),
    ('S', Axis::Z, [false, true, false], -1),
    ('x', Axis::X, [true, true, true], -1),
    ('y', Axis::Y, [true, true, true], -1),
    ('z', Axis::Z, [true, true, true], -1),
];

impl Move {
    /// A move in standard notation: R, U', F2, M, x, y' ...
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn parse(s: &str) -> Option<Move> {
        let mut chars = s.chars();
        let letter = chars.next()?;
        let &(_, axis, layers, q) = BASES.iter().find(|b| b.0 == letter)?;
        let quarters = match chars.as_str() {
            "" => q,
            "'" => -q,
            "2" => 2 * q,
            "2'" | "'2" => -2 * q,
            _ => return None,
        };
        Some(Move { axis, layers, quarters })
    }

    /// The plain or prime move of a notation letter.
    pub fn letter(letter: char, prime: bool) -> Option<Move> {
        let &(_, axis, layers, q) = BASES.iter().find(|b| b.0 == letter)?;
        Some(Move { axis, layers, quarters: if prime { -q } else { q } })
    }

    pub fn name(self) -> String {
        for &(letter, axis, layers, q) in &BASES {
            if axis == self.axis && layers == self.layers {
                let s = match self.quarters.rem_euclid(4) {
                    0 => return String::new(),
                    2 => "2",
                    n if (n == 1) == (q == 1) => "",
                    _ => "'",
                };
                return format!("{letter}{s}");
            }
        }
        format!("{:?}{:?}{}", self.axis, self.layers, self.quarters)
    }

    pub fn inverse(self) -> Move {
        Move { quarters: -self.quarters, ..self }
    }

    /// A turn of the whole cube (x, y, z), which does not count as a move.
    pub fn is_rotation(self) -> bool {
        self.layers == [true, true, true]
    }

    pub fn includes(self, p: V3) -> bool {
        self.layers[(p.get(self.axis) + 1) as usize]
    }
}

#[derive(Clone)]
pub struct Cube {
    pub stickers: Vec<Sticker>,
}

impl Cube {
    pub fn solved() -> Cube {
        let faces = [
            (V3::new(0, 1, 0), Colour::White),
            (V3::new(0, -1, 0), Colour::Yellow),
            (V3::new(0, 0, 1), Colour::Green),
            (V3::new(0, 0, -1), Colour::Blue),
            (V3::new(1, 0, 0), Colour::Red),
            (V3::new(-1, 0, 0), Colour::Orange),
        ];
        let mut stickers = Vec::with_capacity(54);
        for (normal, colour) in faces {
            for a in -1..=1i8 {
                for b in -1..=1i8 {
                    let pos = match (normal.x, normal.y, normal.z) {
                        (0, 0, _) => V3::new(a, b, normal.z),
                        (0, _, 0) => V3::new(a, normal.y, b),
                        _ => V3::new(normal.x, a, b),
                    };
                    stickers.push(Sticker { pos, normal, colour });
                }
            }
        }
        Cube { stickers }
    }

    pub fn apply(&mut self, m: Move) {
        for s in &mut self.stickers {
            if m.includes(s.pos) {
                s.pos = s.pos.rotate(m.axis, m.quarters);
                s.normal = s.normal.rotate(m.axis, m.quarters);
            }
        }
    }

    pub fn is_solved(&self) -> bool {
        let mut seen: Vec<(V3, Colour)> = Vec::with_capacity(6);
        for s in &self.stickers {
            match seen.iter().find(|(n, _)| *n == s.normal) {
                Some((_, c)) if *c != s.colour => return false,
                Some(_) => {}
                None => seen.push((s.normal, s.colour)),
            }
        }
        true
    }

    /// The sticker showing on face `normal` at cubie `pos`, if any.
    pub fn colour_at(&self, pos: V3, normal: V3) -> Option<Colour> {
        self.stickers.iter().find(|s| s.pos == pos && s.normal == normal).map(|s| s.colour)
    }
}

/// A random-move scramble of `n` face turns, never two on the same axis in
/// a row (so nothing cancels or merges), in standard notation.
pub fn scramble(rng: &mut Rng, n: usize) -> Vec<Move> {
    const FACES: [char; 6] = ['R', 'L', 'U', 'D', 'F', 'B'];
    let mut out: Vec<Move> = Vec::with_capacity(n);
    while out.len() < n {
        let letter = FACES[(rng.next() % 6) as usize];
        let base = Move::letter(letter, false).unwrap();
        if out.last().is_some_and(|m| m.axis == base.axis) {
            continue;
        }
        let quarters = match rng.next() % 3 {
            0 => base.quarters,
            1 => -base.quarters,
            _ => 2 * base.quarters,
        };
        out.push(Move { quarters, ..base });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn four_quarter_turns_are_nothing() {
        for name in ["R", "L", "U", "D", "F", "B", "M", "E", "S", "x", "y", "z"] {
            let m = Move::parse(name).unwrap();
            let mut c = Cube::solved();
            for _ in 0..4 {
                c.apply(m);
            }
            assert!(c.is_solved(), "{name}");
            c.apply(m);
            assert_eq!(c.is_solved(), m.is_rotation(), "{name} once");
        }
    }

    #[test]
    fn sexy_move_six_times_is_nothing() {
        let mut c = Cube::solved();
        for _ in 0..6 {
            for name in ["R", "U", "R'", "U'"] {
                c.apply(Move::parse(name).unwrap());
            }
        }
        assert!(c.is_solved());
    }

    #[test]
    fn turns_go_the_right_way() {
        // R takes the front's right column up to the top
        let mut c = Cube::solved();
        c.apply(Move::parse("R").unwrap());
        assert_eq!(c.colour_at(V3::new(1, 1, 1), V3::new(0, 1, 0)), Some(Colour::Green));
        // U takes the front's top row to the left
        let mut c = Cube::solved();
        c.apply(Move::parse("U").unwrap());
        assert_eq!(c.colour_at(V3::new(-1, 1, 1), V3::new(0, 0, 1)), Some(Colour::Red));
        // F takes the top's front row to the right
        let mut c = Cube::solved();
        c.apply(Move::parse("F").unwrap());
        assert_eq!(c.colour_at(V3::new(1, 1, 1), V3::new(1, 0, 0)), Some(Colour::White));
    }

    #[test]
    fn names_round_trip() {
        for name in ["R", "R'", "R2", "M", "M'", "E2", "S'", "x", "y'", "z2", "B", "D'"] {
            assert_eq!(Move::parse(name).unwrap().name(), name);
        }
    }

    #[test]
    fn a_scramble_undone_is_solved() {
        let mut rng = Rng::new(7);
        let s = scramble(&mut rng, 25);
        let mut c = Cube::solved();
        for &m in &s {
            c.apply(m);
        }
        assert!(!c.is_solved());
        for &m in s.iter().rev() {
            c.apply(m.inverse());
        }
        assert!(c.is_solved());
        assert!(s.windows(2).all(|w| w[0].axis != w[1].axis));
    }
}
