use crate::audio::RATE;
use std::{f32::consts::TAU, sync::OnceLock};

const STEPS: usize = 16;
const ARRANGEMENT: [usize; 32] =
    [0, 1, 0, 2, 0, 1, 3, 2, 4, 5, 4, 2, 0, 1, 3, 2, 6, 7, 6, 7, 4, 5, 2, 3, 0, 1, 0, 2, 4, 5, 3, 7];
const BARS: usize = ARRANGEMENT.len();

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Track {
    Burrow,
    Foundry,
    Roots,
    Relay,
    Vault,
    Spillway,
    Survey,
}

struct Score {
    bpm: usize,
    root: u8,
    riffs: [&'static [u8; STEPS]; 8],
    kick: &'static [usize],
}

impl Track {
    pub const ALL: [Self; 7] =
        [Self::Burrow, Self::Foundry, Self::Roots, Self::Relay, Self::Vault, Self::Spillway, Self::Survey];

    fn score(self) -> Score {
        // Letters count semitones from the root. Capitals are power chords.
        // Underscores extend a note. Dashes leave room for the rhythm section.
        match self {
            Self::Burrow => Score {
                bpm: 156,
                root: 38,
                riffs: [
                    b"a-aa-D--a-f-G_-f",
                    b"a-aF_-a-K_a-G_--",
                    b"a-a-K__-h-g-D_F-",
                    b"A___---gF_--D_--",
                    b"D__-d-d-h_d-F_--",
                    b"F__-f-f-k-f-A___",
                    b"D___--fH__gF__--",
                    b"a---a---K__D____",
                ],
                kick: &[0, 6, 8, 11, 14],
            },
            Self::Foundry => Score {
                bpm: 146,
                root: 37,
                riffs: [
                    b"a-aB_-aa--aG__d-",
                    b"a-a-D--aG_a-D_-f",
                    b"A__-d-daF_--g---",
                    b"G___--f-D__-B_--",
                    b"D_--d-d-H___h-g-",
                    b"F__-a---G__-A___",
                    b"H___f-d-K__-d---",
                    b"A___--f-G___----",
                ],
                kick: &[0, 3, 7, 8, 12, 14],
            },
            Self::Roots => Score {
                bpm: 138,
                root: 42,
                riffs: [
                    b"a---D_-a-a-K__h-",
                    b"a-d-a--aF__-h---",
                    b"A___--d-f-a-H_K-",
                    b"K___--h-F___d---",
                    b"F__-a-f-H__-a-h-",
                    b"D_-f-a-dH__-A___",
                    b"F___--h-K__-d---",
                    b"D___--f-H___A___",
                ],
                kick: &[0, 4, 7, 8, 11, 14],
            },
            Self::Relay => Score {
                bpm: 158,
                root: 40,
                riffs: [
                    b"a-aa-g-aA_-fg-a-",
                    b"a--gH_--a-aaD_--",
                    b"G__-g-a-H__-k-h-",
                    b"A__-a-f-G_--f-d-",
                    b"H__-h-h-K_--f-h-",
                    b"G__-d---H__-A___",
                    b"G___-h-kM__-H_--",
                    b"H___---gD___A___",
                ],
                kick: &[0, 5, 8, 12, 14],
            },
            Self::Vault => Score {
                bpm: 151,
                root: 36,
                riffs: [
                    b"a--aB_--abaaD_--",
                    b"a-a-g-a-F__-a--d",
                    b"A_-ad-daG__-B_--",
                    b"D___b-a-F__-B_--",
                    b"D__-d-d-K__-d-h-",
                    b"G__-f---D__-A___",
                    b"D___-f-hK__-G_--",
                    b"a---b---D___F___",
                ],
                kick: &[0, 3, 6, 8, 11, 14],
            },
            Self::Spillway => Score {
                bpm: 164,
                root: 35,
                riffs: [
                    b"aaa-a-daA_df-a--",
                    b"a-a-g-gaH_--d-a-",
                    b"A_-ad-afK_-hg-f-",
                    b"H___g-f-D__-B_--",
                    b"D_-dd-a-F_-ff-a-",
                    b"G__-g-f-H_-dA___",
                    b"D___-f-gK__-M_--",
                    b"A___--a-H___A___",
                ],
                kick: &[0, 2, 5, 7, 8, 10, 14],
            },
            Self::Survey => Score {
                bpm: 132,
                root: 45,
                riffs: [
                    b"a-d-a--aF__-k---",
                    b"a-aa-d-fI_--f-d-",
                    b"D__-d-a-H__-f-d-",
                    b"K___--i-H_--d-a-",
                    b"F__-f-f-I__-f-d-",
                    b"D__-f---H__-A___",
                    b"I___--f-K__-F_--",
                    b"D___--d-F___A___",
                ],
                kick: &[0, 3, 6, 8, 11, 15],
            },
        }
    }
}

fn pitch(note: u8) -> f32 {
    440.0 * 2.0_f32.powf((f32::from(note) - 69.0) / 12.0)
}

const WAVE: usize = 2048;
struct Tables {
    sine: [f32; WAVE],
    string: [f32; WAVE],
}
impl Tables {
    fn get() -> &'static Self {
        static TABLES: OnceLock<Tables> = OnceLock::new();
        TABLES.get_or_init(|| Self {
            sine: std::array::from_fn(|i| (TAU * i as f32 / WAVE as f32).sin()),
            string: std::array::from_fn(|i| {
                let p = TAU * i as f32 / WAVE as f32;
                (p.sin()
                    + 0.55 * (2.0 * p).sin()
                    + 0.35 * (3.0 * p).sin()
                    + 0.20 * (4.0 * p).sin()
                    + 0.12 * (5.0 * p).sin()
                    + 0.09 * (7.0 * p).sin())
                    / 1.55
            }),
        })
    }
}

