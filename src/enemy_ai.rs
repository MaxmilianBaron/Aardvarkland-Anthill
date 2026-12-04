use super::audio::{AntSound, Sound};
use super::combat::{absorb_damage, death_slime, Acid, PLAYER_HURT_TIME, PORTRAIT_HURT_TIME};
use super::maps::{Activation, ActivationState};
use super::world::{
    body_blocks, distance, point, route, solid, visible, walk_blocked, Map, Point, H,
    PLAYER_RADIUS, W,
};
use super::Game;
use std::collections::VecDeque;

pub(super) const WORKER_HP: u8 = 32;
pub(super) const GUARD_HP: u8 = 60;
pub(super) const WORKER_BITE: u8 = 12;
pub(super) const GUARD_BITE: u8 = 20;
const SPIT_INTERVAL: f32 = 1.45;
const SPIT_RECOVERY: f32 = 2.10;
const BITE_RECOVERY: f32 = 1.35;
pub(super) const EMERGENCE_TIME: f32 = 0.62;
const BURROW_TRIGGER: f32 = 4.65;
const BURROW_CLEARANCE: f32 = 3.55;
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum EnemyTactics {
    Pursuit,
    Tactical,
}

#[derive(Clone)]
pub(super) struct Ant {
    pub(super) pos: Point,
    pub(super) hp: u8,
    pub(super) windup: f32,
    pub(super) recovery: f32,
    pub(super) guard: bool,
    pub(super) patrol: bool,
    pub(super) warden: bool,
    pub(super) lockkeeper: bool,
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
    pub(super) spitter: bool,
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
    pub(super) fn spitter(pos: Point) -> Self {
        Self {
            spitter: true,
            ..Self::new(pos, true)
        }
    }
    pub(super) fn warden(pos: Point) -> Self {
        Self {
            warden: true,
            hp: 90,
            ..Self::new(pos, true)
        }
    }
    pub(super) fn lockkeeper(pos: Point) -> Self {
        Self { lockkeeper: true, hp: 152, ..Self::warden(pos) }
    }
    pub(super) fn shell_braced(&self) -> bool {
        self.warden
            && self.hp > 0
            && self.windup <= 0.0
            && self.charge <= 0.0
            && self.recovery <= 0.10
    }
    pub(super) fn new(pos: Point, guard: bool) -> Self {
        Self {
            pos,
            hp: if guard { GUARD_HP } else { WORKER_HP },
            windup: 0.0,
            recovery: 0.0,
            guard,
            patrol: false,
            warden: false,
            lockkeeper: false,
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
            spitter: false,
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
        if self.lockkeeper {4} else {self.species()}
    }

    pub(super) fn species(&self) -> usize {
        if self.warden {
            3
        } else if self.spitter {
            2
        } else if self.guard {
            1
        } else {
            0
        }
    }
    pub(super) fn radius(&self) -> f32 {
        if self.lockkeeper {
            0.36
        } else if self.guard {
            0.30
        } else {
            0.24
        }
    }
    pub(super) fn attack_cooldown(&self) -> f32 {
        self.attack_cd
    }

    fn step_toward(
        &mut self,
        map: &Map,
        target: Point,
        dt: f32,
        core: bool,
        blocked: &impl Fn(Point, Point) -> bool,
    ) -> bool {
        let delta = point(target.x - self.pos.x, target.y - self.pos.y);
        let length = delta.x.hypot(delta.y);
        let speed = if self.guard { 1.8 } else { 1.6 };
        let fraction = (dt * speed / length.max(0.001)).min(1.0);
        let before = self.pos;
        walk_blocked(
            map,
            &mut self.pos,
            delta.x * fraction,
            delta.y * fraction,
            core,
            blocked,
        );
        if distance(before, self.pos) <= 0.001 {
            return false;
        }
        self.heading = (self.pos.y - before.y).atan2(self.pos.x - before.x);
        self.step += dt * 13.0;
        self.moving = true;
        true
    }

    fn move_to_combat_position(
        &mut self,
        map: &Map,
        target: Point,
        dt: f32,
        core: bool,
        slot: usize,
        obscured: bool,
        blocked: &impl Fn(Point, Point) -> bool,
    ) -> bool {
        if self.combat_position.is_none() && self.rethink == 0.0 && (obscured || !self.spitter) {
            self.combat_position = combat_position(map, self.pos, target, core, self.spitter, slot);
            self.rethink = 1.20;
            self.flank_step = None;
            self.repath = 0.0;
        }
        let Some(destination) = self.combat_position else {
            return false;
        };
        if distance(self.pos, destination) < 0.20 {
            self.combat_position = None;
            self.flank_step = None;
            self.rethink = 1.35;
            return false;
        }
        if self.flank_step.is_none() && self.repath == 0.0 {
            self.flank_step = route(map, self.pos, destination, core).first().copied();
            self.repath = 0.20;
        }
        let waypoint = self.flank_step.unwrap_or(destination);
        let moving = self.step_toward(map, waypoint, dt, core, blocked);
        if distance(self.pos, waypoint) < 0.04 || !moving {
            self.flank_step = None;
            if !moving && waypoint == destination {
                self.combat_position = None;
            }
        }
        moving
    }
}

fn combat_position(
    map: &Map,
    from: Point,
    target: Point,
    core: bool,
    spitter: bool,
    slot: usize,
) -> Option<Point> {
    let start = (from.x as i32, from.y as i32);
    let mut seen = [[false; W]; H];
    seen[start.1 as usize][start.0 as usize] = true;
    let mut queue = VecDeque::from([(start, 0)]);
    let facing = point(target.x - from.x, target.y - from.y);
    let distance_to_target = facing.x.hypot(facing.y).max(0.1);
    let preference = if (slot ^ (slot >> 1)) & 1 == 0 {
        1.0
    } else {
        -1.0
    };
    let mut best = None::<(f32, Point)>;
    while let Some(((x, y), steps)) = queue.pop_front() {
        let candidate = point(x as f32 + 0.5, y as f32 + 0.5);
        let range = distance(candidate, target);
        let lateral = ((candidate.x - from.x) * facing.y - (candidate.y - from.y) * facing.x)
            / distance_to_target;
        let range_ok = if spitter {
            (2.85..5.75).contains(&range)
        } else {
            (1.05..2.85).contains(&range)
        };
        if steps > 0 && range_ok && lateral.abs() >= 0.68 && visible(map, candidate, target, core) {
            let ideal = if spitter { 4.2 } else { 1.65 };
            let score =
                lateral.abs().min(2.6) * 0.82 - (range - ideal).abs() * 0.8 - steps as f32 * 0.30
                    + lateral.signum() * preference * 0.45;
            if best.is_none_or(|(old, _)| score > old) {
                best = Some((score, candidate));
            }
        }
        if steps == 11 {
            continue;
        }
        for (nx, ny) in [(x + 1, y), (x - 1, y), (x, y + 1), (x, y - 1)] {
            if solid(map, nx, ny, core) || (map.floor_at(x, y) - map.floor_at(nx, ny)).abs() > 0.235
            {
                continue;
            }
            if !seen[ny as usize][nx as usize] {
                seen[ny as usize][nx as usize] = true;
                queue.push_back(((nx, ny), steps + 1));
            }
        }
    }
    best.map(|(_, position)| position)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Chapter;

    #[test]
    fn buried_ants_reserve_space_and_wait_before_attacking() {
        for chapter in Chapter::all() {
            let Some(index)=chapter.definition().spawns.iter()
                .position(|spawn|matches!(spawn.when,Activation::Buried))
                else {panic!("{} has no buried encounter",chapter.title());};
            let mut game=chapter.begin(None);
            for (other,ant) in game.ants.iter_mut().enumerate() {
                if other!=index {ant.hp=0;}
            }
            let spot=game.ants[index].pos;
            game.pos=point(spot.x-0.1,spot.y);
            game.activate_ants(true);
            assert!(!game.enemy_active(index));
            game.pos=point(spot.x-5.0,spot.y);
            game.activate_ants(true);
            assert!(!game.enemy_active(index));
            game.pos=point(spot.x-4.1,spot.y);
            game.activate_ants(true);
            assert!(game.enemy_active(index));
            assert_eq!(game.ants[index].emergence,EMERGENCE_TIME);
            assert_eq!(game.ants[index].pos,spot);
            let level=game.level(&chapter.layout());
            game.tick_enemies(&level,EMERGENCE_TIME*0.5);
            assert_eq!(game.ants[index].pos,spot);
            assert!(game.ants[index].emergence>0.0);
            game.tick_enemies(&level,EMERGENCE_TIME*0.5);
            assert_eq!(game.ants[index].emergence,0.0);
        }
    }

    #[test]
    fn survey_wave_uses_an_open_vent_when_the_first_is_hidden() {
        let chapter=Chapter::SURVEY;
        let definition=chapter.definition();
        let wave=&definition.waves[1];
        let first=definition.spawns.len()+definition.waves[0].count;
        let mut game=chapter.begin(None);
        game.pos=point(wave.stand.x-0.017,wave.stand.y);
        let map=game.level(&chapter.layout());
        assert!(wave.vents.iter().all(|&vent|visible(&map,game.pos,vent,false)));

        let mut blocked=map;
        blocked[13][8]=b'Z';
        assert!(!visible(&blocked,game.pos,wave.vents[0],false));
        assert!(visible(&blocked,game.pos,wave.vents[1],false));
        game.tick_waves(&blocked);
        assert!(!game.enemy_active(first));
        assert!(game.enemy_active(first+1));
        assert!(!game.enemy_active(first+2));
        assert_eq!(game.wave_delay,1.15);

        game.wave_delay=0.0;
        game.tick_waves(&map);
        assert!(game.enemy_active(first));
        game.wave_delay=0.0;
        game.tick_waves(&map);
        assert!(!game.enemy_active(first+2));
    }
}

impl Game {
    pub(super) fn enemy_active(&self, index: usize) -> bool {
        self.active_ants.get(index).copied().unwrap_or(false)
    }
    pub(super) fn activate_ants(&mut self, allow_buried: bool) {
        let requirements = ActivationState::from_game(self);
        for (index, spawn) in self.chapter.definition().spawns.iter().enumerate() {
            let ant = &self.ants[index];
            let buried = matches!(spawn.when, Activation::Buried);
            if self.active_ants[index] || (buried && ant.hp == 0) { continue; }
            let range = distance(ant.pos, self.pos);
            let nearby = match spawn.when {
                Activation::Nearby => range <= 2.35,
                Activation::Buried => allow_buried && self.wave_delay==0.0 && (BURROW_CLEARANCE..=BURROW_TRIGGER).contains(&range),
                _ => false,
            };
            if !(nearby || requirements.met(spawn.when)) { continue; }
            let has_room = distance(ant.pos, self.pos) >= ant.radius() + PLAYER_RADIUS
                && self
                    .ants
                    .iter()
                    .zip(&self.active_ants)
                    .all(|(other, active)| {
                        !active
                            || other.hp == 0
                            || distance(ant.pos, other.pos) >= ant.radius() + other.radius()
                    });
            if has_room {
                self.active_ants[index] = true;
                if buried {
                    self.ants[index].emergence = EMERGENCE_TIME;
                    self.wave_delay = 1.15;
                    self.ant_sound.get_or_insert(Sound::Burrow);
                }
            }
        }
    }

