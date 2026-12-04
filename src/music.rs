use crate::audio::RATE;
use std::f32::consts::TAU;
use std::sync::OnceLock;

const BPM:usize=132;
const STEPS:usize=16;
const BARS:usize=8;
const STEP_SAMPLES:usize=RATE*60/(BPM*4);
const LOOP_SAMPLES:usize=STEP_SAMPLES*STEPS*BARS;

#[derive(Clone,Copy)]
enum Voice { Kick, Snare, Hat, Bass(u8), Lead(u8), Iron, Drone(u8) }

#[derive(Clone,Copy,PartialEq,Eq)]
pub enum Track { Burrow, Foundry, Roots, Relay, Vault, Spillway, Survey }

impl Track {
    pub const ALL: [Self; 7] = [Self::Burrow, Self::Foundry, Self::Roots, Self::Relay, Self::Vault, Self::Spillway, Self::Survey];
}

fn note_hz(note:u8)->f32 { 440.0*2.0_f32.powf((f32::from(note)-69.0)/12.0) }

fn add(track:&mut [f32],start:usize,seconds:f32,volume:f32,voice:Voice) {
    let length=(seconds*RATE as f32) as usize;
    let mut random=0x9e37_79b9 ^ start as u32;
    let mut smooth=0.0;
    let mut last_noise=0.0;
    let pitch=match voice { Voice::Bass(note)|Voice::Lead(note)|Voice::Drone(note)=>note_hz(note),_=>0.0 };
    for i in 0..length {
        let t=i as f32/RATE as f32;
        random=random.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let noise=(random>>16) as f32/32768.0-1.0;
        smooth+=(noise-smooth)*0.18;
        let high=(noise-last_noise)*0.5;
        last_noise=noise;
        let phase=t*pitch*TAU;
        let sample=match voice {
            Voice::Kick=>{
                let phase=TAU*(47.0*t+2.55*(1.0-(-36.0*t).exp()));
                phase.sin()*(-17.0*t).exp()+0.16*high*(-250.0*t).exp()
            }
            Voice::Snare=>{
                let body=(TAU*171.0*t).sin()*(-41.0*t).exp();
                (0.25*body+0.9*(noise-smooth*0.75)*(-24.0*t).exp())
                    *(1.0+0.14*(t*TAU*69.0).sin())
            }
            Voice::Hat=>(high+0.19*(TAU*t*4130.0).sin())*(-44.0*t).exp(),
            Voice::Bass(_)=>{
                let grit=(phase*2.0).sin()*0.22+(phase*3.0).sin()*0.08;
                (0.84*phase.sin()+grit*(-8.0*t).exp())*(-4.5*t).exp()
            }
            Voice::Lead(_)=>{
                let pluck=(phase+0.84*(phase*2.0).sin()*(-13.0*t).exp()).sin();
                (pluck*0.80+0.20*(phase*2.006).sin())*(-8.5*t).exp()
            }
            Voice::Iron=>{
                let ring=(t*TAU*382.0).sin()*0.43+(t*TAU*647.0).sin()*0.23
                    +(t*TAU*1052.0).sin()*0.13;
                ring*(-14.0*t).exp()+high*0.26*(-64.0*t).exp()
            }
            Voice::Drone(_)=>{
                let envelope=(t*5.0).min(1.0)*((seconds-t)*3.0).clamp(0.0,1.0);
                (phase.sin()*0.56+(phase*1.004).sin()*0.26+(phase*2.0).sin()*0.18)*envelope
            }
        };
        let attack=(t*750.0).min(1.0);
        let release=((seconds-t)*135.0).clamp(0.0,1.0);
        track[(start+i)%track.len()]+=sample*volume*attack*release;
    }
}

