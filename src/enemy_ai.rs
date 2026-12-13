mod encounters;
mod tactics;
#[cfg(test)]
mod tests;
use tactics::{blocks_volley, spit_aim};

use super::audio::{AntSound, AntVoice, Sound};
use super::combat::{death_slime, Acid, PLAYER_HURT_TIME, PORTRAIT_HURT_TIME, REGENT_ACID_DAMAGE};
#[cfg(test)]
use super::maps::Activation;
use super::world::{
    body_blocks, distance, point, route, solid, visible, walk_blocked, Map, Point, TileSet, PLAYER_RADIUS,
};
use super::Game;
use std::collections::VecDeque;

pub(super) const fn tougher(hp: u16) -> u16 {
    (hp * 5 + 2) / 4
}
pub(super) const WORKER_HP: u16 = tougher(32);
pub(super) const GUARD_HP: u16 = tougher(60);
pub(super) const WORKER_BITE: u8 = 12;
pub(super) const GUARD_BITE: u8 = 20;
pub(super) const ATTACK_TIME_FACTOR: f32 = 0.8;
const SPIT_INTERVAL: f32 = 1.45 * ATTACK_TIME_FACTOR;
const SPIT_RECOVERY: f32 = 2.10 * ATTACK_TIME_FACTOR;
const BITE_RECOVERY: f32 = 1.35 * ATTACK_TIME_FACTOR;
pub(super) const REGENT_VOLLEY_WINDUP: f32 = 1.18 * ATTACK_TIME_FACTOR;
pub(super) const REGENT_LUNGE_WINDUP: f32 = 0.96 * ATTACK_TIME_FACTOR;
const REGENT_VOLLEY_RECOVERY: f32 = 1.72 * ATTACK_TIME_FACTOR;
pub(super) const BURROW_WARNING_TIME: f32 = 0.42;
pub(super) const BURROW_CLIMB_TIME: f32 = 1.24;
pub(super) const EMERGENCE_TIME: f32 = BURROW_WARNING_TIME + BURROW_CLIMB_TIME;
pub(super) const BURROW_INTERVAL: f32 = EMERGENCE_TIME + 0.75;
const WORKER_WALK_SPEED: f32 = 3.40;
const SIGHT_RANGE: f32 = 15.0;
pub(super) const ENCOUNTER_INTERVAL: f32 = 0.46;
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum AntKind {
    Worker,
    Guard,
    Spitter,
    Warden,
    Regent,
}

#[derive(Clone)]
pub(super) struct Ant {
    kind: AntKind,
    pub(super) pos: Point,
    pub(super) hp: u16,
    pub(super) windup: f32,
    pub(super) recovery: f32,
    pub(super) patrol: bool,
    pub(super) active: bool,
    pub(super) dormant: bool,
    pub(super) shattered: bool,
    pub(super) death_slime: bool,
    pub(super) heading: f32,
    pub(super) step: f32,
    pub(super) moving: bool,
    pub(super) emergence: f32,
    pub(super) flinch: f32,
    pub(super) rivet_flinch: bool,
    pub(super) hit_visual: f32,
    pub(super) charge: f32,
    pub(super) fall: f32,
    pub(super) alerted: bool,
    pub(super) spit_target: Option<Point>,
    pub(super) last_seen: Option<Point>,
    pub(super) flank_step: Option<Point>,
    pub(super) combat_position: Option<Point>,
    rethink: f32,
    attack_cd: f32,
    pub(super) repath: f32,
    pub(super) interrupt_cooldown: f32,
}
impl Ant {
    fn tick_timers(&mut self, dt: f32) {
        self.moving = false;
        self.flinch = (self.flinch - dt).max(0.0);
        self.hit_visual = (self.hit_visual - dt).max(0.0);
        self.recovery = (self.recovery - dt).max(0.0);
        self.interrupt_cooldown = (self.interrupt_cooldown - dt).max(0.0);
        self.repath = (self.repath - dt).max(0.0);
        self.rethink = (self.rethink - dt).max(0.0);
        self.attack_cd = (self.attack_cd - dt).max(0.0);
    }