struct Osc {
    phase: u32,
    increment: u32,
}
impl Osc {
    fn new(hz: f32) -> Self {
        Self { phase: 0, increment: (hz * (u32::MAX as f32 + 1.0) / RATE as f32) as u32 }
    }
    fn sample(&mut self, table: &[f32; WAVE]) -> f32 {
        let value = table[(self.phase >> (32 - WAVE.ilog2())) as usize];
        self.phase = self.phase.wrapping_add(self.increment);
        value
    }
}

#[derive(Clone, Copy)]
enum Hit {
    Kick,
    Snare,
    Hat,
    Crash,
    Tom(u8),
    Bass(u8),
    Guitar { note: u8, power: bool },
}

fn add(samples: &mut [f32], start: usize, seconds: f32, gain: f32, voice: Hit) {
    let tables = Tables::get();
    let (hz, decay) = match voice {
        Hit::Kick => (48.0, 15.0),
        Hit::Snare => (181.0, 13.0),
        Hit::Tom(note) => (pitch(note), 10.0),
        Hit::Hat => (2730.0, 34.0),
        Hit::Crash => (2997.0, 8.0),
        Hit::Bass(n) => (pitch(n), 5.0),
        Hit::Guitar { note, power } => (pitch(note), if power { 3.8 } else { 10.5 }),
    };
    let count = (seconds * RATE as f32).ceil() as usize;
    let fade = (0.009 * RATE as f32) as usize;
    let inv_rate = 1.0 / RATE as f32;
    let fall = (-decay * inv_rate).exp();
    let transient_fall = (-72.0 * inv_rate).exp();
    let pitched = matches!(voice, Hit::Kick | Hit::Tom(_));
    let mut fundamental = Osc::new(hz);
    let tracker = fundamental.increment;
    let mut fifth = Osc::new(hz * 1.501);
    let mut overtone = Osc::new(hz * 2.007);
    let mut random = 0xa52b_919du32 ^ (start as u32);
    let (mut noise_body, mut cabinet, mut resonance, mut envelope, mut pick) = (0.0, 0.0, 0.0, 1.0, 1.0);
    let mut cursor = start % samples.len();
    for i in 0..count {
        random = random.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let noise = (random >> 16) as f32 / 32768.0 - 1.0;
        noise_body += 0.23 * (noise - noise_body);
        let bright = noise - noise_body;
        if pitched {
            fundamental.increment = (tracker as f32 * (1.0 + pick * 2.9)) as u32;
        }
        let value = match voice {
            Hit::Kick => 0.91 * fundamental.sample(&tables.sine) + 0.42 * pick * bright,
            Hit::Snare => {
                0.30 * fundamental.sample(&tables.sine)
                    + 0.16 * overtone.sample(&tables.sine)
                    + 0.81 * bright
                    + 0.35 * noise_body
            }
            Hit::Tom(_) => {
                0.73 * fundamental.sample(&tables.sine) + 0.19 * overtone.sample(&tables.sine) + 0.22 * pick * bright
            }
            Hit::Hat | Hit::Crash => {
                let ring = fundamental.sample(&tables.sine) * fifth.sample(&tables.sine);
                0.73 * bright + 0.24 * ring + 0.12 * ring * overtone.sample(&tables.sine)
            }
            Hit::Bass(_) => 0.81 * fundamental.sample(&tables.sine) + 0.28 * overtone.sample(&tables.string),
            Hit::Guitar { power, .. } => {
                let string = fundamental.sample(&tables.string);
                let fifth = if power { 0.50 * fifth.sample(&tables.string) } else { 0.0 };
                let pick_noise = 0.075 * bright * pick;
                let input = (string + fifth + pick_noise) * (2.9 + 2.7 * pick);
                let saturated = input / (1.0 + input.abs());
                cabinet += 0.34 * (saturated - cabinet);
                resonance += 0.040 * (cabinet - resonance);
                cabinet - 0.64 * resonance
            }
        };
        let attack = (i as f32 * 0.022).min(1.0);
        let release = ((count - i) as f32 / fade as f32).min(1.0);
        samples[cursor] += value * gain * envelope * attack * release;
        cursor += 1;
        if cursor == samples.len() {
            cursor = 0;
        }
        envelope *= fall;
        pick *= transient_fall;
    }
}