pub fn samples(track:Track)->&'static [i16] {
    match track {
        Track::Foundry=>return foundry(),
        Track::Roots=>return roots(),
        Track::Relay=>return relay(),
        Track::Vault=>return vault(),
        Track::Spillway=>return spillway(),
        Track::Survey=>return survey(),
        Track::Burrow=>{},
    }
    static LOOP:OnceLock<Vec<i16>>=OnceLock::new();
    LOOP.get_or_init(|| {
        let mut track=vec![0.0;LOOP_SAMPLES];
        let roots=[38,38,34,36,38,38,34,33];
        for (bar,root) in roots.into_iter().enumerate() {
            let at=|step| (bar*STEPS+step)*STEP_SAMPLES;
            let kicks=if bar%2==0 {[0,6,8,11]} else {[0,3,8,14]};
            for step in kicks { add(&mut track,at(step),0.19,0.085,Voice::Kick); }
            for step in [4,12] { add(&mut track,at(step),0.15,0.060,Voice::Snare); }
            for step in (0..STEPS).step_by(2) {
                let open=step%4==2;
                add(&mut track,at(step),if open {0.09} else {0.044},if open {0.030} else {0.017},Voice::Hat);
            }
            for (step,interval,duration) in [(0,0,0.19),(3,0,0.095),(6,7,0.17),(9,0,0.19),(12,12,0.10),(14,7,0.17)] {
                add(&mut track,at(step),duration,0.076,Voice::Bass(root+interval));
            }
            let hook=match bar%4 {
                0=>[(2,62),(5,65),(10,67),(13,65)],
                1=>[(2,62),(7,60),(11,57),(15,60)],
                2=>[(2,62),(5,65),(10,70),(13,67)],
                _=>[(2,60),(7,57),(11,if bar==7 {61} else {65}),(15,62)],
            };
            for (step,note) in hook {
                let start=at(step);
                add(&mut track,start,0.24,0.044,Voice::Lead(note));
                add(&mut track,start+STEP_SAMPLES*3,0.20,0.012,Voice::Lead(note));
            }
            if bar%4==3 {
                for step in [13,15] { add(&mut track,at(step),0.080,0.022,Voice::Snare); }
            }
        }
        track.into_iter().map(|sample|(sample*30_000.0) as i16).collect()
    })
}

fn foundry()->&'static [i16] {
    static LOOP:OnceLock<Vec<i16>>=OnceLock::new();
    LOOP.get_or_init(|| {
        const STEP:usize=RATE*60/(114*4);
        let mut track=vec![0.0;STEP*STEPS*BARS];
        let roots=[33,33,36,31,33,33,36,34];
        for (bar,root) in roots.into_iter().enumerate() {
            let at=|step| (bar*STEPS+step)*STEP;
            add(&mut track,at(0),1.90,0.058,Voice::Drone(root));
            for step in [0,5,10] { add(&mut track,at(step),0.23,0.081,Voice::Kick); }
            for step in [6,14] { add(&mut track,at(step),0.22,0.046,Voice::Iron); }
            for step in [2,8,11,15] { add(&mut track,at(step),0.055,0.016,Voice::Hat); }
            for (step,interval,duration) in [(0,0,0.26),(3,0,0.14),(7,7,0.20),(11,12,0.19)] {
                add(&mut track,at(step),duration,0.076,Voice::Bass(root+interval));
            }
            let phrase=if bar%2==0 {[(3,57),(9,64),(15,60)]} else {[(1,60),(7,58),(12,57)]};
            for (step,note) in phrase {
                let begin=at(step);
                add(&mut track,begin,0.31,0.056,Voice::Lead(note));
                add(&mut track,begin+STEP*3,0.22,0.016,Voice::Lead(note));
            }
            if bar%4==3 { add(&mut track,at(15),0.35,0.036,Voice::Iron); }
        }
        track.into_iter().map(|sample|(sample*30_000.0) as i16).collect()
    })
}

fn roots()->&'static [i16] {
    static LOOP:OnceLock<Vec<i16>>=OnceLock::new();
    LOOP.get_or_init(|| {
        const STEP:usize=RATE*60/(92*4);
        let mut track=vec![0.0;STEP*STEPS*BARS];
        for (bar,root) in [36,36,39,34,36,41,39,35].into_iter().enumerate() {
            let at=|step| (bar*STEPS+step)*STEP;
            add(&mut track,at(0),3.12,0.071,Voice::Drone(root));
            add(&mut track,at(1),2.10,0.036,Voice::Drone(root+7));
            add(&mut track,at(0),0.29,0.064,Voice::Kick);
            add(&mut track,at(9),0.21,0.036,Voice::Kick);
            for step in [4,10,14] { add(&mut track,at(step),0.095,0.016,Voice::Hat); }
            let notes=if bar%2==0 {[72,67,69]} else {[70,65,67]};
            for (step,note) in [2,7,13].into_iter().zip(notes) {
                let start=at(step);
                add(&mut track,start,0.41,0.036,Voice::Lead(note));
                add(&mut track,start+STEP*3,0.42,0.015,Voice::Lead(note));
            }
        }
        track.into_iter().map(|sample|(sample*30_000.0) as i16).collect()
    })
}

