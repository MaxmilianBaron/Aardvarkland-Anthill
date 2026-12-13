use super::*;
use enemy_ai::{ATTACK_TIME_FACTOR, REGENT_LUNGE_WINDUP, REGENT_VOLLEY_WINDUP};
use std::f32::consts::FRAC_PI_2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Pose {
    Idle(usize),
    Walk(usize),
    Windup,
    Release,
    Recover,
    Hurt(usize),
    Fall(usize),
}

fn pose(ant: &Ant, time: f32) -> Pose {
    if ant.hp == 0 {
        return Pose::Fall(((ant.fall / 0.085) as usize).min(5));
    }
    if ant.windup > 0.0 {
        return Pose::Windup;
    }
    if ant.charge > 0.0 || (ant.is_spitter() && ant.recovery > 1.17 * ATTACK_TIME_FACTOR) {
        return Pose::Release;
    }
    if ant.flinch > 0.0 {
        return Pose::Hurt(usize::from(ant.flinch < 0.074));
    }
    if ant.recovery > 0.66 * ATTACK_TIME_FACTOR {
        return Pose::Recover;
    }
    if ant.moving {
        return Pose::Walk((ant.step / (FRAC_PI_2 * 0.5)) as usize % 8);
    }
    Pose::Idle(((time * 2.7 + ant.pos.x * 0.63 + ant.pos.y * 0.41) as usize) % 2)
}

pub struct SpritePose {
    pub pixels: &'static [u8],
    pub tile: usize,
    pub height: f32,
    pub below_ground: f32,
    pub cutoff: u8,
    leg_lift: i32,
    recoil: i32,
    facing: usize,
}