    fn tick_waves(&mut self, map: &Map) {
        if self.wave_delay>0.0 || self.hp==0 { return; }
        let definition=self.chapter.definition();
        let start=definition.spawns.len();
        if self.ants[start..].iter().zip(&self.active_ants[start..])
            .filter(|(ant,active)|**active && ant.hp>0).take(2).count()==2 {
            return;
        }
        let mut next=start;
        for wave in definition.waves {
            let end=next+wave.count;
            if distance(self.pos,wave.stand)<1.9 {
                let ready=(next..end).find(|&index| {
                    let ant=&self.ants[index];
                    !self.active_ants[index] && ant.hp>0
                        && (BURROW_CLEARANCE..=BURROW_TRIGGER).contains(&distance(self.pos,ant.pos))
                        && visible(map,self.pos,ant.pos,self.core)
                        && self.ants.iter().zip(&self.active_ants).all(|(other,active)| {
                            !active || other.hp==0 || distance(ant.pos,other.pos)>=ant.radius()+other.radius()
                        })
                });
                if let Some(index)=ready {
                    self.active_ants[index]=true;
                    self.ants[index].emergence=EMERGENCE_TIME;
                    self.ant_sound.get_or_insert(Sound::Burrow);
                    self.wave_delay=1.15;
                    return;
                }
            }
            next=end;
        }
    }

