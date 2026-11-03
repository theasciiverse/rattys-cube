//! Solve times, kept in $XDG_DATA_HOME/rattys-cube/times
//! (~/.local/share/rattys-cube/times, %APPDATA%\rattys-cube\times on
//! Windows), one solve per line: milliseconds, penalty (ok, +2 or dnf),
//! moves, and the scramble.

use std::path::PathBuf;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Penalty {
    Ok,
    Plus2,
    Dnf,
}

#[derive(Clone, Debug)]
pub struct Solve {
    pub ms: u64,
    pub penalty: Penalty,
    pub moves: u32,
    pub scramble: String,
}

impl Solve {
    /// The time that counts, None for a DNF.
    pub fn result(&self) -> Option<u64> {
        match self.penalty {
            Penalty::Ok => Some(self.ms),
            Penalty::Plus2 => Some(self.ms + 2000),
            Penalty::Dnf => None,
        }
    }
}

fn path() -> Option<PathBuf> {
    let env = |k: &str| std::env::var_os(k).filter(|v| !v.is_empty()).map(PathBuf::from);
    let base = env("XDG_DATA_HOME")
        .or_else(|| if cfg!(windows) { env("APPDATA") } else { None })
        .or_else(|| env("HOME").map(|h| h.join(".local/share")))?;
    Some(base.join("rattys-cube").join("times"))
}

#[derive(Default)]
pub struct Stats {
    pub solves: Vec<Solve>,
}

impl Stats {
    pub fn load() -> Stats {
        let mut s = Stats::default();
        let Some(text) = path().and_then(|p| std::fs::read_to_string(p).ok()) else { return s };
        for line in text.lines() {
            let f: Vec<&str> = line.split('\t').collect();
            if f.len() < 4 {
                continue;
            }
            let penalty = match f[1] {
                "+2" => Penalty::Plus2,
                "dnf" => Penalty::Dnf,
                _ => Penalty::Ok,
            };
            if let (Ok(ms), Ok(moves)) = (f[0].parse(), f[2].parse()) {
                s.solves.push(Solve { ms, penalty, moves, scramble: f[3].to_string() });
            }
        }
        s
    }

    pub fn add(&mut self, solve: Solve) {
        let line = format!(
            "{}\t{}\t{}\t{}\n",
            solve.ms,
            match solve.penalty {
                Penalty::Ok => "ok",
                Penalty::Plus2 => "+2",
                Penalty::Dnf => "dnf",
            },
            solve.moves,
            solve.scramble
        );
        if let Some(p) = path() {
            if let Some(dir) = p.parent() {
                let _ = std::fs::create_dir_all(dir);
            }
            use std::io::Write;
            match std::fs::OpenOptions::new().create(true).append(true).open(&p) {
                Ok(mut f) => {
                    if let Err(e) = f.write_all(line.as_bytes()) {
                        log::warn!("could not save the solve: {e}");
                    }
                }
                Err(e) => log::warn!("could not open {}: {e}", p.display()),
            }
        }
        self.solves.push(solve);
    }

    pub fn best(&self) -> Option<u64> {
        self.solves.iter().filter_map(Solve::result).min()
    }

    /// The WCA average of the last `n`: drop the best and the worst, mean
    /// the rest; a DNF counts as worst, and two DNFs make it a DNF.
    /// None until there are `n` solves; Some(None) for a DNF average.
    pub fn average(&self, n: usize) -> Option<Option<u64>> {
        if self.solves.len() < n {
            return None;
        }
        let last = &self.solves[self.solves.len() - n..];
        let dnfs = last.iter().filter(|s| s.result().is_none()).count();
        if dnfs > 1 {
            return Some(None);
        }
        let mut times: Vec<u64> = last.iter().map(|s| s.result().unwrap_or(u64::MAX)).collect();
        times.sort_unstable();
        let kept = &times[1..n - 1];
        Some(Some(kept.iter().sum::<u64>() / kept.len() as u64))
    }
}

pub fn fmt_time(ms: u64) -> String {
    let (s, cs) = (ms / 1000, (ms % 1000) / 10);
    if s >= 60 { format!("{}:{:02}.{:02}", s / 60, s % 60, cs) } else { format!("{s}.{cs:02}") }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn solve(ms: u64, penalty: Penalty) -> Solve {
        Solve { ms, penalty, moves: 50, scramble: String::new() }
    }

    #[test]
    fn average_of_five_drops_best_and_worst() {
        let mut s = Stats::default();
        for ms in [10_000, 12_000, 11_000, 30_000, 9_000] {
            s.solves.push(solve(ms, Penalty::Ok));
        }
        assert_eq!(s.average(5), Some(Some(11_000)));
        assert_eq!(s.average(12), None);
        s.solves.push(solve(5_000, Penalty::Dnf));
        // last five: 12, 11, 30, 9, DNF -> drop 9 and DNF
        assert_eq!(s.average(5), Some(Some(17_666)));
        s.solves.push(solve(5_000, Penalty::Dnf));
        assert_eq!(s.average(5), Some(None));
    }

    #[test]
    fn times_read_like_a_timer() {
        assert_eq!(fmt_time(9_876), "9.87");
        assert_eq!(fmt_time(83_450), "1:23.45");
    }
}
