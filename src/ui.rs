//! What is on screen: the cube in half blocks, and beside it (when there is
//! room) the clock, the times, a flat net of the cube and the keys.

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};

use crate::app::{App, Phase};
use crate::cube::{Colour, V3};
use crate::raster::Canvas;
use crate::stats::fmt_time;

const AMBER: Color = Color::Rgb(255, 176, 0);
const GREEN: Color = Color::Rgb(80, 250, 123);
const DIM: Color = Color::Rgb(120, 130, 140);
const TEXT: Color = Color::Rgb(210, 214, 220);
const PANEL_BG: Color = Color::Rgb(10, 12, 14);
pub const PANEL_W: u16 = 28;

fn put(buf: &mut Buffer, x: u16, y: u16, s: &str, style: Style, max: u16) {
    let area = buf.area;
    if y >= area.y + area.height || x >= area.x + area.width {
        return;
    }
    let width = max.min(area.x + area.width - x) as usize;
    buf.set_stringn(x, y, s, width, style);
}

fn colour(c: Colour) -> Color {
    let [r, g, b] = c.rgb();
    Color::Rgb(r as u8, g as u8, b as u8)
}

pub fn draw(app: &mut App, area: Rect, buf: &mut Buffer) {
    let panel = area.width >= 80 && area.height >= 20;
    let cube_area = if panel { Rect { width: area.width - PANEL_W, ..area } } else { Rect { height: area.height.saturating_sub(2), ..area } };
    app.cube_area = cube_area;
    let (w, h) = (cube_area.width as usize, cube_area.height as usize * 2);
    if app.canvas.as_ref().is_none_or(|c| c.w != w || c.h != h) {
        app.canvas = Some(Canvas::new(w.max(1), h.max(2)));
    }
    let scene = app.scene();
    let turning = app.turning();
    let canvas = app.canvas.as_mut().unwrap();
    scene.draw(canvas, &app.cube, turning);
    canvas.blit(buf, cube_area);

    if panel {
        side_panel(app, Rect { x: area.x + area.width - PANEL_W, width: PANEL_W, ..area }, buf);
    } else {
        status_lines(app, Rect { y: area.y + cube_area.height, height: area.height - cube_area.height, ..area }, buf);
    }
    if app.help {
        help(area, buf);
    }
}

fn phase_line(app: &App) -> (String, Color) {
    match &app.phase {
        Phase::Practice => ("Practice: turn freely".into(), DIM),
        Phase::Scrambling => ("Scrambling...".into(), AMBER),
        Phase::Inspecting { .. } => ("Inspect. Your first turn".into(), AMBER),
        Phase::Solving { .. } => ("Solving".into(), GREEN),
        Phase::Solved { solve, best } => (format!("Solved, {} moves{}", solve.moves, if *best { ", BEST!" } else { "" }), GREEN),
    }
}

