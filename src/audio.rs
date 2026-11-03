//! Sounds, all made here from square, triangle and noise waves: no sound
//! files. (The synthesis follows 1D-Pong's.)

use rodio::buffer::SamplesBuffer;
use rodio::{MixerDeviceSink, Source};
use std::num::NonZero;

const RATE: u32 = 44_100;

#[derive(Clone, Copy, Debug)]
pub enum Sound {
    /// a layer settling; quieter for scramble turns
    Click { soft: bool },
    /// the inspection calls at 8 and 12 seconds
    Call,
    /// the clock starts
    Go,
    Solved,
    Best,
    Toggle,
}

pub struct Audio {
    sink: Option<MixerDeviceSink>,
    pub muted: bool,
}

#[derive(Clone, Copy)]
enum Wave {
    Square,
    Triangle,
    Noise,
}

/// One note: frequency sweeps from `f0` to `f1` over `secs`, with a short
/// attack and a linear decay.
fn note(out: &mut Vec<f32>, wave: Wave, f0: f32, f1: f32, secs: f32, vol: f32) {
    let n = (secs * RATE as f32) as usize;
    let mut phase = 0.0f32;
    let mut seed = 0x9e37_79b9u32;
    for i in 0..n {
        let k = i as f32 / n as f32;
        let f = f0 + (f1 - f0) * k;
        phase = (phase + f / RATE as f32).fract();
        let s = match wave {
            Wave::Square => {
                if phase < 0.5 {
                    1.0
                } else {
                    -1.0
                }
            }
            Wave::Triangle => 4.0 * (phase - 0.5).abs() - 1.0,
            Wave::Noise => {
                seed ^= seed << 13;
                seed ^= seed >> 17;
                seed ^= seed << 5;
                (seed as f32 / u32::MAX as f32) * 2.0 - 1.0
            }
        };
        let attack = (i as f32 / (RATE as f32 * 0.003)).min(1.0);
        out.push(s * vol * attack * (1.0 - k));
    }
}

impl Audio {
    pub fn new(muted: bool) -> Audio {
        let sink = match rodio::DeviceSinkBuilder::open_default_sink() {
            Ok(mut s) => {
                s.log_on_drop(false);
                Some(s)
            }
            Err(e) => {
                log::warn!("no audio: {e}");
                None
            }
        };
        Audio { sink, muted }
    }

    /// No device at all, for tests.
    #[cfg(test)]
    pub fn silent() -> Audio {
        Audio { sink: None, muted: true }
    }

    pub fn available(&self) -> bool {
        self.sink.is_some()
    }

    pub fn play(&self, s: Sound) {
        if self.muted {
            return;
        }
        let Some(sink) = &self.sink else { return };
        let mut v = Vec::new();
        match s {
            Sound::Click { soft } => {
                let vol = if soft { 0.08 } else { 0.2 };
                note(&mut v, Wave::Noise, 0.0, 0.0, 0.012, vol);
                note(&mut v, Wave::Triangle, 210.0, 140.0, 0.035, vol * 1.3);
            }
            Sound::Call => note(&mut v, Wave::Square, 880.0, 880.0, 0.09, 0.14),
            Sound::Go => note(&mut v, Wave::Square, 1320.0, 1320.0, 0.05, 0.14),
            Sound::Solved => {
                for f in [523.0, 659.0, 784.0] {
                    note(&mut v, Wave::Square, f, f, 0.09, 0.16);
                }
                note(&mut v, Wave::Square, 1047.0, 1047.0, 0.3, 0.16);
            }
            Sound::Best => {
                for f in [523.0, 659.0, 784.0, 1047.0, 784.0, 1047.0] {
                    note(&mut v, Wave::Square, f, f, 0.08, 0.16);
                }
                note(&mut v, Wave::Square, 1319.0, 1319.0, 0.45, 0.16);
            }
            Sound::Toggle => note(&mut v, Wave::Square, 880.0, 880.0, 0.03, 0.1),
        }
        let buf = SamplesBuffer::new(NonZero::new(1).unwrap(), NonZero::new(RATE).unwrap(), v);
        sink.mixer().add(buf.amplify(0.8));
    }
}
