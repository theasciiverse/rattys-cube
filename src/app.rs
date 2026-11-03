//! The game's state: the cube, turns on their way, the camera, the solve
//! (practice, inspection, solving, solved) and the times.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use crate::cube::{Cube, Move, scramble};
use crate::raster::Canvas;
use crate::rng::Rng;
use crate::scene::{Camera, Scene, Turning};
use crate::stats::{Penalty, Solve, Stats, fmt_time};
use ratatui::layout::Rect;

/// A player's turn takes this long; turns queued behind it go faster.
const TURN_SECS: f32 = 0.14;
/// A scramble turn
const SCRAMBLE_SECS: f32 = 0.045;
pub const SCRAMBLE_LEN: usize = 25;
/// WCA inspection: 15 s, then +2 until 17 s, then DNF
const INSPECTION: f32 = 15.0;
const INSPECTION_DNF: f32 = 17.0;

#[derive(Clone, Debug)]
pub enum Phase {
    /// turn freely, no clock
    Practice,
    /// the scramble is being played onto the cube
    Scrambling,
    Inspecting { since: Instant },
    Solving { since: Instant, penalty: Penalty },
    Solved { solve: Solve, best: bool },
}

#[derive(Clone, Copy, Debug)]
struct Queued {
    m: Move,
    secs: f32,
    /// a player's move (counted, undoable), not a scramble turn
    player: bool,
}

pub enum Drag {
    /// on sticker `index`, from this cell; one turn per drag
    Sticker { index: usize, from: (u16, u16), turned: bool },
    /// on the background: orbit the camera
    Orbit { last: (u16, u16) },
}

pub struct App {
    pub cube: Cube,
    queue: VecDeque<Queued>,
    turning: Option<(Queued, f32)>,
    pub cam: Camera,
    pub phase: Phase,
    pub stats: Stats,
    /// the player's moves since the last scramble or reset, for undo
    history: Vec<Move>,
    pub moves: u32,
    pub recent: VecDeque<String>,
    pub scramble_text: String,
    rng: Rng,
    pub show_net: bool,
    pub help: bool,
    pub quit: bool,
    pub drag: Option<Drag>,
    /// what was drawn last, for the mouse
    pub canvas: Option<Canvas>,
    pub cube_area: Rect,
    /// output pixels are this much wider than tall
    pub y_scale: f32,
}

impl App {
    pub fn new(seed: u64) -> App {
        App {
            cube: Cube::solved(),
            queue: VecDeque::new(),
            turning: None,
            cam: Camera::HOME,
            phase: Phase::Practice,
            stats: Stats::load(),
            history: Vec::new(),
            moves: 0,
            recent: VecDeque::new(),
            scramble_text: String::new(),
            rng: Rng::new(seed),
            show_net: true,
            help: false,
            quit: false,
            drag: None,
            canvas: None,
            cube_area: Rect::default(),
            y_scale: 1.0,
        }
    }

    pub fn turning(&self) -> Option<Turning> {
        self.turning.map(|(q, t)| Turning { m: q.m, t: (t / q.secs).clamp(0.0, 1.0) })
    }

    pub fn busy(&self) -> bool {
        self.turning.is_some() || !self.queue.is_empty()
    }

    pub fn scene(&self) -> Scene {
        let (w, h) = self.canvas.as_ref().map_or((1, 1), |c| (c.w, c.h));
        Scene::new(&self.cam, w, h, self.y_scale)
    }

    /// A move from the keyboard or the mouse.
    pub fn play(&mut self, m: Move) {
        if matches!(self.phase, Phase::Scrambling) {
            return;
        }
        if let Phase::Inspecting { since } = self.phase
            && !m.is_rotation()
        {
            let waited = since.elapsed().as_secs_f32();
            let penalty = if waited > INSPECTION_DNF {
                Penalty::Dnf
            } else if waited > INSPECTION {
                Penalty::Plus2
            } else {
                Penalty::Ok
            };
            log::info!("solve started after {waited:.2}s of inspection, penalty {penalty:?}");
            self.phase = Phase::Solving { since: Instant::now(), penalty };
        }
        if !m.is_rotation() {
            self.moves += 1;
        }
        self.history.push(m);
        log::info!("move {} (queue {})", m.name(), self.queue.len());
        self.queue.push_back(Queued { m, secs: TURN_SECS, player: true });
    }

    pub fn undo(&mut self) {
        if matches!(self.phase, Phase::Scrambling) {
            return;
        }
        if let Some(m) = self.history.pop() {
            log::info!("undo {}", m.name());
            if !m.is_rotation() {
                self.moves += 1;
            }
            self.queue.push_back(Queued { m: m.inverse(), secs: TURN_SECS, player: true });
        }
    }

