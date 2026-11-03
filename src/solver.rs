//! A solver: Herbert Kociemba's two-phase algorithm, written for Ratty's
//! Cube from his published description (kociemba.org/cube.htm).
//!
//! The cube is described by its pieces (cubies): where each corner and edge
//! is and how it is twisted or flipped. Phase 1 turns it into the group
//! G1 = <U, D, R2, L2, F2, B2>, where every piece is oriented and the four
//! middle-layer edges are in the middle layer; phase 2 solves it inside G1.
//! Each phase is an iterative-deepening search guided by pruning tables
//! (the exact distance to the goal in two projections of the cube, built
//! by breadth-first search). No symmetry reduction: the tables are built in
//! about a second and take about 4 MB.
//!
//! Also makes random-state scrambles: a random reachable cube, solved,
//! and the solution played backwards.

use crate::cube::{Cube, Move, V3};
use crate::rng::Rng;
use std::time::{Duration, Instant};

// Corners URF UFL ULB UBR DFR DLF DBL DRB, edges UR UF UL UB DR DF DL DB FR
// FL BL BR, numbered in that order. Faces U R F D L B are 0 to 5.

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct CubieCube {
    cp: [u8; 8],
    co: [u8; 8],
    ep: [u8; 12],
    eo: [u8; 12],
}

const SOLVED: CubieCube = CubieCube { cp: [0, 1, 2, 3, 4, 5, 6, 7], co: [0; 8], ep: [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11], eo: [0; 12] };

/// The six quarter turns U R F D L B as what they do to a solved cube.
const BASE: [CubieCube; 6] = [
    CubieCube { cp: [3, 0, 1, 2, 4, 5, 6, 7], co: [0; 8], ep: [3, 0, 1, 2, 4, 5, 6, 7, 8, 9, 10, 11], eo: [0; 12] },
    CubieCube { cp: [4, 1, 2, 0, 7, 5, 6, 3], co: [2, 0, 0, 1, 1, 0, 0, 2], ep: [8, 1, 2, 3, 11, 5, 6, 7, 4, 9, 10, 0], eo: [0; 12] },
    CubieCube {
        cp: [1, 5, 2, 3, 0, 4, 6, 7],
        co: [1, 2, 0, 0, 2, 1, 0, 0],
        ep: [0, 9, 2, 3, 4, 8, 6, 7, 1, 5, 10, 11],
        eo: [0, 1, 0, 0, 0, 1, 0, 0, 1, 1, 0, 0],
    },
    CubieCube { cp: [0, 1, 2, 3, 5, 6, 7, 4], co: [0; 8], ep: [0, 1, 2, 3, 5, 6, 7, 4, 8, 9, 10, 11], eo: [0; 12] },
    CubieCube { cp: [0, 2, 6, 3, 4, 1, 5, 7], co: [0, 1, 2, 0, 0, 2, 1, 0], ep: [0, 1, 10, 3, 4, 5, 9, 7, 8, 2, 6, 11], eo: [0; 12] },
    CubieCube {
        cp: [0, 1, 3, 7, 4, 5, 2, 6],
        co: [0, 0, 1, 2, 0, 0, 2, 1],
        ep: [0, 1, 2, 11, 4, 5, 6, 10, 8, 9, 3, 7],
        eo: [0, 0, 0, 1, 0, 0, 0, 1, 0, 0, 1, 1],
    },
];

const FACE_LETTERS: [char; 6] = ['U', 'R', 'F', 'D', 'L', 'B'];
/// Phase 2's moves, as indices into the 18 (face * 3 + power - 1):
/// U U2 U' D D2 D' R2 L2 F2 B2
const P2: [usize; 10] = [0, 1, 2, 9, 10, 11, 4, 13, 7, 16];

const N_TWIST: usize = 2187;
const N_FLIP: usize = 2048;
const N_SLICE: usize = 495;
const N_PERM8: usize = 40320;
const N_SLICE_PERM: usize = 24;

