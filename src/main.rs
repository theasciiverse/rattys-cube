mod app;
mod audio;
mod cube;
mod raster;
mod rng;
mod scene;
mod solver;
mod stats;
mod ui;

use app::{App, Drag};
use cube::Move;
use ratatui::crossterm::event::{
    self, DisableMouseCapture, EnableMouseCapture, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers, KeyboardEnhancementFlags, MouseButton, MouseEvent,
    MouseEventKind, PopKeyboardEnhancementFlags, PushKeyboardEnhancementFlags,
};
use ratatui::crossterm::execute;
use ratatui::crossterm::terminal::{supports_keyboard_enhancement, window_size};
use std::io;
use std::time::{Duration, Instant, SystemTime};

const SNAPSHOT_EVERY: Duration = Duration::from_millis(500);

const HELP: &str = "rattys-cube [--seed N] [--mute]

Ratty's Cube: a 3x3 twisty cube in the terminal, drawn in 3D, with a
speedcubing timer. Drag a sticker with the mouse to turn its layer, or use
the notation keys:

  R L U D F B   turn a face clockwise (Shift: the other way)
  M E S         turn a middle slice
  x y z         turn the whole cube
  Space         scramble and start a timed solve (15 s inspection; your
                first turn starts the clock)
  Backspace     undo          Esc   stop the solve
  h             a hint: the moves that solve it from here
  Enter         show me: solve it, slowly
  Arrows        look around   0     look home    + -   zoom
  Tab           the net       n     a solved cube    F8  sound on/off
  ?             help          q     quit

Times are kept in ~/.local/share/rattys-cube/times.

  --seed N    fixed random seed (scrambles)
  --mute      start with the sound off

Logging: RUST_LOG=debug rattys-cube 2>rattys-cube.log
";

fn main() -> io::Result<()> {
    env_logger::init();
    let args: Vec<String> = std::env::args().skip(1).collect();
    let has = |f: &str| args.iter().any(|a| a == f);
    let after = |f: &str| args.iter().position(|a| a == f).and_then(|i| args.get(i + 1)).cloned();
    if has("--help") || has("-h") {
        print!("{HELP}");
        return Ok(());
    }
    if has("--version") || has("-V") {
        println!("rattys-cube {}", env!("CARGO_PKG_VERSION"));
        return Ok(());
    }
    let seed = after("--seed")
        .and_then(|v| v.parse().ok())
        .unwrap_or_else(|| SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_or(1, |d| d.as_nanos() as u64));

    // open audio before the alternate screen, so any ALSA chatter lands above it
    let audio = audio::Audio::new(has("--mute"));
    let mut app = App::new(seed, audio);
    log::info!("start version {} seed {seed} solves {} audio {} muted {}", env!("CARGO_PKG_VERSION"), app.stats.solves.len(), app.audio.available(), app.audio.muted);

    let mut terminal = ratatui::init();
    let kitty = supports_keyboard_enhancement().unwrap_or(false);
    if kitty {
        let flags = KeyboardEnhancementFlags::DISAMBIGUATE_ESCAPE_CODES | KeyboardEnhancementFlags::REPORT_EVENT_TYPES;
        execute!(io::stdout(), PushKeyboardEnhancementFlags(flags))?;
    }
    execute!(io::stdout(), EnableMouseCapture)?;
    app.y_scale = cell_y_scale();
    let size = terminal.size()?;
    log::info!("terminal {}x{} kitty_keyboard {kitty} y_scale {:.3}", size.width, size.height, app.y_scale);
    let result = run(&mut terminal, &mut app);
    let _ = execute!(io::stdout(), DisableMouseCapture);
    if kitty {
        let _ = execute!(io::stdout(), PopKeyboardEnhancementFlags);
    }
    ratatui::restore();
    result
}

/// How much wider than tall a half-block pixel is, from the terminal's cell
/// size in pixels; 1 (cells twice as tall as wide) when it does not say or
/// says something no font is.
fn cell_y_scale() -> f32 {
    match window_size() {
        Ok(ws) if ws.columns > 0 && ws.rows > 0 && ws.width > 0 && ws.height > 0 => {
            let cw = ws.width as f32 / ws.columns as f32;
            let ch = ws.height as f32 / ws.rows as f32;
            let ratio = ch / cw;
            if (1.5..=2.8).contains(&ratio) { 2.0 / ratio } else { 1.0 }
        }
        _ => 1.0,
    }
}

fn run(terminal: &mut ratatui::DefaultTerminal, app: &mut App) -> io::Result<()> {
    let mut last = Instant::now();
    let mut snapshot = Instant::now();
    loop {
        terminal.draw(|f| ui::draw(app, f.area(), f.buffer_mut()))?;
        if event::poll(app.idle_for())? {
            loop {
                match event::read()? {
                    Event::Key(k) => key(app, k),
                    Event::Mouse(m) => mouse(app, m),
                    Event::Resize(w, h) => {
                        app.y_scale = cell_y_scale();
                        log::info!("resize {w}x{h} y_scale {:.3}", app.y_scale);
                    }
                    _ => {}
                }
                if !event::poll(Duration::ZERO)? {
                    break;
                }
            }
        }
        let now = Instant::now();
        app.step(now.duration_since(last).as_secs_f32().min(0.1));
        last = now;
        if app.quit {
            log::info!("quit");
            return Ok(());
        }
        if snapshot.elapsed() >= SNAPSHOT_EVERY {
            snapshot = Instant::now();
            log::debug!("snapshot {}", app.snapshot());
        }
    }
}