impl SpritePose {
    pub fn new(ant: &Ant, facing: usize, time: f32) -> Self {
        if ant.emergence > 0.0 {
            let progress = (1.0 - ant.emergence / enemy_ai::BURROW_CLIMB_TIME).clamp(0.0, 1.0);
            let tile = ((progress * 4.0) as usize).min(3);
            let pixels = if !ant.is_worker() {
                include_bytes!("../assets/burrow-guard.bgra")
            } else {
                include_bytes!("../assets/burrow-worker.bgra")
            };
            let below_ground = 0.55 * (1.0 - progress).powi(2);
            if ant.is_spitter() {
                return Self {
                    pixels: ant_models::ATLAS,
                    tile: 10,
                    height: 1.0,
                    below_ground,
                    cutoff: ant_models::SOLID_ALPHA,
                    leg_lift: [6, 10, 5, 0][tile],
                    recoil: 0,
                    facing: 0,
                };
            }
            return Self {
                pixels,
                tile,
                height: 1.0,
                below_ground,
                cutoff: ant_models::SOLID_ALPHA,
                leg_lift: 0,
                recoil: 0,
                facing: 0,
            };
        }
        let pose = pose(ant, time);
        if ant.is_regent() {
            const BASE: &[u8; 288 * 264 * 4 * 4] = include_bytes!("../assets/flood-regent.bgra");
            const MOTION: &[u8; 288 * 264 * 4 * 9] = include_bytes!("../assets/flood-regent-motion.bgra");
            const FALL: &[u8; 288 * 264 * 4 * 3] = include_bytes!("../assets/flood-regent-fall.bgra");
            let (pixels, tile) = match pose {
                Pose::Fall(_) => (FALL.as_slice(), if ant.fall < 0.24 { 1 } else { 2 }),
                Pose::Windup => {
                    let duration = if ant.spit_target.is_some() { REGENT_VOLLEY_WINDUP } else { REGENT_LUNGE_WINDUP };
                    if ant.windup > duration * 0.68 {
                        (MOTION.as_slice(), 3)
                    } else {
                        (BASE.as_slice(), 2)
                    }
                }
                Pose::Release => (MOTION.as_slice(), 4),
                _ if ant.recovery > 0.0 && ant.attack_cooldown() > 1.90 * ATTACK_TIME_FACTOR => (MOTION.as_slice(), 4),
                _ if ant.recovery > 0.42 * ATTACK_TIME_FACTOR => (MOTION.as_slice(), 5),
                Pose::Hurt(_) => (FALL.as_slice(), 0),
                Pose::Walk(n) => {
                    let step = [0, 0, 1, 1, 2, 2, 1, 1][n];
                    (MOTION.as_slice(), step + if facing == 0 { 6 } else { 0 })
                }
                _ => (BASE.as_slice(), usize::from(facing != 0)),
            };
            return Self {
                pixels,
                tile,
                height: 1.04,
                below_ground: 0.0,
                cutoff: ant_models::SOLID_ALPHA,
                leg_lift: 0,
                recoil: 0,
                facing,
            };
        }
        let species = ant.species();
        let landed = matches!(pose, Pose::Fall(3..=5));
        let release = pose == Pose::Release;
        let reaction = if facing != 3 {
            if ant.hp == 0 && !ant.shattered && ant.fall < 0.255 {
                if facing == 0 && ant.has_shell() {
                    Some((ant_models::WARDEN_REACTIONS, if ant.fall < 0.115 { 2 } else { 3 }))
                } else if facing == 0 {
                    Some((ant_models::HIT_REACTIONS[species], 1))
                } else {
                    Some((ant_models::HIT_REACTIONS[species], if ant.fall < 0.115 { 2 } else { 3 }))
                }
            } else if ant.hp > 0 && ant.hit_visual > 0.074 {
                if facing == 0 {
                    let atlas =
                        if ant.has_shell() { ant_models::WARDEN_REACTIONS } else { ant_models::HIT_REACTIONS[species] };
                    Some((atlas, usize::from(ant.rivet_flinch)))
                } else if ant.rivet_flinch {
                    Some((ant_models::HIT_REACTIONS[species], 2))
                } else {
                    None
                }
            } else {
                None
            }
        } else {
            None
        };
        let side_attack = release && facing != 0 && facing != 3 && species < 3;
        let mid_recovery = if ant.has_shell() {
            1.10
        } else if ant.is_spitter() {
            0.90
        } else {
            0.745
        };
        let transition = if facing != 3 {
            match pose {
                Pose::Windup if ant.windup <= 0.38 * ATTACK_TIME_FACTOR => Some(0),
                Pose::Recover if ant.recovery > mid_recovery * ATTACK_TIME_FACTOR => Some(2),
                _ => None,
            }
        } else {
            None
        };
        let (pixels, tile) = if let Some((atlas, tile)) = reaction {
            (atlas.as_slice(), tile)
        } else if ant.hp > 0 && ant.hit_visual > 0.074 && facing != 0 {
            (ant_models::ATLAS.as_slice(), species * 5 + facing)
        } else if let Some(tile) = transition {
            let atlas = if ant.is_spitter() {
                &ant_models::SPITTER_TRANSITIONS
            } else {
                ant_models::MELEE_TRANSITIONS[if ant.has_shell() { 2 } else { species }]
            };
            (atlas.as_slice(), tile + usize::from(facing != 0))
        } else if landed {
            (ant_models::CORPSES.as_slice(), species)
        } else if side_attack {
            (ant_models::SIDE_ATTACK.as_slice(), species)
        } else {
            let frame = if release && facing == 0 { 4 } else { facing };
            (ant_models::ATLAS.as_slice(), species * 5 + frame)
        };
        let cutoff = ant_models::SOLID_ALPHA;
        let height = if reaction.is_some() && ant.hp > 0 {
            1.0
        } else if ant.hp == 0 && !ant.shattered {
            let duration = [0.35, 0.39, 0.37, 0.43][species];
            1.0 - 0.60 * (ant.fall / duration).clamp(0.0, 1.0)
        } else {
            match pose {
                Pose::Fall(n) => [0.84, 0.70, 0.57, 0.49, 0.44, 0.40][n],
                Pose::Idle(1) => 1.024,
                Pose::Walk(n) => [0.985, 1.0, 1.015, 1.0, 0.985, 1.0, 1.015, 1.0][n],
                Pose::Windup => 0.90,
                Pose::Release if ant.is_spitter() && ant.recovery <= 1.23 * ATTACK_TIME_FACTOR => 1.025,
                Pose::Release if !ant.is_spitter() && ant.charge < 0.10 * ATTACK_TIME_FACTOR => 1.025,
                Pose::Release => 1.055,
                Pose::Recover => 0.955,
                Pose::Hurt(n) => [0.93, 0.98][n],
                _ => 1.0,
            }
        };
        let leg_lift = match pose {
            Pose::Walk(n) => [12, 9, 5, -4, -12, -9, -5, 4][n],
            _ => 0,
        };
        let recoil = if ant.hp > 0 && ant.hit_visual > 0.074 && facing != 0 {
            if ant.rivet_flinch {
                12
            } else {
                5
            }
        } else {
            match pose {
                Pose::Windup => {
                    if ant.has_shell() {
                        -10
                    } else {
                        -5
                    }
                }
                Pose::Release if facing <= 1 => {
                    if ant.is_spitter() {
                        1
                    } else {
                        -11
                    }
                }
                Pose::Recover => 6,
                Pose::Hurt(n) => [13, 5][n],
                Pose::Fall(0) => 9,
                Pose::Release if facing >= 2 => -7,
                _ => 0,
            }
        };
        Self { pixels, tile, height, below_ground: 0.0, cutoff, leg_lift, recoil, facing }
    }