fn c_nk(n: i32, k: i32) -> i32 {
    if n < k || k < 0 {
        return 0;
    }
    let k = k.min(n - k);
    let mut r = 1i64;
    for i in 0..k as i64 {
        r = r * (n as i64 - i) / (i + 1);
    }
    r as i32
}

/// Lehmer rank of a permutation of 0..n.
fn perm_rank(p: &[u8]) -> usize {
    let n = p.len();
    let mut r = 0;
    for i in 0..n {
        let smaller = p[i + 1..].iter().filter(|&&q| q < p[i]).count();
        r = r * (n - i) + smaller;
    }
    r
}

fn perm_unrank(mut r: usize, n: usize) -> Vec<u8> {
    let mut digits = vec![0usize; n];
    for i in (0..n).rev() {
        digits[i] = r % (n - i);
        r /= n - i;
    }
    let mut avail: Vec<u8> = (0..n as u8).collect();
    digits.into_iter().map(|d| avail.remove(d)).collect()
}

fn parity(p: &[u8]) -> usize {
    let mut s = 0;
    for i in 0..p.len() {
        for j in i + 1..p.len() {
            if p[j] < p[i] {
                s += 1;
            }
        }
    }
    s % 2
}

impl CubieCube {
    /// `self` then `b`.
    fn mul(&self, b: &CubieCube) -> CubieCube {
        let mut c = *self;
        for i in 0..8 {
            c.cp[i] = self.cp[b.cp[i] as usize];
            c.co[i] = (self.co[b.cp[i] as usize] + b.co[i]) % 3;
        }
        for i in 0..12 {
            c.ep[i] = self.ep[b.ep[i] as usize];
            c.eo[i] = (self.eo[b.ep[i] as usize] + b.eo[i]) % 2;
        }
        c
    }

    fn twist(&self) -> usize {
        self.co[..7].iter().fold(0, |t, &c| t * 3 + c as usize)
    }
    fn set_twist(&mut self, mut t: usize) {
        let mut sum = 0;
        for i in (0..7).rev() {
            self.co[i] = (t % 3) as u8;
            sum += self.co[i];
            t /= 3;
        }
        self.co[7] = (3 - sum % 3) % 3;
    }
    fn flip(&self) -> usize {
        self.eo[..11].iter().fold(0, |f, &e| f * 2 + e as usize)
    }
    fn set_flip(&mut self, mut f: usize) {
        let mut sum = 0;
        for i in (0..11).rev() {
            self.eo[i] = (f % 2) as u8;
            sum += self.eo[i];
            f /= 2;
        }
        self.eo[11] = sum % 2;
    }
    /// Where the four middle-layer edges are (not which is where).
    fn slice(&self) -> usize {
        let (mut a, mut x) = (0, 0);
        for j in (0..12).rev() {
            if self.ep[j] >= 8 {
                a += c_nk(11 - j as i32, x + 1);
                x += 1;
            }
        }
        a as usize
    }
    fn set_slice(&mut self, idx: usize) {
        let mut a = idx as i32;
        let mut x = 4;
        let mut ep = [255u8; 12];
        for (j, e) in ep.iter_mut().enumerate() {
            if a - c_nk(11 - j as i32, x) >= 0 {
                *e = (8 + 4 - x) as u8;
                a -= c_nk(11 - j as i32, x);
                x -= 1;
            }
        }
        let mut o = 0;
        for e in &mut ep {
            if *e == 255 {
                *e = o;
                o += 1;
            }
        }
        self.ep = ep;
    }
    fn corner_perm(&self) -> usize {
        perm_rank(&self.cp)
    }
    fn set_corner_perm(&mut self, r: usize) {
        self.cp.copy_from_slice(&perm_unrank(r, 8));
    }
    /// The eight U and D layer edges, in G1
    fn ud_edges(&self) -> usize {
        perm_rank(&self.ep[..8])
    }
    fn set_ud_edges(&mut self, r: usize) {
        self.ep[..8].copy_from_slice(&perm_unrank(r, 8));
    }
    /// The four middle-layer edges among themselves, in G1
    fn slice_perm(&self) -> usize {
        let p: Vec<u8> = self.ep[8..].iter().map(|e| e - 8).collect();
        perm_rank(&p)
    }
    fn set_slice_perm(&mut self, r: usize) {
        for (i, e) in perm_unrank(r, 4).into_iter().enumerate() {
            self.ep[8 + i] = e + 8;
        }
    }

