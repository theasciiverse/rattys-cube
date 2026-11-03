//! The game's state: the cube, turns on their way, the camera, the solve
//! (practice, inspection, solving, solved) and the times.

use std::collections::VecDeque;
use std::sync::Arc;
use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant};

use crate::audio::{Audio, Sound};
use crate::cube::{Cube, Move, scramble};
use crate::raster::Canvas;
use crate::rng::Rng;
use crate::scene::{Camera, Scene, Turning};
use crate::solver::{CubieCube, Tables};
use crate::stats::{Penalty, Solve, Stats, fmt_time};
use ratatui::layout::Rect;

/// A player's turn takes this long; turns queued behind it go faster.
const TURN_SECS: f32 = 0.14;
/// A scramble turn
const SCRAMBLE_SECS: f32 = 0.045;
/// A turn of "show me", slow enough to follow
const SHOW_SECS: f32 = 0.32;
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
    /// keeps its pace when turns pile up ("show me")
    steady: bool,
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
    /// the solver's tables, once built (in the background, at start)
    tables: Option<Arc<Tables>>,
    tables_rx: Option<Receiver<Tables>>,
    /// the solution shown by H, until the cube changes
    pub hint: Option<Vec<String>>,
    /// a short note in the panel, and when it was set
    pub note: Option<(String, Instant)>,
    pub audio: Audio,
    /// inspection calls made (8 and 12 seconds)
    calls: u8,
}

impl App {
    pub fn new(seed: u64, audio: Audio) -> App {
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let t = Instant::now();
            let tables = Tables::build();
            log::info!("solver tables built in {:?}", t.elapsed());
            let _ = tx.send(tables);
        });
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
            tables: None,
            tables_rx: Some(rx),
            hint: None,
            note: None,
            audio,
            calls: 0,
        }
    }

    /// F8: sound on or off.
    pub fn toggle_sound(&mut self) {
        self.audio.muted = !self.audio.muted;
        log::info!("sound {}", if self.audio.muted { "off" } else { "on" });
        self.say(if self.audio.muted { "Sound off" } else { "Sound on" });
        self.audio.play(Sound::Toggle);
    }

    fn say(&mut self, s: &str) {
        log::info!("note: {s}");
        self.note = Some((s.to_string(), Instant::now()));
    }

    fn on_the_clock(&self) -> bool {
        matches!(self.phase, Phase::Scrambling | Phase::Inspecting { .. } | Phase::Solving { .. })
    }

    /// A solution for the cube as it will be once queued turns are done.
    fn solution(&mut self) -> Option<Vec<Move>> {
        let Some(t) = self.tables.clone() else {
            self.say("The solver is still warming up");
            return None;
        };
        let mut cube = self.cube.clone();
        if let Some((q, _)) = self.turning {
            cube.apply(q.m);
        }
        for q in &self.queue {
            cube.apply(q.m);
        }
        let c = CubieCube::from_cube(&cube)?;
        let start = Instant::now();
        let sol = t.solve(&c);
        log::info!("solved for a hint in {:?}: {:?}", start.elapsed(), sol.as_ref().map(|s| s.iter().map(|m| m.name()).collect::<Vec<_>>()));
        sol
    }

    /// H: the next moves of a solution, shown in the panel.
    pub fn ask_hint(&mut self) {
        if self.on_the_clock() {
            self.say("No hints on the clock");
            return;
        }
        if let Some(sol) = self.solution() {
            if sol.is_empty() {
                self.say("It is solved");
            } else {
                self.hint = Some(sol.iter().map(|m| m.name()).collect());
            }
        }
    }

    /// Enter: play a solution, slowly enough to follow.
    pub fn show_me(&mut self) {
        if self.on_the_clock() {
            self.abort();
        }
        if let Some(sol) = self.solution() {
            if sol.is_empty() {
                self.say("It is solved");
                return;
            }
            self.say(&format!("Solving in {} moves", sol.len()));
            self.hint = None;
            for m in sol {
                self.history.push(m);
                self.queue.push_back(Queued { m, secs: SHOW_SECS, player: true, steady: true });
            }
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
            self.audio.play(Sound::Go);
            self.phase = Phase::Solving { since: Instant::now(), penalty };
        }
        if !m.is_rotation() {
            self.moves += 1;
        }
        self.history.push(m);
        self.hint = None;
        log::info!("move {} (queue {})", m.name(), self.queue.len());
        self.queue.push_back(Queued { m, secs: TURN_SECS, player: true, steady: false });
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
            self.hint = None;
            self.queue.push_back(Queued { m: m.inverse(), secs: TURN_SECS, player: true, steady: false });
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
        // a random-state scramble once the solver is ready, random moves before
        let s = match &self.tables {
            Some(t) => t.scramble(&mut self.rng),
            None => scramble(&mut self.rng, SCRAMBLE_LEN),
        };
        self.scramble_text = s.iter().map(|m| m.name()).collect::<Vec<_>>().join(" ");
        log::info!("scramble {}", self.scramble_text);
        for m in s {
            self.queue.push_back(Queued { m, secs: SCRAMBLE_SECS, player: false, steady: true });
        }
        self.hint = None;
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
            self.hint = None;
            self.phase = Phase::Practice;
        }
    }

    pub fn step(&mut self, dt: f32) {
        if let Some(rx) = &self.tables_rx
            && let Ok(t) = rx.try_recv()
        {
            self.tables = Some(Arc::new(t));
            self.tables_rx = None;
        }
        if self.note.as_ref().is_some_and(|(_, at)| at.elapsed() > Duration::from_secs(3)) {
            self.note = None;
        }
        if self.turning.is_none()
            && let Some(mut q) = self.queue.pop_front()
        {
            // catch up when moves pile up behind the one turning
            if !q.steady {
                q.secs = TURN_SECS / (1.0 + self.queue.len() as f32);
            }
            self.turning = Some((q, 0.0));
        }
        // the judge's calls during inspection, at 8 and 12 seconds
        if let Phase::Inspecting { since } = self.phase {
            let s = since.elapsed().as_secs_f32();
            let due = if s >= 12.0 { 2 } else if s >= 8.0 { 1 } else { 0 };
            if due > self.calls {
                self.calls = due;
                log::info!("inspection call at {s:.1}s");
                self.audio.play(Sound::Call);
            }
        }
        let Some((q, t)) = self.turning.as_mut() else { return };
        *t += dt;
        if *t < q.secs {
            return;
        }
        let q = *q;
        self.turning = None;
        self.cube.apply(q.m);
        self.audio.play(Sound::Click { soft: !q.player });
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
                self.calls = 0;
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
                self.audio.play(if best { Sound::Best } else { Sound::Solved });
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
        if self.busy() || self.tables_rx.is_some() || matches!(self.phase, Phase::Inspecting { .. } | Phase::Solving { .. }) {
            Duration::from_millis(16)
        } else {
            Duration::from_millis(250)
        }
    }
}