    pub fn sample(&self, x: usize, y: usize) -> usize {
        if self.leg_lift == 0 && self.recoil == 0 {
            return ((self.tile * 264 + y) * 288 + x) * 4;
        }
        let x = x as i32;
        let y = y as i32;
        // Alternate the legs below the thorax in groups. The upper shell keeps its shape.
        let front = self.facing == 0 || self.facing == 3;
        let lane = if front { y + if x >= 144 { 64 } else { 0 } } else { x };
        let weight = ((lane % 128) - 64).abs() - 32;
        let outer = if front { (x - 144).abs().min(115) } else { 115 };
        let gait = self.leg_lift * weight * (y - 135).clamp(0, 83) * outer / (32 * 83 * 115);
        let bend = self.recoil * (214 - y).max(0) / 214;
        let sx = (x + bend).clamp(0, 287) as usize;
        let leg_shift = if front { 0 } else { gait * ((y - 119).clamp(0, 100)) / 122 };
        let sx = (sx as i32 + leg_shift).clamp(0, 287) as usize;
        let sy = (y + gait).clamp(0, 263) as usize;
        ((self.tile * 264 + sy) * 288 + sx) * 4
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::enemy_ai::AntKind;

    #[test]
    fn locomotion_reaction_and_corpse_have_distinct_phases() {
        let mut ant = Ant::new(point(0.0, 0.0), AntKind::Worker);
        assert_eq!([pose(&ant, 0.0), pose(&ant, 0.4)], [Pose::Idle(0), Pose::Idle(1)]);
        ant.moving = true;
        for i in 0..8 {
            ant.step = (i as f32 + 0.5) * FRAC_PI_2 * 0.5;
            assert_eq!(pose(&ant, 0.0), Pose::Walk(i));
        }
        ant.flinch = crate::combat::FLINCH_TIME;
        assert_eq!(pose(&ant, 0.0), Pose::Hurt(0));
        ant.charge = 0.15;
        assert_eq!(pose(&ant, 0.0), Pose::Release);
        ant.hp = 0;
        for i in 0..6 {
            ant.fall = (i as f32 + 0.5) * 0.085;
            assert_eq!(pose(&ant, 0.0), Pose::Fall(i));
        }
        ant.fall = 0.65;
        assert_eq!(pose(&ant, 0.0), Pose::Fall(5));
    }
}