    fn is_valid(&self) -> bool {
        let mut seen_c = [false; 8];
        let mut seen_e = [false; 12];
        for &c in &self.cp {
            if c >= 8 || seen_c[c as usize] {
                return false;
            }
            seen_c[c as usize] = true;
        }
        for &e in &self.ep {
            if e >= 12 || seen_e[e as usize] {
                return false;
            }
            seen_e[e as usize] = true;
        }
        self.co.iter().map(|&c| c as u32).sum::<u32>() % 3 == 0
            && self.eo.iter().map(|&e| e as u32).sum::<u32>() % 2 == 0
            && parity(&self.cp) == parity(&self.ep)
    }

    /// The cubies of a cube of stickers, read by face (U R F D L B), each
    /// colour standing for the face whose centre has it. None for a cube
    /// that cannot be (it never happens with real turns).
    pub fn from_cube(cube: &Cube) -> Option<CubieCube> {
        let f = facelets(cube)?;
        // facelet numbers: U 0-8, R 9-17, F 18-26, D 27-35, L 36-44, B 45-53
        const CF: [[usize; 3]; 8] = [[8, 9, 20], [6, 18, 38], [0, 36, 47], [2, 45, 11], [29, 26, 15], [27, 44, 24], [33, 53, 42], [35, 17, 51]];
        const EF: [[usize; 2]; 12] = [[5, 10], [7, 19], [3, 37], [1, 46], [32, 16], [28, 25], [30, 43], [34, 52], [23, 12], [21, 41], [50, 39], [48, 14]];
        const CC: [[u8; 3]; 8] = [[0, 1, 2], [0, 2, 4], [0, 4, 5], [0, 5, 1], [3, 2, 1], [3, 4, 2], [3, 5, 4], [3, 1, 5]];
        const EC: [[u8; 2]; 12] = [[0, 1], [0, 2], [0, 4], [0, 5], [3, 1], [3, 2], [3, 4], [3, 5], [2, 1], [2, 4], [5, 4], [5, 1]];
        let mut c = SOLVED;
        for i in 0..8 {
            let ori = (0..3).find(|&o| f[CF[i][o]] == 0 || f[CF[i][o]] == 3)?;
            let (c1, c2) = (f[CF[i][(ori + 1) % 3]], f[CF[i][(ori + 2) % 3]]);
            let j = (0..8).find(|&j| CC[j][1] == c1 && CC[j][2] == c2)?;
            c.cp[i] = j as u8;
            c.co[i] = ori as u8;
        }
        for i in 0..12 {
            let (a, b) = (f[EF[i][0]], f[EF[i][1]]);
            if let Some(j) = (0..12).find(|&j| EC[j] == [a, b]) {
                c.ep[i] = j as u8;
                c.eo[i] = 0;
            } else {
                let j = (0..12).find(|&j| EC[j] == [b, a])?;
                c.ep[i] = j as u8;
                c.eo[i] = 1;
            }
        }
        c.is_valid().then_some(c)
    }
}