    fn tick_windup(&mut self, dt: f32, map: &Map, core: bool, acid: &mut Vec<Acid>) -> Option<Sound> {
        self.windup -= dt;
        if self.windup > 0.0 {
            return None;
        }
        let Some(target) = self.spit_target.take() else {
            self.charge = if self.has_shell() { 0.36 } else { 0.20 } * ATTACK_TIME_FACTOR;
            return Some(Sound::Ant(AntSound::Snap, self.voice()));
        };
        let shot = |aim| Acid::from_mouth(self.pos, self.heading, aim, map, core);
        if self.is_regent() {
            let range = distance(self.pos, target);
            acid.push(shot(target).with_damage(REGENT_ACID_DAMAGE));
            for offset in [-0.19_f32, 0.19] {
                let angle = self.heading + offset;
                let flank = point(self.pos.x + range * angle.cos(), self.pos.y + range * angle.sin());
                acid.push(shot(flank).with_damage(REGENT_ACID_DAMAGE));
            }
            self.recovery = REGENT_VOLLEY_RECOVERY;
        } else {
            acid.push(shot(target));
            self.recovery = 1.30 * ATTACK_TIME_FACTOR;
        }
        self.attack_cd = SPIT_RECOVERY;
        Some(Sound::Ant(AntSound::Spit, self.voice()))
    }
    fn charge_step(
        &mut self,
        map: &Map,
        player: Point,
        dt: f32,
        core: bool,
        block: &impl Fn(Point, Point) -> bool,
    ) -> Option<(u8, f32, f32)> {
        let mut hit = None;
        let d = distance(player, self.pos);
        let charging = dt.min(self.charge);
        self.charge -= charging;
        let speed = if self.has_shell() { 7.3 } else { 5.7 };
        let travel = (charging * speed / ATTACK_TIME_FACTOR).min((d - 0.46).max(0.0));
        walk_blocked(map, &mut self.pos, self.heading.cos() * travel, self.heading.sin() * travel, core, block);
        let vx = player.x - self.pos.x;
        let vy = player.y - self.pos.y;
        let aligned = vx * self.heading.cos() + vy * self.heading.sin();
        if (0.0..0.83).contains(&aligned)
            && (-vx * self.heading.sin() + vy * self.heading.cos()).abs() < 0.45
            && visible(map, self.pos, player, core)
        {
            let damage = if self.is_regent() {
                42
            } else if self.has_shell() {
                30
            } else if !self.is_worker() {
                GUARD_BITE
            } else {
                WORKER_BITE
            };
            let damage = if self.patrol && !self.is_regent() { (damage / 2).max(1) } else { damage };
            hit = Some((damage, vx, vy));
            self.charge = 0.0;
        }
        if self.charge <= 0.0 {
            self.recovery = (if self.is_regent() {
                1.9
            } else if self.has_shell() {
                1.55
            } else {
                0.83
            }) * ATTACK_TIME_FACTOR;

            self.attack_cd = BITE_RECOVERY;
        }
        hit
    }

    pub(super) fn is_worker(&self) -> bool {
        self.kind == AntKind::Worker
    }
    pub(super) fn is_spitter(&self) -> bool {
        self.kind == AntKind::Spitter
    }
    pub(super) fn is_regent(&self) -> bool {
        self.kind == AntKind::Regent
    }
    pub(super) fn has_shell(&self) -> bool {
        matches!(self.kind, AntKind::Warden | AntKind::Regent)
    }

    pub(super) fn shell_braced(&self) -> bool {
        self.has_shell() && self.hp > 0 && self.windup <= 0.0 && self.charge <= 0.0 && self.recovery <= 0.10
    }
    pub(super) fn new(pos: Point, kind: AntKind) -> Self {
        Self {
            kind,
            pos,
            hp: match kind {
                AntKind::Worker => WORKER_HP,
                AntKind::Guard | AntKind::Spitter => GUARD_HP,
                AntKind::Warden => tougher(90),
                AntKind::Regent => tougher(400),
            },
            windup: 0.0,
            recovery: 0.0,
            patrol: false,
            active: true,
            dormant: false,
            shattered: false,
            death_slime: false,
            heading: 1.75,
            step: 0.0,
            moving: false,
            emergence: 0.0,
            flinch: 0.0,
            rivet_flinch: false,
            hit_visual: 0.0,
            charge: 0.0,
            fall: 0.0,
            alerted: false,
            spit_target: None,
            last_seen: None,
            flank_step: None,
            combat_position: None,
            rethink: 0.0,
            attack_cd: 0.0,
            repath: 0.0,
            interrupt_cooldown: 0.0,
        }
    }
    pub(super) fn remains_family(&self) -> usize {
        if self.is_regent() {
            4
        } else {
            self.species()
        }
    }

    pub(super) fn voice(&self) -> AntVoice {
        AntVoice::ALL[self.remains_family()]
    }