fn synthesize(track: Track) -> Vec<i16> {
    let score = track.score();
    let step = RATE * 60 / (score.bpm * 4);
    let seconds = step as f32 / RATE as f32;
    let mut song = vec![0.0; step * STEPS * BARS];
    for (bar, phrase) in ARRANGEMENT.into_iter().enumerate() {
        let at = |beat: usize| (bar * STEPS + beat) * step;
        let riff = score.riffs[phrase];
        let breakdown = match track {
            Track::Foundry => (12..16).contains(&bar),
            Track::Spillway => (18..20).contains(&bar),
            Track::Survey => (16..24).contains(&bar),
            _ => (16..20).contains(&bar),
        };
        let reprise = (24..28).contains(&bar);
        let fill = bar % 8 == 7 || bar == 19;
        let kick = if breakdown { &[0, 6, 10, 14][..] } else { score.kick };
        for &beat in kick.iter().filter(|&&beat| !fill || beat < 12) {
            let accent = riff[beat].is_ascii_uppercase() || beat == 0 || beat == 8;
            add(&mut song, at(beat), 0.19, if accent { 0.41 } else { 0.28 }, Hit::Kick);
        }
        if reprise {
            for beat in [9, 15] {
                if !kick.contains(&beat) {
                    add(&mut song, at(beat), 0.15, 0.22, Hit::Kick);
                }
            }
        }
        let snares = if breakdown { &[8][..] } else { &[4, 12][..] };
        for &beat in snares {
            add(&mut song, at(beat), 0.18, if breakdown { 0.36 } else { 0.31 }, Hit::Snare);
        }
        for beat in (0..STEPS).step_by(if breakdown { 4 } else { 2 }).filter(|&beat| !fill || beat < 12) {
            add(&mut song, at(beat), 0.075, if beat % 4 == 0 { 0.065 } else { 0.040 }, Hit::Hat);
        }
        if matches!(bar, 0 | 8 | 16 | 20 | 24) {
            add(&mut song, at(0), 0.48, 0.10, Hit::Crash);
        }
        if fill {
            add(&mut song, at(12), 0.096, 0.10, Hit::Tom(55));
            add(&mut song, at(13), 0.106, 0.16, Hit::Tom(51));
            add(&mut song, at(14), 0.095, 0.11, Hit::Tom(51));
            add(&mut song, at(15), 0.13, 0.20, Hit::Tom(46));
        }

        for (beat, &symbol) in riff.iter().enumerate().filter(|(_, symbol)| symbol.is_ascii_alphabetic()) {
            let note = score.root + (symbol.to_ascii_lowercase() - b'a');
            let held = riff[beat + 1..].iter().take_while(|&&step| step == b'_').count() as f32;
            let power = symbol.is_ascii_uppercase();
            let duration = seconds * (held + if power { 0.95 } else { 0.77 });
            let gain = if power {
                0.38
            } else if beat % 4 == 0 {
                0.32
            } else {
                0.24
            };
            add(&mut song, at(beat), duration, gain, Hit::Guitar { note: note + 12, power });
            if reprise && power {
                // A higher answer follows sustained chords on the returning riff.
                add(
                    &mut song,
                    at(beat) + step / 3,
                    duration * 0.78,
                    0.11,
                    Hit::Guitar { note: note + 24, power: false },
                );
            }
            add(&mut song, at(beat), duration, if power { 0.16 } else { 0.13 }, Hit::Bass(note));
        }
    }
    song.into_iter().map(|value| (value * 29_000.0).clamp(-30_000.0, 30_000.0) as i16).collect()
}

pub fn samples(track: Track) -> &'static [i16] {
    static TRACKS: [OnceLock<Vec<i16>>; Track::ALL.len()] = [const { OnceLock::new() }; Track::ALL.len()];
    TRACKS[track as usize].get_or_init(|| synthesize(track))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn each_score_has_its_own_loop_and_fits_the_effects_mix() {
        let mut fingerprints = Vec::new();
        for track in Track::ALL {
            let pcm = samples(track);
            assert_eq!(pcm.len(), RATE * 60 / (track.score().bpm * 4) * STEPS * BARS);
            let peak = pcm.iter().map(|&x| i32::from(x).abs()).max().unwrap();
            assert!((9000..30000).contains(&peak));
            let fingerprint =
                pcm.iter().take(RATE * 4).step_by(23).fold(0u64, |h, &x| h.wrapping_mul(31).wrapping_add(x as u64));
            assert!(!fingerprints.contains(&fingerprint));
            fingerprints.push(fingerprint);
        }
    }
}