/// The 54 stickers in the solver's order (U R F D L B, each face's rows top
/// to bottom as seen from outside, the faces oriented as on the usual net),
/// each as the face its colour's centre is on.
fn facelets(cube: &Cube) -> Option<[u8; 54]> {
    type Place = fn(i8, i8) -> V3;
    let faces: [(V3, Place); 6] = [
        (V3::new(0, 1, 0), |r, c| V3::new(c - 1, 1, r - 1)),
        (V3::new(1, 0, 0), |r, c| V3::new(1, 1 - r, 1 - c)),
        (V3::new(0, 0, 1), |r, c| V3::new(c - 1, 1 - r, 1)),
        (V3::new(0, -1, 0), |r, c| V3::new(c - 1, -1, 1 - r)),
        (V3::new(-1, 0, 0), |r, c| V3::new(-1, 1 - r, c - 1)),
        (V3::new(0, 0, -1), |r, c| V3::new(1 - c, 1 - r, -1)),
    ];
    let centres: Vec<_> = faces.iter().map(|(n, _)| cube.colour_at(*n, *n)).collect::<Option<_>>()?;
    let mut out = [0u8; 54];
    for (fi, (n, place)) in faces.iter().enumerate() {
        for r in 0..3 {
            for c in 0..3 {
                let col = cube.colour_at(place(r, c), *n)?;
                out[fi * 9 + r as usize * 3 + c as usize] = centres.iter().position(|&k| k == col)? as u8;
            }
        }
    }
    Some(out)
}

pub struct Tables {
    moves: [CubieCube; 18],
    twist_move: Vec<[u16; 18]>,
    flip_move: Vec<[u16; 18]>,
    slice_move: Vec<[u16; 18]>,
    cperm_move: Vec<[u16; 10]>,
    ue_move: Vec<[u16; 10]>,
    sperm_move: Vec<[u16; 10]>,
    prune_twist_slice: Vec<u8>,
    prune_flip_slice: Vec<u8>,
    prune_cperm_sperm: Vec<u8>,
    prune_ue_sperm: Vec<u8>,
}

fn bfs(size: usize, nmoves: usize, step: impl Fn(usize, usize) -> usize) -> Vec<u8> {
    let mut t = vec![u8::MAX; size];
    t[0] = 0;
    let mut depth = 0u8;
    let mut filled = 1;
    while filled < size {
        let mut any = false;
        for i in 0..size {
            if t[i] != depth {
                continue;
            }
            for m in 0..nmoves {
                let j = step(i, m);
                if t[j] == u8::MAX {
                    t[j] = depth + 1;
                    filled += 1;
                    any = true;
                }
            }
        }
        if !any {
            break;
        }
        depth += 1;
    }
    t
}