fn relay()->&'static [i16] {
    static LOOP:OnceLock<Vec<i16>>=OnceLock::new();
    LOOP.get_or_init(|| {
        const STEP:usize=RATE*60/(126*4);
        let mut track=vec![0.0;STEP*STEPS*BARS];
        for (bar,root) in [38,38,34,41,38,38,34,36].into_iter().enumerate() {
            let at=|step| (bar*STEPS+step)*STEP;
            add(&mut track,at(0),1.85,0.055,Voice::Drone(root));
            for step in [0,7,10] { add(&mut track,at(step),0.19,0.075,Voice::Kick); }
            for step in [4,12] { add(&mut track,at(step),0.15,0.038,Voice::Snare); }
            for step in [2,6,9,14] { add(&mut track,at(step),0.09,0.022,Voice::Iron); }
            for (step,interval) in [(0,0),(3,7),(6,12),(8,0),(11,3),(14,7)] {
                add(&mut track,at(step),0.16,0.055,Voice::Bass(root+interval));
            }
            let phrase=if bar%2==0 {[69,72,65,67]} else {[69,74,72,62]};
            for (step,note) in [1,5,9,13].into_iter().zip(phrase) {
                add(&mut track,at(step),0.28,0.043,Voice::Lead(note));
                add(&mut track,at(step)+STEP*2,0.24,0.014,Voice::Lead(note));
            }
        }
        track.into_iter().map(|sample|(sample*30_000.0) as i16).collect()
    })
}

fn vault() -> &'static [i16] {
    static LOOP: OnceLock<Vec<i16>> = OnceLock::new();
    LOOP.get_or_init(|| {
        const STEP: usize = RATE*60/(118*4);
        let mut track = vec![0.0; STEP*STEPS*BARS];
        for (bar, root) in [36,36,37,34,36,39,37,35].into_iter().enumerate() {
            let at = |step| (bar*STEPS + step)*STEP;
            add(&mut track, at(0), 1.85, 0.06, Voice::Drone(root));
            for step in [0,5,8,11] { add(&mut track, at(step), 0.18, 0.073, Voice::Kick); }
            for step in [4,12] { add(&mut track, at(step), 0.14, 0.032, Voice::Snare); }
            for (step,interval) in [(0,0),(3,12),(6,7),(8,0),(10,1),(14,7)] {
                add(&mut track, at(step), 0.22, 0.052, Voice::Bass(root+interval));
            }
            for (step,interval) in [(2,24),(7,31),(13,25)] {
                add(&mut track, at(step), 0.34, 0.042, Voice::Lead(root+interval));
                add(&mut track, at(step)+STEP*2, 0.29, 0.014, Voice::Lead(root+interval));
            }
        }
        track.into_iter().map(|sample|(sample*30_000.0) as i16).collect()
    })
}

fn spillway() -> &'static [i16] {
    static LOOP: OnceLock<Vec<i16>> = OnceLock::new();
    LOOP.get_or_init(|| {
        const STEP: usize = RATE*60/(136*4);
        let mut track=vec![0.0;STEP*STEPS*BARS];
        for (bar,root) in [35,35,38,33,35,40,38,30].into_iter().enumerate() {
            let at=|step| (bar*STEPS+step)*STEP;
            add(&mut track,at(0),1.65,0.077,Voice::Drone(root));
            for step in [0,6,8,11,14] {add(&mut track,at(step),0.16,0.081,Voice::Kick);}
            for step in [4,12] {add(&mut track,at(step),0.18,0.045,Voice::Snare);}
            for step in [3,7,11,15] {add(&mut track,at(step),0.16,0.035,Voice::Iron);}
            for (step,interval) in [(0,0),(2,0),(5,7),(8,0),(10,12),(13,3)] {
                add(&mut track,at(step),0.18,0.062,Voice::Bass(root+interval));
            }
            for (step,interval) in [(1,24),(5,27),(9,31),(14,30)] {
                add(&mut track,at(step),0.30,0.041,Voice::Lead(root+interval));
            }
        }
        track.into_iter().map(|sample|(sample*30_000.0) as i16).collect()
    })
}

fn survey() -> &'static [i16] {
    static LOOP: OnceLock<Vec<i16>> = OnceLock::new();
    LOOP.get_or_init(|| {
        const STEP: usize = RATE*60/(84*4);
        let mut track=vec![0.0;STEP*STEPS*BARS];
        for (bar,root) in [43,43,47,45,43,40,47,42].into_iter().enumerate() {
            let at=|step| (bar*STEPS+step)*STEP;
            add(&mut track,at(0),3.12,0.055,Voice::Drone(root));
            add(&mut track,at(2),2.3,0.031,Voice::Drone(root+12));
            add(&mut track,at(0),0.24,0.044,Voice::Kick);
            for (step,interval) in [(2,19),(6,23),(11,28)] {
                let start=at(step);
                add(&mut track,start,0.63,0.037,Voice::Lead(root+interval));
                add(&mut track,start+STEP*2,0.48,0.011,Voice::Lead(root+interval));
            }
        }
        track.into_iter().map(|sample|(sample*30_000.0) as i16).collect()
    })
}