    pub(super) fn species(&self) -> usize {
        match self.kind {
            AntKind::Worker => 0,
            AntKind::Guard => 1,
            AntKind::Spitter => 2,
            AntKind::Warden | AntKind::Regent => 3,
        }
    }
    pub(super) fn radius(&self) -> f32 {
        match self.kind {
            AntKind::Worker => 0.24,
            AntKind::Regent => 0.36,
            _ => 0.30,
        }
    }
    pub(super) fn attack_cooldown(&self) -> f32 {
        self.attack_cd
    }
}

impl Game {
    pub(super) fn hear_player(&mut self, map: &Map, reach: u8) {
        let origin = (self.pos.x.floor() as i32, self.pos.y.floor() as i32);
        let mut audible = TileSet::empty();
        audible.insert(origin.0, origin.1);
        let mut tiles = VecDeque::from([(origin, 0)]);
        while let Some(((x, y), steps)) = tiles.pop_front() {
            if steps == reach {
                continue;
            }
            for (nx, ny) in [(x + 1, y), (x - 1, y), (x, y + 1), (x, y - 1)] {
                if !solid(map, nx, ny, self.core) && audible.insert(nx, ny) {
                    tiles.push_back(((nx, ny), steps + 1));
                }
            }
        }
        for ant in &mut self.encounter.ants {
            if !ant.active
                || ant.hp == 0
                || ant.emergence > 0.0
                || !audible.contains(ant.pos.x.floor() as i32, ant.pos.y.floor() as i32)
            {
                continue;
            }
            ant.last_seen = Some(self.pos);
            if !ant.dormant {
                if !ant.alerted && distance(ant.pos, self.pos) < 6.0 {
                    self.sounds.alert_sound.get_or_insert(Sound::Ant(AntSound::Alert, ant.voice()));
                }
                ant.alerted = true;
            }
        }
    }