    /// A fresh scramble from a solved cube, then inspection.
    pub fn new_solve(&mut self) {
        if !matches!(self.phase, Phase::Practice | Phase::Solved { .. }) {
            return;
        }
        self.queue.clear();
        self.turning = None;
        self.cube = Cube::solved();
        let s = scramble(&mut self.rng, SCRAMBLE_LEN);
        self.scramble_text = s.iter().map(|m| m.name()).collect::<Vec<_>>().join(" ");
        log::info!("scramble {}", self.scramble_text);
        for m in s {
            self.queue.push_back(Queued { m, secs: SCRAMBLE_SECS, player: false });
        }
        self.history.clear();
        self.moves = 0;
        self.recent.clear();
        self.phase = Phase::Scrambling;
    }

    /// Back to practice, leaving the cube as it is.
    pub fn abort(&mut self) {
        if matches!(self.phase, Phase::Scrambling | Phase::Inspecting { .. } | Phase::Solving { .. }) {
            log::info!("solve abandoned in {:?}", self.phase);
            self.phase = Phase::Practice;
        }
    }

    /// A solved cube, in practice.
    pub fn reset(&mut self) {
        if matches!(self.phase, Phase::Practice | Phase::Solved { .. }) {
            log::info!("reset to solved");
            self.queue.clear();
            self.turning = None;
            self.cube = Cube::solved();
            self.history.clear();
            self.moves = 0;
            self.recent.clear();
            self.phase = Phase::Practice;
        }
    }

    pub fn step(&mut self, dt: f32) {
        if self.turning.is_none()
            && let Some(mut q) = self.queue.pop_front()
        {
            // catch up when moves pile up behind the one turning
            if q.player {
                q.secs = TURN_SECS / (1.0 + self.queue.len() as f32);
            }
            self.turning = Some((q, 0.0));
        }
        let Some((q, t)) = self.turning.as_mut() else { return };
        *t += dt;
        if *t < q.secs {
            return;
        }
        let q = *q;
        self.turning = None;
        self.cube.apply(q.m);
        if q.player {
            self.recent.push_back(q.m.name());
            while self.recent.len() > 12 {
                self.recent.pop_front();
            }
        }
        match &self.phase {
            Phase::Scrambling if self.queue.is_empty() => {
                log::info!("inspection");
                self.phase = Phase::Inspecting { since: Instant::now() };
            }
            Phase::Solving { since, penalty } if self.cube.is_solved() => {
                let solve = Solve {
                    ms: since.elapsed().as_millis() as u64,
                    penalty: *penalty,
                    moves: self.moves,
                    scramble: self.scramble_text.clone(),
                };
                let best = solve.result().is_some_and(|r| self.stats.best().is_none_or(|b| r < b));
                log::info!("solved in {} ({:?}, {} moves){}", fmt_time(solve.ms), solve.penalty, solve.moves, if best { ", a new best" } else { "" });
                self.stats.add(solve.clone());
                self.phase = Phase::Solved { solve, best };
            }
            _ => {}
        }
    }

    /// The clock as shown: inspection counting down, the solve counting up.
    pub fn clock(&self) -> String {
        match &self.phase {
            Phase::Inspecting { since } => {
                let left = INSPECTION - since.elapsed().as_secs_f32();
                if left > 0.0 {
                    format!("{}", left.ceil() as i32)
                } else if left > INSPECTION - INSPECTION_DNF {
                    "+2".into()
                } else {
                    "DNF".into()
                }
            }
            Phase::Solving { since, .. } => fmt_time(since.elapsed().as_millis() as u64),
            Phase::Solved { solve, .. } => match solve.result() {
                Some(ms) if solve.penalty == Penalty::Plus2 => format!("{}+", fmt_time(ms)),
                Some(ms) => fmt_time(ms),
                None => "DNF".into(),
            },
            _ => "0.00".into(),
        }
    }

    pub fn snapshot(&self) -> String {
        format!(
            "phase {} clock {} moves {} turning {:?} queue {} yaw {:.2} pitch {:.2} zoom {:.2} solved {} solves {}",
            match self.phase {
                Phase::Practice => "practice",
                Phase::Scrambling => "scrambling",
                Phase::Inspecting { .. } => "inspecting",
                Phase::Solving { .. } => "solving",
                Phase::Solved { .. } => "solved",
            },
            self.clock(),
            self.moves,
            self.turning.map(|(q, _)| q.m.name()),
            self.queue.len(),
            self.cam.yaw,
            self.cam.pitch,
            self.cam.zoom,
            self.cube.is_solved(),
            self.stats.solves.len()
        )
    }

    /// How long until something on screen changes by itself.
    pub fn idle_for(&self) -> Duration {
        if self.busy() || matches!(self.phase, Phase::Inspecting { .. } | Phase::Solving { .. }) {
            Duration::from_millis(16)
        } else {
            Duration::from_millis(250)
        }
    }
}