impl Tables {
    pub fn build() -> Tables {
        let mut moves = [SOLVED; 18];
        for f in 0..6 {
            let mut c = SOLVED;
            for p in 0..3 {
                c = c.mul(&BASE[f]);
                moves[f * 3 + p] = c;
            }
        }
        let table18 = |n: usize, set: &dyn Fn(&mut CubieCube, usize), get: &dyn Fn(&CubieCube) -> usize| -> Vec<[u16; 18]> {
            (0..n)
                .map(|i| {
                    let mut c = SOLVED;
                    set(&mut c, i);
                    let mut row = [0u16; 18];
                    for (m, r) in row.iter_mut().enumerate() {
                        *r = get(&c.mul(&moves[m])) as u16;
                    }
                    row
                })
                .collect()
        };
        let table10 = |n: usize, set: &dyn Fn(&mut CubieCube, usize), get: &dyn Fn(&CubieCube) -> usize| -> Vec<[u16; 10]> {
            (0..n)
                .map(|i| {
                    let mut c = SOLVED;
                    set(&mut c, i);
                    let mut row = [0u16; 10];
                    for (k, r) in row.iter_mut().enumerate() {
                        *r = get(&c.mul(&moves[P2[k]])) as u16;
                    }
                    row
                })
                .collect()
        };
        let twist_move = table18(N_TWIST, &|c, i| c.set_twist(i), &|c| c.twist());
        let flip_move = table18(N_FLIP, &|c, i| c.set_flip(i), &|c| c.flip());
        let slice_move = table18(N_SLICE, &|c, i| c.set_slice(i), &|c| c.slice());
        let cperm_move = table10(N_PERM8, &|c, i| c.set_corner_perm(i), &|c| c.corner_perm());
        let ue_move = table10(N_PERM8, &|c, i| c.set_ud_edges(i), &|c| c.ud_edges());
        let sperm_move = table10(N_SLICE_PERM, &|c, i| c.set_slice_perm(i), &|c| c.slice_perm());

        let prune_twist_slice = bfs(N_TWIST * N_SLICE, 18, |i, m| {
            let (t, s) = (i / N_SLICE, i % N_SLICE);
            twist_move[t][m] as usize * N_SLICE + slice_move[s][m] as usize
        });
        let prune_flip_slice = bfs(N_FLIP * N_SLICE, 18, |i, m| {
            let (f, s) = (i / N_SLICE, i % N_SLICE);
            flip_move[f][m] as usize * N_SLICE + slice_move[s][m] as usize
        });
        let prune_cperm_sperm = bfs(N_PERM8 * N_SLICE_PERM, 10, |i, m| {
            let (c, s) = (i / N_SLICE_PERM, i % N_SLICE_PERM);
            cperm_move[c][m] as usize * N_SLICE_PERM + sperm_move[s][m] as usize
        });
        let prune_ue_sperm = bfs(N_PERM8 * N_SLICE_PERM, 10, |i, m| {
            let (e, s) = (i / N_SLICE_PERM, i % N_SLICE_PERM);
            ue_move[e][m] as usize * N_SLICE_PERM + sperm_move[s][m] as usize
        });
        Tables { moves, twist_move, flip_move, slice_move, cperm_move, ue_move, sperm_move, prune_twist_slice, prune_flip_slice, prune_cperm_sperm, prune_ue_sperm }
    }

    /// Moves (face * 3 + power - 1) that take `start` to solved, or None if
    /// none was found within `limit` moves before `deadline`.
    fn search(&self, start: &CubieCube, limit: usize, deadline: Instant) -> Option<Vec<usize>> {
        let mut s = Search { t: self, start: *start, limit, path: Vec::new(), deadline, nodes: 0, out: None };
        let (tw, fl, sl) = (start.twist(), start.flip(), start.slice());
        for depth in 0..=limit.min(12) {
            if s.phase1(tw, fl, sl, depth, 6) {
                return s.out;
            }
            if Instant::now() > deadline {
                return None;
            }
        }
        None
    }

    /// A solution for `cube`, as moves in notation: as short as could be
    /// found quickly (usually 22 moves or fewer).
    pub fn solve(&self, cube: &CubieCube) -> Option<Vec<Move>> {
        if *cube == SOLVED {
            return Some(Vec::new());
        }
        let start = Instant::now();
        let mut best = None;
        for (limit, budget) in [(21, 120), (23, 200), (26, 400), (30, 2000)] {
            if let Some(p) = self.search(cube, limit, start + Duration::from_millis(budget)) {
                best = Some(p);
                break;
            }
        }
        best.map(|p| {
            p.into_iter()
                .map(|m| {
                    let (face, power) = (m / 3, m % 3 + 1);
                    let name = format!("{}{}", FACE_LETTERS[face], ["", "2", "'"][power - 1]);
                    Move::parse(&name).expect("face moves parse")
                })
                .collect()
        })
    }

    /// A random-state scramble: a random reachable cube, and the moves that
    /// make it from a solved one.
    pub fn scramble(&self, rng: &mut Rng) -> Vec<Move> {
        loop {
            let mut c = SOLVED;
            c.set_corner_perm((rng.next() % N_PERM8 as u64) as usize);
            let mut ep: Vec<u8> = (0..12).collect();
            for i in (1..12).rev() {
                ep.swap(i, (rng.next() % (i as u64 + 1)) as usize);
            }
            if parity(&ep) != parity(&c.cp) {
                ep.swap(10, 11);
            }
            c.ep.copy_from_slice(&ep);
            c.set_twist((rng.next() % N_TWIST as u64) as usize);
            c.set_flip((rng.next() % N_FLIP as u64) as usize);
            // WCA scrambles never leave the cube nearly solved
            match self.solve(&c) {
                Some(s) if s.len() >= 10 => return s.iter().rev().map(|m| m.inverse()).collect(),
                _ => continue,
            }
        }
    }
}