    pub(super) fn tick_enemies(&mut self, map: &Map, dt: f32) {
        self.spit_cd = (self.spit_cd - dt).max(0.0);
        self.wave_delay=(self.wave_delay-dt).max(0.0);
        self.activate_ants(true);
        self.tick_waves(map);
        let tactical = self.chapter.definition().enemy_tactics == EnemyTactics::Tactical;
        let active_ants = &self.active_ants;
        for i in 0..self.ants.len() {
            let (before, tail) = self.ants.split_at_mut(i);
            let (ant, after) = tail.split_first_mut().expect("index is in bounds");
            if ant.hp == 0 {
                let previous = ant.fall;
                ant.fall = (previous + dt).min(0.65);
                if ant.death_slime && previous < 0.44 && ant.fall >= 0.44 {
                    self.blood.extend(death_slime(
                        map,
                        ant.pos,
                        ant.heading,
                        ant.remains_family(),
                        self.core,
                    ));
                }
                continue;
            }
            if !active_ants[i] {
                continue;
            }
            if ant.emergence > 0.0 {
                ant.emergence = (ant.emergence - dt).max(0.0);
                continue;
            }
            let radius = ant.radius();
            let player = self.pos;
            let block = |from, next| {
                body_blocks(from, next, player, radius + PLAYER_RADIUS)
                    || before
                        .iter()
                        .zip(&active_ants[..i])
                        .chain(after.iter().zip(&active_ants[i + 1..]))
                        .any(|(other, active)| {
                            *active
                                && other.hp > 0
                                && body_blocks(from, next, other.pos, radius + other.radius())
                        })
            };
            ant.moving = false;
            ant.flinch = (ant.flinch - dt).max(0.0);
            ant.hit_visual = (ant.hit_visual - dt).max(0.0);
            ant.recovery = (ant.recovery - dt).max(0.0);
            ant.interrupt_cooldown = (ant.interrupt_cooldown - dt).max(0.0);
            let d = distance(self.pos, ant.pos);
            let sight = d < 7.5 && visible(map, ant.pos, self.pos, self.core);
            if sight {
                ant.last_seen = Some(self.pos);
            }
            ant.repath = (ant.repath - dt).max(0.0);
            ant.rethink = (ant.rethink - dt).max(0.0);
            ant.attack_cd = (ant.attack_cd - dt).max(0.0);
            if sight && !ant.alerted {
                ant.alerted = true;
                self.ant_sound
                    .get_or_insert(Sound::Ant(AntSound::Alert, ant.guard));
            }
            if ant.charge > 0.0 {
                ant.charge -= dt;
                let travel = (dt * if ant.warden { 7.3 } else { 5.7 }).min((d - 0.46).max(0.0));
                walk_blocked(
                    map,
                    &mut ant.pos,
                    ant.heading.cos() * travel,
                    ant.heading.sin() * travel,
                    self.core,
                    &block,
                );
                let vx = self.pos.x - ant.pos.x;
                let vy = self.pos.y - ant.pos.y;
                let aligned = vx * ant.heading.cos() + vy * ant.heading.sin();
                if (0.0..0.83).contains(&aligned)
                    && (-vx * ant.heading.sin() + vy * ant.heading.cos()).abs() < 0.45
                    && visible(map, ant.pos, self.pos, self.core)
                {
                    let damage = if ant.warden {
                        30
                    } else if ant.guard {
                        GUARD_BITE
                    } else {
                        WORKER_BITE
                    };
                    let damage=if ant.patrol { (damage/3).max(1) } else { damage };
                    absorb_damage(&mut self.hp, &mut self.armor, damage);
                    self.hurt = PLAYER_HURT_TIME;
                    self.portrait_hurt = PORTRAIT_HURT_TIME;
                    self.hurt_side =
                        (vy * self.angle.cos() - vx * self.angle.sin()).clamp(-1.0, 1.0);
                    self.ant_sound
                        .get_or_insert(Sound::Ant(AntSound::Snap, ant.guard));
                    ant.charge = 0.0;
                }
                if ant.charge <= 0.0 {
                    ant.recovery = if ant.lockkeeper { 1.9 } else if ant.warden { 1.55 } else { 0.83 };
                    if tactical {
                        ant.attack_cd = BITE_RECOVERY;
                    }
                }
            } else if ant.windup > 0.0 {
                ant.windup -= dt;
                if ant.windup <= 0.0 {
                    if let Some(target) = ant.spit_target.take() {
                        self.acid.push(Acid::from_mouth(
                            ant.pos,
                            ant.heading,
                            target,
                            map,
                            self.core,
                        ));
                        if ant.lockkeeper {
                            let range=distance(ant.pos,target);
                            for offset in [-0.19_f32,0.19] {
                                let angle=ant.heading+offset;
                                let flank=point(ant.pos.x+range*angle.cos(),ant.pos.y+range*angle.sin());
                                self.acid.push(Acid::from_mouth(ant.pos,ant.heading,flank,map,self.core));
                            }
                        }
                        ant.recovery = 1.30;
                        if tactical {
                            ant.attack_cd = SPIT_RECOVERY;
                        }
                        self.ant_sound
                            .get_or_insert(Sound::Ant(AntSound::Spit, true));
                    } else {
                        ant.charge = if ant.warden { 0.36 } else { 0.20 };
                        self.ant_sound
                            .get_or_insert(Sound::Ant(AntSound::Snap, ant.guard));
                    }
                }
            } else if ant.recovery <= 0.0 {
                if ant.lockkeeper && sight && (3.3..6.3).contains(&d) && ant.attack_cd==0.0 {
                    ant.heading=(self.pos.y-ant.pos.y).atan2(self.pos.x-ant.pos.x);
                    ant.spit_target=Some(self.pos);
                    ant.windup=1.08;
                    self.ant_sound=Some(Sound::RegentWindup);
                    continue;
                }
                if ant.warden && sight && d < 3.25 && ant.attack_cd == 0.0 {
                    ant.heading = (self.pos.y - ant.pos.y).atan2(self.pos.x - ant.pos.x);
                    ant.windup = 0.76;
                    self.ant_sound
                        .get_or_insert(Sound::Ant(AntSound::Windup, true));
                    continue;
                }
                if tactical {
                    let Some(target) = ant.last_seen else {
                        continue;
                    };
                    let at_spit_range = ant.spitter && sight && (2.0..6.0).contains(&d);
                    if !sight || ant.combat_position.is_some() || (!ant.spitter && d > 2.65) {
                        if ant
                            .move_to_combat_position(map, target, dt, self.core, i, !sight, &block)
                        {
                            continue;
                        }
                    }
                    if at_spit_range {
                        if ant.attack_cd == 0.0 && self.spit_cd == 0.0 {
                            ant.heading = (self.pos.y - ant.pos.y).atan2(self.pos.x - ant.pos.x);
                            ant.spit_target = Some(self.pos);
                            ant.windup = 0.79;
                            self.spit_cd = SPIT_INTERVAL;
                            self.ant_sound = Some(Sound::Ant(AntSound::SpitWindup, true));
                        }
                        continue;
                    }
                    if sight && d < 2.0 && ant.attack_cd > 0.0 {
                        continue;
                    }
                }
                if sight && ant.spitter && (2.0..6.0).contains(&d) {
                    ant.heading = (self.pos.y - ant.pos.y).atan2(self.pos.x - ant.pos.x);
                    ant.spit_target = Some(self.pos);
                    ant.windup = 0.79;
                    self.ant_sound = Some(Sound::Ant(AntSound::SpitWindup, true));
                } else if sight && d < 2.0 && !ant.warden {
                    ant.heading = (self.pos.y - ant.pos.y).atan2(self.pos.x - ant.pos.x);
                    ant.windup = if ant.guard { 0.62 } else { 0.46 };
                    self.ant_sound
                        .get_or_insert(Sound::Ant(AntSound::Windup, ant.guard));
                } else if let Some(target) = ant.last_seen {
                    if distance(ant.pos, target) < 0.40 {
                        ant.last_seen = None;
                        ant.flank_step = None;
                        ant.alerted = false;
                    } else if sight && ant.step_toward(map, target, dt, self.core, &block) {
                        ant.flank_step = None;
                    } else {
                        if ant.flank_step.is_none() && ant.repath == 0.0 {
                            ant.flank_step =
                                route(map, ant.pos, target, self.core).first().copied();
                            ant.repath = 0.20;
                        }
                        if let Some(next) = ant.flank_step {
                            if !ant.step_toward(map, next, dt, self.core, &block)
                                || distance(ant.pos, next) < 0.035
                            {
                                ant.flank_step = None;
                            }
                        }
                    }
                }
            }
        }
    }
}