    pub(super) fn tick_enemies(&mut self, map: &Map, dt: f32) {
        self.encounter.spit_cd = (self.encounter.spit_cd - dt).max(0.0);
        self.tick_encounters(map, dt);
        for i in 0..self.encounter.ants.len() {
            let (before, tail) = self.encounter.ants.split_at_mut(i);
            let (ant, after) = tail.split_first_mut().expect("index is in bounds");
            if ant.hp == 0 {
                let previous = ant.fall;
                ant.fall = (previous + dt).min(0.65);
                if ant.death_slime && previous < 0.44 && ant.fall >= 0.44 {
                    self.encounter.blood.extend(death_slime(
                        map,
                        ant.pos,
                        ant.heading,
                        ant.remains_family(),
                        self.core,
                    ));
                }
                continue;
            }
            if !ant.active || ant.dormant {
                continue;
            }
            if ant.emergence > 0.0 {
                ant.emergence = (ant.emergence - dt).max(0.0);
                continue;
            }
            let radius = ant.radius();
            let player = self.pos;
            let allies = || before.iter().chain(after.iter()).filter(|other| other.active && other.hp > 0);
            let block = |from, next| {
                body_blocks(from, next, player, radius + PLAYER_RADIUS)
                    || allies().any(|other| body_blocks(from, next, other.pos, radius + other.radius()))
            };
            let occupied = |destination: Point| {
                allies().any(|other| {
                    let close =
                        |p: Point, r: f32| (p.x - destination.x).powi(2) + (p.y - destination.y).powi(2) < r * r;
                    close(other.pos, radius + other.radius())
                        || other.combat_position.is_some_and(|pos| close(pos, 0.9))
                })
            };
            ant.tick_timers(dt);
            let d = distance(player, ant.pos);
            let sight = d < SIGHT_RANGE && visible(map, ant.pos, player, self.core);
            if sight {
                ant.last_seen = Some(player);
            }
            if sight && !ant.alerted {
                ant.alerted = true;
                self.sounds.alert_sound.get_or_insert(Sound::Ant(AntSound::Alert, ant.voice()));
            }
            if ant.charge > 0.0 {
                if let Some((damage, vx, vy)) = ant.charge_step(map, player, dt, self.core, &block) {
                    self.loadout.absorb_hit(damage);
                    self.feedback.hurt = PLAYER_HURT_TIME;
                    self.feedback.portrait_hurt = PORTRAIT_HURT_TIME;
                    self.feedback.hurt_side = (vy * self.angle.cos() - vx * self.angle.sin()).clamp(-1.0, 1.0);
                    self.sounds.ant_sound.get_or_insert(Sound::Ant(AntSound::Snap, ant.voice()));
                }
            } else if ant.windup > 0.0 {
                if let Some(cue) = ant.tick_windup(dt, map, self.core, &mut self.encounter.acid) {
                    self.sounds.ant_sound.get_or_insert(cue);
                }
            } else if ant.is_spitter()
                && sight
                && ant.recovery > 0.0
                && ant.flinch == 0.0
                && ant.attack_cd > 0.0
                && d < 3.2
            {
                // Yield the front line after spitting. Keep facing the player and
                // use the regular walk collision rules, even near stairs and gates.
                let away = point(ant.pos.x - player.x, ant.pos.y - player.y);
                let side = if i % 2 == 0 { 0.65 } else { -0.65 };
                let escape = point(ant.pos.x + away.x - side * away.y, ant.pos.y + away.y + side * away.x);
                ant.step_toward(map, escape, dt * 0.74, self.core, &block);
                ant.heading = (player.y - ant.pos.y).atan2(player.x - ant.pos.x);
            } else if ant.recovery <= 0.0 {
                if ant.is_regent() && sight && (3.3..6.3).contains(&d) && ant.attack_cd == 0.0 {
                    ant.leave_flank();
                    ant.heading = (self.pos.y - ant.pos.y).atan2(self.pos.x - ant.pos.x);
                    ant.spit_target = Some(self.pos);
                    ant.windup = REGENT_VOLLEY_WINDUP;
                    self.encounter.spit_cd = self.encounter.spit_cd.max(REGENT_VOLLEY_WINDUP + 0.35);
                    self.sounds.ant_sound = Some(Sound::RegentWindup);
                    continue;
                }
                if ant.has_shell() && sight && d < 3.25 && ant.attack_cd == 0.0 {
                    ant.leave_flank();
                    ant.heading = (self.pos.y - ant.pos.y).atan2(self.pos.x - ant.pos.x);
                    ant.windup = if ant.is_regent() { REGENT_LUNGE_WINDUP } else { 0.76 * ATTACK_TIME_FACTOR };
                    self.sounds.ant_sound.get_or_insert(Sound::Ant(AntSound::Windup, ant.voice()));
                    continue;
                }

                let Some(target) = ant.last_seen else {
                    continue;
                };
                let at_spit_range = ant.is_spitter() && sight && (1.8..8.25).contains(&d);
                // A shared volley timer staggers attacks, not movement. A second
                // spitter can find another lane while the first one winds up.
                let clear_aim = (at_spit_range && ant.attack_cd == 0.0 && self.encounter.spit_cd == 0.0)
                    .then(|| spit_aim(map, ant.pos, target, self.motion.velocity, self.core))
                    .filter(|&aim| !allies().any(|ally| blocks_volley(ant.pos, aim, ally)));
                if let Some(aim) = clear_aim {
                    ant.leave_flank();
                    ant.heading = (aim.y - ant.pos.y).atan2(aim.x - ant.pos.x);
                    ant.spit_target = Some(aim);
                    ant.windup = 0.79 * ATTACK_TIME_FACTOR;
                    self.encounter.spit_cd = SPIT_INTERVAL;
                    self.sounds.ant_sound = Some(Sound::Ant(AntSound::SpitWindup, ant.voice()));
                    continue;
                }
                if sight && d < 2.0 && !at_spit_range {
                    ant.leave_flank();
                } else if (!sight || ant.combat_position.is_some() || at_spit_range || (!ant.is_spitter() && d > 2.65))
                    && ant.move_to_combat_position(map, target, dt, self.core, i, &block, &occupied)
                {
                    continue;
                }
                if at_spit_range || (sight && d < 2.0 && ant.attack_cd > 0.0) {
                    continue;
                }

                if sight && d < 2.0 && !ant.has_shell() {
                    ant.heading = (self.pos.y - ant.pos.y).atan2(self.pos.x - ant.pos.x);
                    ant.windup = (if !ant.is_worker() { 0.62 } else { 0.46 }) * ATTACK_TIME_FACTOR;
                    self.sounds.ant_sound.get_or_insert(Sound::Ant(AntSound::Windup, ant.voice()));
                } else {
                    if distance(ant.pos, target) < 0.40 {
                        ant.last_seen = None;
                        ant.flank_step = None;
                        ant.alerted = false;
                    } else if sight && ant.step_toward(map, target, dt, self.core, &block) {
                        ant.flank_step = None;
                    } else {
                        if ant.flank_step.is_none() && ant.repath == 0.0 {
                            ant.flank_step = tactics::next_open_step(map, ant.pos, target, self.core, &block);
                            ant.repath = 0.20;
                        }
                        if let Some(next) = ant.flank_step {
                            if !ant.step_toward(map, next, dt, self.core, &block) || distance(ant.pos, next) < 0.035 {
                                ant.flank_step = None;
                            }
                        }
                    }
                }
            }
        }
    }
}