struct Search<'a> {
    t: &'a Tables,
    start: CubieCube,
    limit: usize,
    path: Vec<usize>,
    deadline: Instant,
    nodes: u64,
    out: Option<Vec<usize>>,
}

/// Skip a move on the face just turned, and keep turns of opposite faces in
/// one order (U then D, never D then U), so no sequence is searched twice.
fn redundant(face: usize, last: usize) -> bool {
    last < 6 && (face == last || (face % 3 == last % 3 && face < last))
}

impl Search<'_> {
    fn timed_out(&mut self) -> bool {
        self.nodes += 1;
        self.nodes % 4096 == 0 && Instant::now() > self.deadline
    }

    fn phase1(&mut self, tw: usize, fl: usize, sl: usize, togo: usize, last: usize) -> bool {
        let h = self.t.prune_twist_slice[tw * N_SLICE + sl].max(self.t.prune_flip_slice[fl * N_SLICE + sl]) as usize;
        if togo == 0 {
            if h != 0 {
                return false;
            }
            // a phase 1 ending in a phase 2 move would have been found shorter
            if let Some(&m) = self.path.last()
                && P2.contains(&m)
            {
                return false;
            }
            return self.start_phase2();
        }
        if h > togo || self.timed_out() {
            return false;
        }
        for m in 0..18 {
            let face = m / 3;
            if redundant(face, last) {
                continue;
            }
            self.path.push(m);
            let found = self.phase1(self.t.twist_move[tw][m] as usize, self.t.flip_move[fl][m] as usize, self.t.slice_move[sl][m] as usize, togo - 1, face);
            self.path.pop();
            if found {
                return true;
            }
        }
        false
    }

    fn start_phase2(&mut self) -> bool {
        let mut c = self.start;
        for &m in &self.path {
            c = c.mul(&self.t.moves[m]);
        }
        let (cp, ue, sp) = (c.corner_perm(), c.ud_edges(), c.slice_perm());
        let left = self.limit - self.path.len();
        let last = self.path.last().map_or(6, |m| m / 3);
        let p1 = self.path.len();
        for depth in 0..=left.min(18) {
            if self.phase2(cp, ue, sp, depth, last) {
                return true;
            }
            self.path.truncate(p1);
            if Instant::now() > self.deadline {
                return false;
            }
        }
        false
    }

    fn phase2(&mut self, cp: usize, ue: usize, sp: usize, togo: usize, last: usize) -> bool {
        let h = self.t.prune_cperm_sperm[cp * N_SLICE_PERM + sp].max(self.t.prune_ue_sperm[ue * N_SLICE_PERM + sp]) as usize;
        if togo == 0 {
            if h == 0 {
                self.out = Some(self.path.clone());
                return true;
            }
            return false;
        }
        if h > togo || self.timed_out() {
            return false;
        }
        for (k, &m) in P2.iter().enumerate() {
            let face = m / 3;
            if redundant(face, last) {
                continue;
            }
            self.path.push(m);
            let found = self.phase2(self.t.cperm_move[cp][k] as usize, self.t.ue_move[ue][k] as usize, self.t.sperm_move[sp][k] as usize, togo - 1, face);
            if found {
                return true;
            }
            self.path.pop();
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::OnceLock;

    fn tables() -> &'static Tables {
        static T: OnceLock<Tables> = OnceLock::new();
        T.get_or_init(Tables::build)
    }

    #[test]
    fn coordinates_round_trip() {
        let mut c = SOLVED;
        for i in 0..N_TWIST {
            c.set_twist(i);
            assert_eq!(c.twist(), i);
        }
        for i in 0..N_FLIP {
            c.set_flip(i);
            assert_eq!(c.flip(), i);
        }
        let mut c = SOLVED;
        for i in 0..N_SLICE {
            c.set_slice(i);
            assert_eq!(c.slice(), i);
        }
        assert_eq!(SOLVED.slice(), 0);
        for i in (0..N_PERM8).step_by(97) {
            assert_eq!(perm_rank(&perm_unrank(i, 8)), i);
        }
    }

    #[test]
    fn the_solver_sees_the_same_cube() {
        // every face turn of the sticker model matches the cubie model
        for (f, letter) in FACE_LETTERS.iter().enumerate() {
            let mut cube = Cube::solved();
            cube.apply(Move::parse(&letter.to_string()).unwrap());
            assert_eq!(CubieCube::from_cube(&cube), Some(SOLVED.mul(&BASE[f])), "{letter}");
        }
        assert_eq!(CubieCube::from_cube(&Cube::solved()), Some(SOLVED));
        // and the middle slices and whole-cube turns read as the same cube
        let mut cube = Cube::solved();
        for name in ["x", "M", "y'"] {
            cube.apply(Move::parse(name).unwrap());
        }
        assert!(CubieCube::from_cube(&cube).is_some());
    }

    #[test]
    fn solves_scrambles() {
        let t = tables();
        let mut rng = Rng::new(11);
        for round in 0..20 {
            let mut cube = Cube::solved();
            for m in crate::cube::scramble(&mut rng, 30) {
                cube.apply(m);
            }
            // a cube turned around and sliced too
            if round % 2 == 1 {
                for name in ["x", "M'", "y", "S"] {
                    cube.apply(Move::parse(name).unwrap());
                }
            }
            let c = CubieCube::from_cube(&cube).unwrap();
            let sol = t.solve(&c).expect("a solution");
            for m in &sol {
                cube.apply(*m);
            }
            assert!(cube.is_solved(), "round {round}: {:?}", sol.iter().map(|m| m.name()).collect::<Vec<_>>());
            assert!(sol.len() <= 30);
        }
    }

    #[test]
    fn random_state_scrambles_scramble() {
        let t = tables();
        let mut rng = Rng::new(3);
        for _ in 0..5 {
            let s = t.scramble(&mut rng);
            let mut cube = Cube::solved();
            for m in &s {
                cube.apply(*m);
            }
            assert!(!cube.is_solved());
            assert!(s.len() >= 10 && s.len() <= 30, "{}", s.len());
        }
    }
}