fn side_panel(app: &App, area: Rect, buf: &mut Buffer) {
    buf.set_style(area, Style::default().bg(PANEL_BG));
    let x = area.x + 2;
    let w = area.width - 3;
    let mut y = area.y + 1;
    put(buf, x, y, "RATTY'S CUBE", Style::default().fg(AMBER).add_modifier(Modifier::BOLD), w);
    y += 2;
    let clock_colour = match app.phase {
        Phase::Solving { .. } | Phase::Solved { .. } => GREEN,
        Phase::Inspecting { .. } => AMBER,
        _ => TEXT,
    };
    big_text(buf, x, y, &app.clock(), clock_colour, w);
    y += 4;
    let (line, c) = phase_line(app);
    put(buf, x, y, &line, Style::default().fg(c), w);
    if matches!(app.phase, Phase::Inspecting { .. }) {
        put(buf, x, y + 1, "starts the clock", Style::default().fg(AMBER), w);
    }
    y += 3;

    let t = |v: Option<u64>| v.map_or("-".to_string(), fmt_time);
    let avg = |n: usize| match app.stats.average(n) {
        None => "-".to_string(),
        Some(None) => "DNF".to_string(),
        Some(Some(ms)) => fmt_time(ms),
    };
    for (label, value) in [("best", t(app.stats.best())), ("ao5", avg(5)), ("ao12", avg(12)), ("solves", app.stats.solves.len().to_string())] {
        put(buf, x, y, label, Style::default().fg(DIM), w);
        put(buf, x + 8, y, &value, Style::default().fg(TEXT), w.saturating_sub(8));
        y += 1;
    }
    y += 1;

    // below the net: the scramble while it matters, else a hint, else the
    // last moves, then a note
    let (label, words, colour): (&str, Vec<String>, Color) = match &app.phase {
        Phase::Scrambling | Phase::Inspecting { .. } | Phase::Solving { .. } => ("scramble", app.scramble_text.split(' ').map(String::from).collect(), DIM),
        _ => match &app.hint {
            Some(h) => ("hint", h.clone(), AMBER),
            None => ("", app.recent.iter().cloned().collect(), DIM),
        },
    };
    let bottom = area.y + area.height - 4;
    let lines = wrap(&words, w as usize);
    // the net, unless the scramble or a hint needs the room
    let text_rows = if label.is_empty() { 0 } else { lines.len() as u16 + 1 };
    if app.show_net && y + 10 + text_rows <= bottom {
        net(app, buf, x, y);
        y += 10;
    }
    if !label.is_empty() && y < bottom {
        put(buf, x, y, label, Style::default().fg(colour).add_modifier(Modifier::BOLD), w);
        y += 1;
    }
    for line in lines {
        if y >= bottom {
            break;
        }
        put(buf, x, y, &line, Style::default().fg(colour), w);
        y += 1;
    }
    if let Some((note, _)) = &app.note
        && y < bottom
    {
        put(buf, x, y, note, Style::default().fg(AMBER), w);
    }

    let keys = ["drag a face to turn it", "Space scramble  h hint", "Enter show me  ? help"];
    for (i, k) in keys.iter().enumerate() {
        let ky = area.y + area.height - keys.len() as u16 - 1 + i as u16;
        if ky > y {
            put(buf, x, ky, k, Style::default().fg(DIM), w);
        }
    }
}

/// Words into lines of at most `width` columns.
fn wrap(words: &[String], width: usize) -> Vec<String> {
    let mut lines = Vec::new();
    let mut line = String::new();
    for w in words.iter().filter(|w| !w.is_empty()) {
        if !line.is_empty() && line.len() + 1 + w.len() > width {
            lines.push(std::mem::take(&mut line));
        }
        if !line.is_empty() {
            line.push(' ');
        }
        line.push_str(w);
    }
    if !line.is_empty() {
        lines.push(line);
    }
    lines
}

fn status_lines(app: &App, area: Rect, buf: &mut Buffer) {
    let (line, c) = phase_line(app);
    put(buf, area.x + 1, area.y, &format!("{}  {}", app.clock(), line), Style::default().fg(c).add_modifier(Modifier::BOLD), area.width - 1);
    put(buf, area.x + 1, area.y + 1, "drag faces  Space scramble  ? help  q quit", Style::default().fg(DIM), area.width - 1);
}

/// The cube unfolded: up on top, then left, front, right and back, then down.
fn net(app: &App, buf: &mut Buffer, x0: u16, y0: u16) {
    // (block column, block row, face normal, sticker position for row r and column c)
    type Place = fn(i8, i8) -> V3;
    let faces: [(u16, u16, V3, Place); 6] = [
        (1, 0, V3::new(0, 1, 0), |r, c| V3::new(c - 1, 1, r - 1)),
        (0, 1, V3::new(-1, 0, 0), |r, c| V3::new(-1, 1 - r, c - 1)),
        (1, 1, V3::new(0, 0, 1), |r, c| V3::new(c - 1, 1 - r, 1)),
        (2, 1, V3::new(1, 0, 0), |r, c| V3::new(1, 1 - r, 1 - c)),
        (3, 1, V3::new(0, 0, -1), |r, c| V3::new(1 - c, 1 - r, -1)),
        (1, 2, V3::new(0, -1, 0), |r, c| V3::new(c - 1, -1, 1 - r)),
    ];
    for (bc, br, normal, place) in faces {
        for r in 0..3i8 {
            for c in 0..3i8 {
                let Some(col) = app.cube.colour_at(place(r, c), normal) else { continue };
                // a lower half block a column apart: small squares with
                // gaps between them, so each face reads as a 3x3 grid
                let (x, y) = (x0 + bc * 6 + c as u16 * 2, y0 + br * 3 + r as u16);
                put(buf, x, y, "▄", Style::default().fg(colour(col)), 1);
            }
        }
    }
}

