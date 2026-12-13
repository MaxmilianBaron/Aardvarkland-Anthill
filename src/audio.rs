mod fireplace;
#[cfg(windows)]
#[path = "audio_windows.rs"]
mod output;
#[cfg(unix)]
#[path = "audio_unix.rs"]
mod output;
use crate::burrow::hearth::door;
use crate::music::{self, Track};
use fireplace::Fireplace;
use output::AudioDevice;
use std::f32::consts::TAU;
use std::io;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU8, Ordering};
use std::sync::OnceLock;

pub const RATE: usize = 22_050;
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Sound {
    Click,
    Lash,
    Pulse,
    Mechanism,
    HearthStoneDoor,
    RivetShot,
    RivetRack,
    Aardvark(bool),
    Ant(AntSound, AntVoice),
    SurveyTone(u8),
    Burrow,
    RepeatShot,
    RegentWindup,
    Quench,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum AntSound {
    Alert,
    Windup,
    Snap,
    Hurt,
    Death,
    Spit,
    SpitWindup,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum AntVoice {
    Worker,
    Guard,
    Spitter,
    Warden,
    Regent,
}

impl AntVoice {
    pub const ALL: [Self; 5] = [Self::Worker, Self::Guard, Self::Spitter, Self::Warden, Self::Regent];
}

impl AntSound {
    const ALL: [Self; 7] =
        [Self::Alert, Self::Windup, Self::Snap, Self::Hurt, Self::Death, Self::Spit, Self::SpitWindup];
}

const ANT_CLIP_BASE: usize = 16;

impl Sound {
    fn is_priority_cue(self) -> bool {
        matches!(
            self,
            Self::Burrow | Self::RegentWindup | Self::RivetRack | Self::Ant(AntSound::Windup | AntSound::SpitWindup, _)
        )
    }

    fn index(self) -> usize {
        match self {
            Self::Click => 0,
            Self::Lash => 1,
            Self::Pulse => 2,
            Self::Mechanism => 3,
            Self::RivetShot => 4,
            Self::RivetRack => 5,
            Self::Aardvark(dead) => 6 + usize::from(dead),
            Self::Burrow => 8,
            Self::RepeatShot => 9,
            Self::RegentWindup => 10,
            Self::SurveyTone(index) => 11 + usize::from(index.min(2)),
            Self::HearthStoneDoor => 14,
            Self::Quench => 15,
            Self::Ant(cue, voice) => ANT_CLIP_BASE + cue as usize * AntVoice::ALL.len() + voice as usize,
        }
    }
}

pub fn wave(samples: &[i16]) -> Vec<u8> {
    let size = (samples.len() * 2) as u32;
    let mut wav = Vec::with_capacity(size as usize + 44);
    wav.extend(b"RIFF");
    wav.extend((size + 36).to_le_bytes());
    wav.extend(b"WAVEfmt ");
    wav.extend(16u32.to_le_bytes());
    wav.extend(1u16.to_le_bytes());
    wav.extend(1u16.to_le_bytes());
    wav.extend((RATE as u32).to_le_bytes());
    wav.extend((RATE as u32 * 2).to_le_bytes());
    wav.extend(2u16.to_le_bytes());
    wav.extend(16u16.to_le_bytes());
    wav.extend(b"data");
    wav.extend(size.to_le_bytes());
    for x in samples {
        wav.extend(x.to_le_bytes());
    }
    wav
}

fn synth(sound: Sound) -> Vec<i16> {
    let seconds = match sound {
        Sound::Click => 0.20,
        Sound::Lash => 0.29,
        Sound::Pulse => 0.31,
        Sound::Mechanism => 0.99,
        Sound::RivetShot => 0.45,
        Sound::RivetRack => 0.36,
        Sound::HearthStoneDoor => door::DURATION + 0.16,
        Sound::Quench => 0.92,
        Sound::Aardvark(false) => 0.40,
        Sound::Aardvark(true) => 0.83,
        Sound::SurveyTone(_) => 0.78,
        Sound::Burrow => 0.62,
        Sound::RepeatShot => 0.155,
        Sound::RegentWindup => 0.98,
        Sound::Ant(AntSound::Alert, _) => 0.54,
        Sound::Ant(AntSound::Windup, _) => 0.39,
        Sound::Ant(AntSound::Snap, _) => 0.19,
        Sound::Ant(AntSound::Hurt, _) => 0.25,
        Sound::Ant(AntSound::Death, AntVoice::Regent | AntVoice::Warden) => 0.90,
        Sound::Ant(AntSound::Death, _) => 0.66,
        Sound::Ant(AntSound::Spit, _) => 0.38,
        Sound::Ant(AntSound::SpitWindup, _) => 0.69,
    };
    let mut seed = 0x5169a349u32;
    let mut smooth = 0.0;
    let mut bass = 0.0;
    let mut vocal_phase = 0.0;
    (0..(seconds * RATE as f32) as usize)
        .map(|i| {
            let t = i as f32 / RATE as f32;
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let noise = (seed >> 16) as f32 / 32768.0 - 1.0;
            smooth += (noise - smooth) * 0.14;
            bass += (smooth - bass) * 0.045;
            let attack = (t * 400.0).min(1.0);
            let ending = (1.0 - t / seconds).powi(2);
            let tone = |hz: f32, bend: f32| ((hz + bend * t) * t * TAU).sin();
            let ring = |delay: f32, decay: f32| if t >= delay { (-(t - delay) * decay).exp() } else { 0.0 };
            let rasp = smooth - bass;
            let grain = noise - smooth;
            let sample = match sound {
                Sound::Click => {
                    (noise * 0.28 + tone(1180.0, -3200.0) * 0.27)
                        * ((-75.0 * t).exp() + if t > 0.066 { (-92.0 * (t - 0.066)).exp() * 0.7 } else { 0.0 })
                }
                Sound::Lash => {
                    let whip = rasp * ring(0.0, 12.0) * 0.75 + grain * ring(0.021, 155.0) * 0.25;
                    let tip = (bass * 1.35 + tone(142.0, -175.0) * 0.27) * ring(0.047, 29.0);
                    whip + tip
                }
                Sound::Pulse => {
                    let discharge = (rasp * 0.77 + grain * 0.37) * ring(0.0, 93.0);
                    let body = (tone(108.0, -95.0) * 0.59 + tone(143.0, -135.0) * 0.25 + bass * 1.48) * ring(0.0, 15.0);
                    let coil = (tone(482.0, -590.0) * 0.22 + rasp * 0.14) * ring(0.019, 29.0);
                    let receiver = (grain * 0.17 + tone(248.0, -80.0) * 0.12) * ring(0.091, 74.0);
                    discharge + body + coil + receiver
                }
                Sound::Quench => {
                    let valve = (tone(182.0, -54.0) * 0.45 + bass * 0.52) * ring(0.0, 30.0);
                    let steam = (grain - smooth) * 0.53 + rasp * 0.30;
                    valve + steam * (1.0 - (-t * 28.0).exp()) * (-t * 5.0).exp()
                }
                Sound::Mechanism => {
                    let travel = ((t - 0.045) / 0.82).clamp(0.0, 1.0);
                    let motion = (std::f32::consts::PI * travel).sin();
                    let release = (1.0 - (t / 0.058)).max(0.0);
                    let seat = if t >= 0.84 { (-(t - 0.84) * 32.0).exp() } else { 0.0 };
                    let scrape = (smooth - bass) * 0.63 + bass * 1.7;
                    let roll = (t * TAU * (51.0 + 7.0 * travel)).sin() * 0.16;
                    let latch = (bass * 1.2 + tone(113.0, -32.0) * 0.22) * release;
                    let stop = (bass * 1.9 + tone(79.0, -14.0) * 0.18) * seat;
                    // The opening motion is continuous, with a latch and a soft stop at either end.
                    (scrape + roll) * motion * (0.62 + 0.38 * motion) + latch + stop
                }
                Sound::HearthStoneDoor => {
                    let latch = (smooth * 0.32 + tone(285.0, -52.0) * 0.08) * ring(0.0, 65.0);
                    let strokes = door::TRAVEL
                        .iter()
                        .enumerate()
                        .map(|(index, &(start, end))| {
                            let start = start * door::DURATION;
                            let end = end * door::DURATION;
                            let travel = ((t - start) / (end - start)).clamp(0.0, 1.0);
                            let slide = (smooth * 0.29 + bass * 0.17) * (std::f32::consts::PI * travel).sin().powi(2);
                            let hit = (t - end).max(0.0);
                            let clay = (hit * TAU * (225.0 - index as f32 * 17.0)).sin();
                            let tap = (0.15 * clay + smooth * 0.23) * ring(end, 68.0)
                                + (smooth * 0.14) * ring(end + 0.035, 75.0);
                            slide + tap
                        })
                        .sum::<f32>();
                    (latch + strokes) * 0.52
                }
                Sound::RivetShot => {
                    let blast = (grain * 0.43 + rasp * 1.01 + bass * 1.15) * ring(0.0, 41.0);
                    let body = (tone(67.0, -45.0) * 0.76 + tone(101.0, -71.0) * 0.24 + bass * 1.75) * ring(0.0, 10.5);
                    let chamber = (rasp * 0.29 + tone(191.0, -44.0) * 0.16) * ring(0.042, 36.0);
                    let bounce = (bass * 0.72 + rasp * 0.23) * ring(0.113, 27.0);
                    let wall_return = (rasp * 0.13 + bass * 0.32) * ring(0.158, 18.0);
                    blast + body + chamber + bounce + wall_return
                }
                Sound::RivetRack => {
                    let slide = (t * 56.0).min(1.0) * ring(0.0, 12.0);
                    let latch = (rasp * 0.38 + bass * 1.08 + tone(119.0, -62.0) * 0.24)
                        * ring(crate::weapon_animation::CATCH, 57.0);
                    let forward =
                        (rasp * 0.43 + tone(155.0, -85.0) * 0.13) * ring(crate::weapon_animation::RETURN, 42.0);
                    let lock = (grain * 0.25 + bass * 1.13 + tone(98.0, -29.0) * 0.26)
                        * ring(crate::weapon_animation::LOCK, 64.0);
                    (rasp * 0.66 + bass * 0.46) * slide + latch + forward + lock
                }
                Sound::RegentWindup => {
                    let rise = (t * 3.0).min(1.0) * ending;
                    let discord = tone(57.0, 12.0) * 0.39 + tone(62.0, 10.0) * 0.24;
                    (discord + bass * 1.1 + (smooth - bass) * 0.36) * rise
                }
                Sound::RepeatShot => {
                    let report = (grain * 0.30 + rasp * 0.81) * ring(0.0, 80.0);
                    let body = (tone(57.0, -44.0) * 0.82 + tone(118.0, -119.0) * 0.22 + bass * 1.72) * ring(0.0, 19.5);
                    let action = (rasp * 0.36 + tone(215.0, -170.0) * 0.16) * ring(0.045, 64.0);
                    let lock = (grain * 0.12 + tone(331.0, -90.0) * 0.08) * ring(0.103, 96.0);
                    report + body + action + lock
                }
                Sound::Burrow => {
                    let scrape = (t * 18.0).min(1.0);
                    let first_crack = (rasp * 0.75 + grain * 0.22) * ring(0.055, 61.0);
                    let second_crack = (rasp * 0.63 + grain * 0.15) * ring(0.175, 47.0);
                    let rumble = (bass * 1.5 + tone(84.0, -72.0) * 0.20) * scrape * ring(0.0, 4.5);
                    let falling_grit = (grain * 0.16 + rasp * 0.17) * ring(0.29, 13.0);
                    rasp * scrape * 0.42 + first_crack + second_crack + rumble + falling_grit
                }
                Sound::SurveyTone(index) => {
                    let hz = [196.0, 246.94, 329.63][usize::from(index.min(2))];
                    (0.27 * tone(hz, 0.0) + 0.09 * tone(hz * 2.0, 0.0) + 0.05 * tone(hz * 3.0, 0.0)) * (-2.6 * t).exp()
                }
                Sound::Aardvark(dead) => {
                    let p = t / seconds;
                    let flutter = (TAU * t * (if dead { 12.0 } else { 17.0 })).sin();
                    let pitch = if dead { 174.0 - 96.0 * p } else { 207.0 + 40.0 * (p * 4.9).sin() - 92.0 * p };
                    vocal_phase += (pitch + flutter * 18.0 + smooth * 19.0) / RATE as f32;
                    let phase = vocal_phase * TAU;
                    let throat = phase.sin() * 0.43
                        + (phase * 2.0).sin() * 0.22
                        + (phase * 3.0).sin() * 0.16
                        + (phase * 5.0).sin() * 0.09;
                    let nasal = (phase * 3.0 + 0.15 * (phase * 0.5).sin()).sin() * 0.13;
                    let breath = (smooth - bass) * 0.46 * (-5.2 * t).exp();
                    let bleat = (0.73 + 0.27 * flutter) * ((p * 27.0).min(1.0));
                    (throat * 0.68 + nasal + breath + bass * 0.25) * bleat
                }
                Sound::Ant(cue, kind) => {
                    let (size, weight, breath) = match kind {
                        AntVoice::Worker => (1.0, 0.63, 0.74),
                        AntVoice::Guard => (0.78, 0.96, 0.70),
                        AntVoice::Spitter => (0.91, 0.79, 1.15),
                        AntVoice::Warden => (0.62, 1.28, 0.79),
                        AntVoice::Regent => (0.46, 1.57, 0.91),
                    };
                    let p = t / seconds;
                    let (pitch, grain_rate, vocal) = match cue {
                        AntSound::Alert => (188.0 + 84.0 * (p * 3.2).sin() - 51.0 * p, 12.0, 0.65),
                        AntSound::Windup => (133.0 + 82.0 * p, 23.0, 0.36),
                        AntSound::Snap => (129.0 - 72.0 * p, 49.0, 0.14),
                        AntSound::Hurt => (290.0 - 174.0 * p, 33.0, 0.56),
                        AntSound::Death => (162.0 - 112.0 * p, 14.0, 0.59),
                        AntSound::Spit => (148.0 - 108.0 * p, 38.0, 0.28),
                        AntSound::SpitWindup => (92.0 + 115.0 * p, 10.0 + 14.0 * p, 0.37),
                    };
                    vocal_phase += (pitch * size + rasp * 25.0) / RATE as f32;
                    let phase = vocal_phase * TAU;
                    let throat = phase.sin() * 0.49
                        + (phase * 2.0).sin() * 0.27
                        + (phase * 3.0).sin() * 0.15
                        + (phase * 5.0).sin() * 0.09;
                    let rattling = 0.46 + 0.54 * (-6.5 * (t * grain_rate * size).fract()).exp();
                    let base = (throat * vocal + rasp * 0.57 * breath) * rattling + bass * 0.47 * weight;
                    let detail = match cue {
                        AntSound::Alert => (rasp * 0.35 + tone(90.0 * size, -28.0) * 0.17) * ring(0.17, 8.0),
                        AntSound::Hurt => (grain * 0.30 + rasp * 0.42 + bass * 1.12 * weight) * ring(0.0, 53.0),
                        AntSound::Death => {
                            let drop = (bass * 1.08 + tone(79.0 * size, -30.0) * 0.31) * weight;
                            drop * ring(seconds * 0.36, 20.0) + rasp * 0.28 * ring(seconds * 0.61, 18.0)
                        }
                        AntSound::Snap => (grain * 0.36 + bass * 1.20 * weight) * ring(0.0, 88.0),
                        AntSound::SpitWindup => {
                            (tone(525.0 * size, 190.0) * 0.23 + grain * 0.28)
                                * (p * 14.0).min(1.0)
                                * (0.65 + 0.35 * (p * 54.0).sin())
                        }
                        _ => rasp * 0.15 * breath,
                    };
                    base + detail
                }
            };
            let fade = if matches!(sound, Sound::Mechanism | Sound::HearthStoneDoor) {
                ((seconds - t) * 75.0).clamp(0.0, 1.0)
            } else {
                ending
            };
            (sample * attack * fade * 23000.0) as i16
        })
        .collect()
}

pub fn samples(sound: Sound) -> &'static [i16] {
    const COUNT: usize = ANT_CLIP_BASE + AntSound::ALL.len() * AntVoice::ALL.len();
    static CLIPS: [OnceLock<Vec<i16>>; COUNT] = [const { OnceLock::new() }; COUNT];
    CLIPS[sound.index()].get_or_init(|| synth(sound))
}

static MUSIC_ENABLED: AtomicBool = AtomicBool::new(true);
static MASTER_VOLUME: AtomicU8 = AtomicU8::new(100);
static MUSIC_VOLUME: AtomicU8 = AtomicU8::new(100);
static RESTING: AtomicBool = AtomicBool::new(false);

pub fn set_volumes(master: u8, music: u8) {
    MASTER_VOLUME.store(master, Ordering::Relaxed);
    MUSIC_VOLUME.store(music, Ordering::Relaxed);
}

static LEVEL_SCORE: AtomicU8 = AtomicU8::new(0);

pub fn toggle_music() {
    MUSIC_ENABLED.fetch_xor(true, Ordering::Relaxed);
}
pub fn select_music(track: Track) {
    LEVEL_SCORE.store(track as u8, Ordering::Relaxed);
}
pub fn set_resting(resting: bool) {
    RESTING.store(resting, Ordering::Relaxed);
}

#[derive(Default)]
struct PeakEnvelope {
    peak: i32,
}

impl PeakEnvelope {
    fn follow(&mut self, value: i32, release: i32) -> i32 {
        self.peak = (self.peak - release).max(value.abs());
        self.peak
    }
}

struct MusicMix {
    position: usize,
    effect_peak: PeakEnvelope,
    warning_peak: PeakEnvelope,
    level: i32,
}

impl MusicMix {
    fn new() -> Self {
        Self { position: 0, effect_peak: PeakEnvelope::default(), warning_peak: PeakEnvelope::default(), level: 0 }
    }

    fn sample(&mut self, score: &[i16], effects: i32, warning: i32, music_volume: i32, advance_score: bool) -> i16 {
        let warning_peak = self.warning_peak.follow(warning, 2);
        let warning_duck = (warning_peak / 85).min(76);
        let ordinary_duck = (self.effect_peak.follow(effects, 5) / 280).min(52);
        let target = (174 - warning_duck.max(ordinary_duck)) * music_volume / 100;
        self.level += (target - self.level).clamp(-1, 1);
        let background = i32::from(score[self.position]) * self.level / 256;
        if advance_score {
            self.position += 1;
            if self.position == score.len() {
                self.position = 0;
            }
        }
        let foreground = effects * (256 - warning_duck) / 256 + warning * 300 / 256;
        let sum = foreground + background;
        let knee = 24_000;
        let headroom = i16::MAX as i32 - knee;
        let over = (sum.abs() - knee).max(0);
        let magnitude =
            sum.abs().min(knee) + ((i64::from(over) * i64::from(headroom)) / i64::from(over + headroom)) as i32;
        (sum.signum() * magnitude) as i16
    }
}

const REST_FADE: usize = RATE * 240 / 1000;

struct RestMix {
    music: MusicMix,
    hearth: Fireplace,
    fade: usize,
}

impl RestMix {
    fn new() -> Self {
        Self { music: MusicMix::new(), hearth: Fireplace::new(), fade: 0 }
    }

    fn sample(&mut self, score: &[i16], effects: (i32, i32), volume: i32, resting: bool) -> i16 {
        if resting {
            self.fade = (self.fade + 1).min(REST_FADE);
        } else {
            self.fade = self.fade.saturating_sub(1);
        }
        if self.fade == 0 {
            return self.music.sample(score, effects.0, effects.1, volume, true);
        }
        let progress = self.fade as f32 / REST_FADE as f32;
        let hearth_gain = progress * progress * (3.0 - 2.0 * progress);
        let game_gain = 1.0 - hearth_gain;
        let hearth = (self.hearth.sample() as f32 * hearth_gain) as i32;
        let foreground = (effects.0 as f32 * game_gain) as i32 + hearth;
        let warning = (effects.1 as f32 * game_gain) as i32;
        let volume = (volume as f32 * game_gain).round() as i32;
        self.music.sample(score, foreground, warning, volume, self.fade < REST_FADE)
    }
}

#[derive(Default)]
struct Voices {
    active: Vec<(&'static [i16], usize, bool)>,
}

impl Voices {
    fn push(&mut self, sound: Sound) {
        self.active.push((samples(sound), 0, sound.is_priority_cue()));
    }

    fn sample(&mut self) -> (i32, i32) {
        let mut effects = 0;
        let mut warning = 0;
        self.active.retain_mut(|(clip, cursor, priority)| {
            let sample = i32::from(clip[*cursor]);
            if *priority {
                warning += sample;
            } else {
                effects += sample;
            }
            *cursor += 1;
            *cursor < clip.len()
        });
        (effects, warning)
    }
}

/// Mix timeline events in time order using the same cue balance as live playback.
pub fn render_timeline(
    length: usize,
    music_track: Track,
    events: impl IntoIterator<Item = (usize, Sound)>,
) -> Vec<i16> {
    let score = music::samples(music_track);
    let mut mixer = MusicMix::new();
    let mut voices = Voices::default();
    let mut events = events.into_iter().peekable();
    let fade = RATE / 55;
    (0..length)
        .map(|index| {
            while let Some((_, sound)) = events.next_if(|(at, _)| *at <= index) {
                voices.push(sound);
            }
            let (effects, warning) = voices.sample();
            let volume = ((length - index - 1).min(fade) * 100 / fade) as i32;
            mixer.sample(score, effects, warning, volume, true)
        })
        .collect()
}

/// Render the rest interaction through the live mixer, with times in audio samples.
#[cfg(test)]
pub fn render_rest_preview(
    track: Track,
    length: usize,
    sit_at: usize,
    stand_at: usize,
    events: impl IntoIterator<Item = (usize, Sound)>,
) -> Vec<i16> {
    let score = music::samples(track);
    let mut mix = RestMix::new();
    let mut voices = Voices::default();
    let mut events = events.into_iter().peekable();
    let fade = RATE / 5;
    (0..length)
        .map(|index| {
            while let Some((_, sound)) = events.next_if(|(at, _)| *at <= index) {
                voices.push(sound);
            }
            let resting = (sit_at..stand_at).contains(&index);
            let sample = mix.sample(score, voices.sample(), 100, resting);
            let tail = (length - index - 1).min(fade) as i32;
            (i32::from(sample) * tail / fade as i32) as i16
        })
        .collect()
}

static DROPPED_EFFECTS: AtomicU32 = AtomicU32::new(0);

pub fn play(sounds: impl IntoIterator<Item = Sound>) {
    use std::sync::{
        mpsc::{sync_channel, SyncSender, TrySendError},
        Mutex,
    };
    static OUTPUT: Mutex<Option<SyncSender<Sound>>> = Mutex::new(None);
    let Ok(mut output) = OUTPUT.lock() else {
        return;
    };
    let open = || {
        let (sender, receiver) = sync_channel(64);
        std::thread::spawn(move || playback(receiver));
        sender
    };
    let sender = output.get_or_insert_with(open);
    for sound in sounds {
        match sender.try_send(sound) {
            Ok(()) => {}
            Err(TrySendError::Full(_)) => {
                DROPPED_EFFECTS.fetch_add(1, Ordering::Relaxed);
            }
            Err(TrySendError::Disconnected(sound)) => {
                audio_status("Audio worker stopped. Restarting output.");
                *sender = open();
                if sender.try_send(sound).is_err() {
                    DROPPED_EFFECTS.fetch_add(1, Ordering::Relaxed);
                }
            }
        }
    }
}

fn audio_status(message: &str) {
    eprintln!("Audio: {message}");
    if let Ok(profile) = crate::checkpoint::Checkpoint::path() {
        let _ = crate::file_store::write(&profile.with_file_name("audio-status.txt"), message.as_bytes());
    }
}

const FRAMES: usize = 384;
const BLOCKS: usize = 4;
fn playback(receiver: std::sync::mpsc::Receiver<Sound>) {
    use std::{
        sync::mpsc::RecvTimeoutError,
        time::{Duration, Instant},
    };
    for sound in [
        Sound::Click,
        Sound::Lash,
        Sound::Pulse,
        Sound::Mechanism,
        Sound::Quench,
        Sound::HearthStoneDoor,
        Sound::RivetShot,
        Sound::RivetRack,
        Sound::RepeatShot,
        Sound::Aardvark(false),
        Sound::Aardvark(true),
        Sound::Burrow,
        Sound::RegentWindup,
    ] {
        samples(sound);
    }
    for cue in AntSound::ALL {
        for voice in AntVoice::ALL {
            samples(Sound::Ant(cue, voice));
        }
    }
    let scores = Track::ALL.map(music::samples);
    let mut previous = String::new();
    loop {
        let result = AudioDevice::open().and_then(|mut output| {
            audio_status("Default audio output active.");
            previous.clear();
            stream(&receiver, &scores, &mut output)
        });
        let Err(failure) = result else {
            return;
        };
        let message = format!("{failure}. Retrying the default output.");
        if message != previous {
            audio_status(&message);
            previous = message;
        }
        // Avoid playing old combat effects after getting a device back.
        let retry = Instant::now() + Duration::from_secs(1);
        while let Some(remaining) = retry.checked_duration_since(Instant::now()) {
            match receiver.recv_timeout(remaining) {
                Ok(_) => {
                    DROPPED_EFFECTS.fetch_add(1, Ordering::Relaxed);
                }
                Err(RecvTimeoutError::Timeout) => break,
                Err(RecvTimeoutError::Disconnected) => return,
            }
        }
    }
}

fn stream(
    receiver: &std::sync::mpsc::Receiver<Sound>,
    scores: &[&[i16]; Track::ALL.len()],
    output: &mut AudioDevice,
) -> io::Result<()> {
    use std::{
        sync::mpsc::TryRecvError,
        time::{Duration, Instant},
    };
    let mut voices = Voices::default();
    let mut queued = [false; BLOCKS];
    let mut index = 0;
    let mut music_track = Track::Burrow;
    let mut mix = RestMix::new();
    let mut master_gain = 256;
    let mut last_status = Instant::now() - Duration::from_secs(5);
    loop {
        if queued[index] {
            output.wait(index)?;
        }
        for _ in 0..32 {
            match receiver.try_recv() {
                Ok(sound) => voices.push(sound),
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => return Ok(()),
            }
        }
        let requested = Track::ALL[usize::from(LEVEL_SCORE.load(Ordering::Relaxed))];
        if requested != music_track && mix.music.level == 0 {
            music_track = requested;
            mix.music.position = 0;
        }
        let enabled = MUSIC_ENABLED.load(Ordering::Relaxed) && requested == music_track;
        let score = scores[music_track as usize];
        let volume = if enabled { i32::from(MUSIC_VOLUME.load(Ordering::Relaxed)) } else { 0 };
        let resting = RESTING.load(Ordering::Relaxed);
        let master_target = i32::from(MASTER_VOLUME.load(Ordering::Relaxed)) * 256 / 100;
        // The driver has returned this buffer (or it has never been queued).
        for sample in output.block(index) {
            master_gain += (master_target - master_gain).clamp(-1, 1);
            *sample = (i32::from(mix.sample(score, voices.sample(), volume, resting)) * master_gain / 256) as i16;
        }
        output.queue(index)?;
        queued[index] = true;
        index = (index + 1) % BLOCKS;
        if last_status.elapsed() >= Duration::from_secs(5) {
            let dropped = DROPPED_EFFECTS.swap(0, Ordering::Relaxed);
            if dropped > 0 {
                audio_status(&format!("Output active. Skipped {dropped} stale or excess sound effects."));
            }
            last_status = Instant::now();
        }
    }
}

pub fn check_device() -> io::Result<()> {
    let mut output = AudioDevice::open()?;
    output.queue(0)?;
    output.wait(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rest_capture_keeps_the_stone_door_cue_before_sitting() {
        let cue = Sound::HearthStoneDoor;
        let clip = samples(cue);
        let peak = clip.iter().map(|&sample| i32::from(sample).abs()).max().unwrap();
        assert!((900..6500).contains(&peak), "stone door peak: {peak}");
        assert!(!cue.is_priority_cue());
        let duration = RATE * 4;
        let with_cue = render_rest_preview(Track::Burrow, duration, RATE * 2, RATE * 3, [(RATE / 2, cue)]);
        let without_cue = render_rest_preview(Track::Burrow, duration, RATE * 2, RATE * 3, []);
        assert_eq!(&with_cue[..RATE / 2], &without_cue[..RATE / 2]);
        assert_ne!(&with_cue[RATE / 2..RATE * 2], &without_cue[RATE / 2..RATE * 2]);
    }

    #[test]
    fn loud_overlaps_have_headroom_without_flat_clipping() {
        let mut mixer = MusicMix::new();
        let sample = |mixer: &mut MusicMix, effect| mixer.sample(&[0], effect, 0, 0, true);
        assert_eq!(sample(&mut mixer, 18_000), 18_000);
        let loud = sample(&mut mixer, 42_000);
        let louder = sample(&mut mixer, 64_000);
        assert!(24_000 < loud && loud < louder && louder < i16::MAX);
        assert_eq!(sample(&mut mixer, -64_000), -louder);
    }

    #[test]
    fn warning_dips_music_and_recovers_after_the_cue() {
        let score = &[12_000];
        let mut mixer = MusicMix::new();
        for _ in 0..400 {
            mixer.sample(score, 0, 0, 100, true);
        }
        let quiet = mixer.level;
        for i in 0..500 {
            mixer.sample(score, 18_000, if i % 2 == 0 { 9000 } else { -9000 }, 100, true);
        }
        assert!(mixer.level < quiet - 65);
        for _ in 0..RATE / 2 {
            mixer.sample(score, 0, 0, 100, true);
        }
        assert_eq!(mixer.level, quiet);
    }

    #[test]
    fn sitting_holds_the_score_and_clears_combat_audio_until_standing() {
        let score = vec![12_000; RATE];
        let mut mix = RestMix::new();
        let mut ambient_only = RestMix::new();
        for _ in 0..500 {
            mix.sample(&score, (0, 0), 40, false);
        }
        let original_level = mix.music.level;
        for _ in 0..REST_FADE {
            mix.sample(&score, (0, 0), 40, true);
            ambient_only.sample(&score, (0, 0), 0, true);
        }
        let stopped_at = mix.music.position;
        for _ in 0..RATE {
            let sample = mix.sample(&score, (13_000, 8500), 40, true);
            assert_eq!(sample, ambient_only.sample(&score, (0, 0), 0, true));
        }
        assert_eq!(mix.music.level, 0);
        assert_eq!(mix.music.position, stopped_at);

        mix.sample(&score, (0, 0), 40, false);
        assert_eq!(mix.music.position, stopped_at + 1);
        for _ in 0..REST_FADE {
            mix.sample(&score, (0, 0), 40, false);
        }
        assert_eq!(mix.fade, 0);
        assert_eq!(mix.music.level, original_level);

        for _ in 0..REST_FADE {
            mix.sample(&score, (0, 0), 0, true);
        }
        for _ in 0..REST_FADE {
            mix.sample(&score, (0, 0), 0, false);
        }
        assert_eq!(mix.sample(&score, (0, 0), 0, false), 0);
    }

    #[test]
    fn fireplace_has_a_quiet_bed_with_distinct_nonclipping_cracks() {
        let mut fire = Fireplace::new();
        let mut peak = 0;
        let mut power = 0_i64;
        for _ in 0..RATE * 12 {
            let sample = fire.sample();
            peak = peak.max(sample.abs());
            power += i64::from(sample) * i64::from(sample);
        }
        let rms = (power as f64 / (RATE * 12) as f64).sqrt();
        assert!((400.0..2000.0).contains(&rms), "fire RMS: {rms:.0}");
        assert!(f64::from(peak) > rms * 6.0 && peak < 24_000, "fire peak: {peak}");
    }
}