fn key(app: &mut App, k: KeyEvent) {
    log::debug!("key {:?} {:?} {:?}", k.code, k.kind, k.modifiers);
    if k.kind == KeyEventKind::Release {
        return;
    }
    if k.modifiers.contains(KeyModifiers::CONTROL) && k.code == KeyCode::Char('c') {
        app.quit = true;
        return;
    }
    if app.help {
        if matches!(k.code, KeyCode::Esc | KeyCode::Char('?') | KeyCode::F(1) | KeyCode::Enter) {
            app.help = false;
        } else if k.code == KeyCode::Char('q') {
            app.quit = true;
        }
        return;
    }
    let shift = k.modifiers.contains(KeyModifiers::SHIFT);
    match k.code {
        KeyCode::Char(c) => {
            let upper = c.to_ascii_uppercase();
            let lower = c.to_ascii_lowercase();
            if "RLUDFBMES".contains(upper) {
                let prime = c.is_ascii_uppercase() || shift;
                if let Some(m) = Move::letter(upper, prime) {
                    app.play(m);
                }
                return;
            }
            if "xyz".contains(lower) {
                let prime = c.is_ascii_uppercase() || shift;
                if let Some(m) = Move::letter(lower, prime) {
                    app.play(m);
                }
                return;
            }
            match c {
                ' ' => app.new_solve(),
                'h' => app.ask_hint(),
                'q' => app.quit = true,
                'n' => app.reset(),
                '?' => app.help = true,
                '0' => app.cam = scene::Camera::HOME,
                '+' | '=' => app.cam.zoom = (app.cam.zoom * 1.1).min(2.5),
                '-' | '_' => app.cam.zoom = (app.cam.zoom / 1.1).max(0.4),
                _ => {}
            }
        }
        KeyCode::Backspace => app.undo(),
        KeyCode::Enter => app.show_me(),
        KeyCode::Esc => app.abort(),
        KeyCode::Tab => app.show_net = !app.show_net,
        KeyCode::F(1) => app.help = true,
        KeyCode::F(8) => app.toggle_sound(),
        KeyCode::Home => app.cam = scene::Camera::HOME,
        KeyCode::Left => app.cam.yaw -= 0.15,
        KeyCode::Right => app.cam.yaw += 0.15,
        KeyCode::Up => app.cam.pitch = (app.cam.pitch + 0.12).min(1.45),
        KeyCode::Down => app.cam.pitch = (app.cam.pitch - 0.12).max(-1.45),
        _ => {}
    }
}

fn mouse(app: &mut App, m: MouseEvent) {
    log::debug!("mouse {:?} at {},{} {:?}", m.kind, m.column, m.row, m.modifiers);
    if app.help {
        return;
    }
    let a = app.cube_area;
    let inside = m.column >= a.x && m.column < a.x + a.width && m.row >= a.y && m.row < a.y + a.height;
    match m.kind {
        MouseEventKind::Down(MouseButton::Left) if inside => {
            let (px, py) = ((m.column - a.x) as usize, (m.row - a.y) as usize * 2 + 1);
            let pick = app.canvas.as_ref().map_or(0, |c| c.pick_at(px, py).max(c.pick_at(px, py - 1)));
            app.drag = Some(if pick > 0 {
                Drag::Sticker { index: pick as usize - 1, from: (m.column, m.row), turned: false }
            } else {
                Drag::Orbit { last: (m.column, m.row) }
            });
        }
        MouseEventKind::Drag(MouseButton::Left) => match app.drag {
            Some(Drag::Sticker { index, from, turned: false }) => {
                let dx = m.column as f32 - from.0 as f32;
                let dy = (m.row as f32 - from.1 as f32) * 2.0;
                if dx.abs() + dy.abs() >= 2.0 {
                    let scene = app.scene();
                    if let Some(mv) = scene.drag_turn(&app.cube, index, dx, dy) {
                        log::info!("drag on sticker {index} by {dx},{dy} turns {}", mv.name());
                        app.play(mv);
                    }
                    app.drag = Some(Drag::Sticker { index, from, turned: true });
                }
            }
            Some(Drag::Orbit { last }) => {
                app.cam.yaw += (m.column as f32 - last.0 as f32) * 0.06;
                app.cam.pitch = (app.cam.pitch + (m.row as f32 - last.1 as f32) * 0.12).clamp(-1.45, 1.45);
                app.drag = Some(Drag::Orbit { last: (m.column, m.row) });
            }
            _ => {}
        },
        MouseEventKind::Up(_) => app.drag = None,
        MouseEventKind::ScrollUp => app.cam.zoom = (app.cam.zoom * 1.08).min(2.5),
        MouseEventKind::ScrollDown => app.cam.zoom = (app.cam.zoom / 1.08).max(0.4),
        _ => {}
    }
}
