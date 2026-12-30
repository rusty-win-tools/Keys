use crate::design::{Design, Profile};
use std::f32::consts::TAU;

pub const RATE: u32 = 48_000;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Stroke {
    Tap,
    Space,
    Return,
    Erase,
}

impl Stroke {
    pub fn audible(self, design: Design, muted: bool) -> bool {
        !muted && design.volume != 0 && (self == Self::Tap || design.accents != 0)
    }
}

struct Voice {
    profile: Profile,
    step: f32,
    level: f32,
    length: u32,
    frame: u32,
    noise: u32,
    low: f32,
}

impl Voice {
    fn new(design: Design, stroke: Stroke, seed: u32) -> Self {
        let (hz, duration) = match design.profile {
            Profile::Felt => (156., 0.085),
            Profile::Switch => (1830., 0.064),
            Profile::Timber => (405., 0.174),
            Profile::Glass => (830., 0.330),
        };
        let ratio = match stroke {
            Stroke::Tap => 1.,
            Stroke::Space => 0.65,
            Stroke::Return => 0.78,
            Stroke::Erase => 1.28,
        };
        let accent = if stroke == Stroke::Tap {
            1.
        } else {
            design.accents as f32 / 100.
        };
        let variation = 0.982 + (seed & 255) as f32 * 0.00014;
        let pitch = 2_f32.powf(design.pitch as f32 / 12.);
        Self {
            profile: design.profile,
            step: TAU * hz * ratio * pitch * variation / RATE as f32,
            level: design.volume as f32 * 0.006 * accent,
            length: (RATE as f32 * duration * design.release as f32 / 100.) as u32,
            frame: 0,
            noise: seed,
            low: 0.,
        }
    }

    fn sample(&mut self) -> f32 {
        self.noise ^= self.noise << 13;
        self.noise ^= self.noise >> 17;
        self.noise ^= self.noise << 5;
        let noise = self.noise as i32 as f32 / i32::MAX as f32;
        self.low += (noise - self.low) * 0.18;
        let p = self.frame as f32 * self.step;
        let t = self.frame as f32 / self.length as f32;
        let attack = (self.frame as f32 / 22.).min(1.);
        self.frame += 1;
        let wave = match self.profile {
            Profile::Felt => 0.68 * (p * (1. + 0.14 * (-9. * t).exp())).sin() + 0.64 * self.low,
            Profile::Switch => {
                let rebound = (-52. * (t - 0.27).abs()).exp();
                let snap = (-16. * t).exp() + 1.6 * rebound;
                (0.88 * (noise - self.low) + 0.46 * p.sin()) * snap
            }
            Profile::Timber => {
                0.72 * p.sin() + 0.28 * (p * 2.62).sin() + 0.25 * noise * (-64. * t).exp()
            }
            Profile::Glass => 0.57 * p.sin() + 0.24 * (p * 1.5).sin() + 0.16 * (p * 3.97).sin(),
        };
        self.level * wave * attack * (-6. * t).exp() * (1. - t)
    }
}

#[derive(Default)]
pub struct Synth {
    voices: [Option<Voice>; 16],
    cursor: usize,
    seed: u32,
}

impl Synth {
    pub fn strike(&mut self, design: Design, stroke: Stroke) {
        self.seed = self
            .seed
            .wrapping_mul(1_664_525)
            .wrapping_add(1_013_904_223);
        self.voices[self.cursor] = Some(Voice::new(design, stroke, self.seed));
        self.cursor = (self.cursor + 1) % self.voices.len();
    }

    pub fn render(&mut self, stereo: &mut [f32]) {
        stereo.fill(0.);
        for slot in &mut self.voices {
            let Some(voice) = slot else { continue };
            for frame in stereo.as_chunks_mut::<2>().0 {
                if voice.frame >= voice.length {
                    *slot = None;
                    break;
                }
                frame[0] += voice.sample();
            }
        }
        for frame in stereo.as_chunks_mut::<2>().0 {
            let x = frame[0];
            frame.fill(x / (1. + x.abs()));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn render(design: Design, stroke: Stroke) -> Vec<f32> {
        let mut synth = Synth::default();
        synth.strike(design, stroke);
        let mut samples = vec![0.; RATE as usize * 2];
        synth.render(&mut samples);
        samples
    }

    fn energy(samples: &[f32]) -> f32 {
        samples.iter().map(|x| x * x).sum()
    }

    #[test]
    fn voices_are_distinct_stereo_signals_that_decay_to_silence() {
        let signals = Profile::ALL.map(|profile| {
            render(
                Design {
                    profile,
                    ..Default::default()
                },
                Stroke::Tap,
            )
        });
        for (i, samples) in signals.iter().enumerate() {
            assert!(energy(&samples[..2000]) > 0.1);
            assert_eq!(energy(&samples[40000..]), 0.);
            assert!(samples.as_chunks::<2>().0.iter().all(|f| f[0] == f[1]));
            for other in &signals[..i] {
                let distance: f32 = samples.iter().zip(other).map(|(x, y)| (x - y).abs()).sum();
                assert!(distance > 1.);
            }
        }
    }

    #[test]
    fn mute_master_and_accents_are_independent() {
        let mut design = Design {
            accents: 0,
            ..Default::default()
        };
        assert!(!Stroke::Tap.audible(design, true));
        assert!(!Stroke::Space.audible(design, false));
        assert_eq!(energy(&render(design, Stroke::Return)), 0.);
        let tap = energy(&render(design, Stroke::Tap));
        design.volume /= 2;
        assert!(energy(&render(design, Stroke::Tap)) < tap / 2.);
        design.volume = 0;
        assert_eq!(energy(&render(design, Stroke::Tap)), 0.);
    }

    #[test]
    fn tuning_changes_pitch_and_tail_independently() {
        let mut design = Design {
            profile: Profile::Glass,
            pitch: -8,
            release: 40,
            ..Default::default()
        };
        let low = render(design, Stroke::Tap);
        design.pitch = 8;
        let high = render(design, Stroke::Tap);
        let crossings = |samples: &[f32]| {
            samples[..4000]
                .windows(2)
                .filter(|p| p[0] < 0. && p[1] >= 0.)
                .count()
        };
        assert!(crossings(&high) > crossings(&low) * 2);
        design.release = 180;
        let sustained = render(design, Stroke::Tap);
        assert_eq!(energy(&high[15000..]), 0.);
        assert!(energy(&sustained[15000..]) > 0.01);
    }

    #[test]
    fn sustained_repetition_is_bounded_across_buffer_boundaries() {
        let mut synth = Synth::default();
        let mut buffer = [0.; 960];
        let design = Design {
            volume: 100,
            profile: Profile::Glass,
            release: 180,
            ..Default::default()
        };
        for _ in 0..80 {
            synth.strike(design, Stroke::Space);
            synth.render(&mut buffer);
            assert!(buffer.iter().all(|x| x.abs() < 1.));
        }
        synth.render(&mut buffer);
        assert!(energy(&buffer) > 0.1);
    }
}