#[cfg(test)]
mod report {
    use super::*;

    /// cargo test --release solver_report -- --ignored --nocapture
    #[test]
    #[ignore]
    fn solver_report() {
        let t0 = Instant::now();
        let t = Tables::build();
        println!("tables built in {:?}", t0.elapsed());
        let mut rng = Rng::new(42);
        let (mut lens, mut times) = (Vec::new(), Vec::new());
        for _ in 0..100 {
            let mut c = SOLVED;
            c.set_corner_perm((rng.next() % N_PERM8 as u64) as usize);
            let mut ep: Vec<u8> = (0..12).collect();
            for i in (1..12).rev() {
                ep.swap(i, (rng.next() % (i as u64 + 1)) as usize);
            }
            if parity(&ep) != parity(&c.cp) {
                ep.swap(10, 11);
            }
            c.ep.copy_from_slice(&ep);
            c.set_twist((rng.next() % N_TWIST as u64) as usize);
            c.set_flip((rng.next() % N_FLIP as u64) as usize);
            let s = Instant::now();
            let sol = t.solve(&c).unwrap();
            times.push(s.elapsed().as_millis());
            lens.push(sol.len());
        }
        lens.sort();
        times.sort();
        println!("moves: min {} median {} max {}", lens[0], lens[50], lens[99]);
        println!("ms: median {} p90 {} max {}", times[50], times[90], times[99]);
    }
}