/// Digits three cells wide and three tall, drawn with half blocks.
fn big_text(buf: &mut Buffer, x: u16, y: u16, s: &str, c: Color, max: u16) {
    // 3x5 pixel glyphs, rows top to bottom
    fn glyph(ch: char) -> [u8; 5] {
        match ch {
            '0' => [7, 5, 5, 5, 7],
            '1' => [2, 6, 2, 2, 7],
            '2' => [7, 1, 7, 4, 7],
            '3' => [7, 1, 7, 1, 7],
            '4' => [5, 5, 7, 1, 1],
            '5' => [7, 4, 7, 1, 7],
            '6' => [7, 4, 7, 5, 7],
            '7' => [7, 1, 1, 1, 1],
            '8' => [7, 5, 7, 5, 7],
            '9' => [7, 5, 7, 1, 7],
            '.' => [0, 0, 0, 0, 2],
            ':' => [0, 2, 0, 2, 0],
            '+' => [0, 2, 7, 2, 0],
            'D' => [6, 5, 5, 5, 6],
            'N' => [5, 7, 7, 7, 5],
            'F' => [7, 4, 6, 4, 4],
            _ => [0; 5],
        }
    }
    let mut cx = x;
    for ch in s.chars() {
        let g = glyph(ch);
        let width = if matches!(ch, '.' | ':') { 1 } else { 3 };
        if cx + width > x + max {
            break;
        }
        for row in 0..3u16 {
            for col in 0..width {
                let bit = |r: usize| -> bool {
                    let bits = if width == 1 { g.get(r).map_or(0, |b| (b >> 1) & 1) } else { g.get(r).map_or(0, |b| (b >> (2 - col)) & 1) };
                    bits == 1
                };
                let (top, bottom) = (bit(row as usize * 2), bit(row as usize * 2 + 1));
                let sym = match (top, bottom) {
                    (true, true) => "█",
                    (true, false) => "▀",
                    (false, true) => "▄",
                    _ => " ",
                };
                put(buf, cx + col, y + row, sym, Style::default().fg(c), 1);
            }
        }
        cx += width + 1;
    }
}

fn help(area: Rect, buf: &mut Buffer) {
    let lines = [
        "RATTY'S CUBE",
        "",
        "Drag a sticker to turn its layer; drag",
        "the background to look around.",
        "",
        "R L U D F B   turn a face clockwise",
        "M E S         turn a middle slice",
        "x y z         turn the whole cube",
        "Shift         the same, the other way",
        "",
        "Space    scramble and start a solve",
        "Backspace  undo     Esc  stop the solve",
        "h        a hint     Enter  show me",
        "Arrows   look around    0  look home",
        "+ -      zoom           Tab  the net",
        "n        a solved cube (practice)",
        "F8       sound on or off",
        "q        quit",
        "",
        "Inspection is 15 s: your first turn",
        "starts the clock (+2 after 15, DNF",
        "after 17).",
    ];
    let w = 44u16.min(area.width);
    let h = (lines.len() as u16 + 2).min(area.height);
    let r = Rect { x: area.x + (area.width - w) / 2, y: area.y + (area.height - h) / 2, width: w, height: h };
    for y in r.y..r.y + r.height {
        for x in r.x..r.x + r.width {
            if let Some(cell) = buf.cell_mut((x, y)) {
                cell.reset();
                cell.set_bg(PANEL_BG);
            }
        }
    }
    for (i, l) in lines.iter().enumerate() {
        let style = if i == 0 { Style::default().fg(AMBER).add_modifier(Modifier::BOLD) } else { Style::default().fg(TEXT) };
        put(buf, r.x + 2, r.y + 1 + i as u16, l, style.bg(PANEL_BG), w - 3);
    }
}
