use super::audio::{AntSound, Sound};
use super::world::{clear, distance, point, solid, trace, visible, Map, Point};
use super::Game;

pub(super) const PLAYER_HP: u8 = 100;
pub(super) const TONGUE_DAMAGE: u8 = 10;
pub(super) const TONGUE_REACH: f32 = 1.75;
pub(super) const PULSE_DAMAGE: u8 = 14;
pub(super) const PULSE_COOLDOWN: f32 = 0.40;
pub(super) const ACID_DAMAGE: u8 = 15;
const ACID_SPEED: f32 = 3.45;
pub(super) const MOUTH_FORWARD: f32 = 0.49;
pub(super) const MOUTH_OFFSET: f32 = 0.0;
pub(super) const MOUTH_HEIGHT: f32 = 0.73;
pub(super) const SWAP_OUT: f32 = 0.19;
pub(super) const SWAP_IN: f32 = 0.25;
pub(super) const SWAP_TIME: f32 = SWAP_OUT + SWAP_IN;
pub(super) const PULSE_TIME: f32 = 0.24;
pub(super) const TONGUE_TIME: f32 = 0.36;
pub(super) const RIVETER_RACK_PROGRESS: f32 = 0.335;
pub(super) const FLINCH_TIME: f32 = 0.15;
pub(super) const RIVETER_RELOAD_TIME: f32 = 1.0;
pub(super) const RIVETER_COOLDOWN_TIME: f32 = 1.05;
const RIVETER_PELLET_DAMAGE: u8 = 12;
const RIVETER_SPREAD: [f32; 7] = [-0.22, -0.146, -0.073, 0.0, 0.073, 0.146, 0.22];
pub(super) const PLAYER_HURT_TIME: f32 = 0.22;
pub(super) const PORTRAIT_HURT_TIME: f32 = 0.50;

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Tool {
    Tongue,
    Resonator,
    Riveter,
    Repeater,
}
#[derive(Clone)]
pub(super) struct Blood {
    pub(super) pos: Point,
    pub(super) z: f32,
    vx: f32,
    vy: f32,
    vz: f32,
    pub(super) landed: bool,
    pub(super) size: f32,
    pub(super) fragment: u8,
    pub(super) pattern: u8,
    pub(super) species: usize,
}

#[derive(Clone)]
pub(super) struct Acid {
    pub(super) pos: Point,
    pub(super) height: f32,
    pub(super) velocity: Point,
    vertical_speed: f32,
    pub(super) time: f32,
    pub(super) splash: bool,
}
impl Acid {
    pub(super) fn new(map: &Map, from: Point, to: Point) -> Self {
        let travel = distance(from, to).max(0.35) / ACID_SPEED;
        Self {
            pos: from,
            height: map.floor(from) + 0.62,
            velocity: point((to.x - from.x) / travel, (to.y - from.y) / travel),
            vertical_speed: (map.floor(to) + 0.48 - map.floor(from) - 0.62) / travel,
            time: 2.1,
            splash: false,
        }
    }
    pub(super) fn from_mouth(
        origin: Point,
        heading: f32,
        target: Point,
        map: &Map,
        core: bool,
    ) -> Self {
        let (sin, cos) = heading.sin_cos();
        let mouth = point(
            origin.x + cos * MOUTH_FORWARD - sin * MOUTH_OFFSET,
            origin.y + sin * MOUTH_FORWARD + cos * MOUTH_OFFSET,
        );
        let height = map.floor(origin) + MOUTH_HEIGHT;
        let mut acid = Self::new(map, mouth, target);
        acid.height = height;
        let travel = distance(mouth, target).max(0.35) / ACID_SPEED;
        acid.vertical_speed = (map.floor(target) + 0.48 - height) / travel;
        let reach = distance(origin, mouth);
        let direction = point((mouth.x - origin.x) / reach, (mouth.y - origin.y) / reach);
        let wall = trace(map, origin, direction.x, direction.y, core, |_, _, _| {});
        let (x, y) = (mouth.x.floor() as i32, mouth.y.floor() as i32);
        if wall.distance <= reach || height <= map.floor_at(x, y) || height >= map.ceiling_at(x, y)
        {
            let stop = (wall.distance - 0.02).clamp(0.0, reach - 0.02);
            acid.pos = point(origin.x + direction.x * stop, origin.y + direction.y * stop);
            acid.splash();
        }
        acid
    }
    fn splash(&mut self) {
        self.splash = true;
        self.time = 0.24;
    }
}

pub(super) fn absorb_damage(hp: &mut u8, armor: &mut u8, damage: u8) {
    let absorbed = (*armor).min(damage / 2);
    *armor -= absorbed;
    *hp = hp.saturating_sub(damage - absorbed);
}

pub(super) fn death_slime(
    map: &Map,
    origin: Point,
    heading: f32,
    species: usize,
    core: bool,
) -> [Blood; 4] {
    std::array::from_fn(|n| {
        let scale = if species==4 {1.55} else {1.0};
        let reach = [-0.12, 0.14, 0.31, 0.46][n]*scale;
        let out = point(
            origin.x + heading.cos() * reach,
            origin.y + heading.sin() * reach,
        );
        let pos = if clear(map, out, core) && map.legal_step(origin, out) {
            out
        } else {
            origin
        };
        Blood {
            pos,
            z: map.floor(pos) + 0.006,
            vx: 0.0,
            vy: 0.0,
            vz: 0.0,
            landed: true,
            size: [0.22, 0.18, 0.12, 0.08][n]*scale,
            fragment: 4,
            pattern: 255,
            species,
        }
    })
}

impl Game {
    pub(super) fn equip(&mut self, tool: Tool) {
        if self.swap > 0.0
            || self.tool == tool
            || (tool == Tool::Resonator && !self.owned)
            || (tool == Tool::Riveter && !self.riveter)
            || (tool == Tool::Repeater && !self.repeater)
        {
            return;
        }
        self.next_tool = Some(tool);
        self.swap = SWAP_TIME;
    }
    pub(super) fn cycled_tool(&self, steps: i32) -> Option<Tool> {
        let options = [
            (Tool::Tongue, true),
            (Tool::Resonator, self.owned),
            (Tool::Riveter, self.riveter),
            (Tool::Repeater, self.repeater),
        ];
        let available = options.iter().filter(|(_, unlocked)| *unlocked);
        let count = available.clone().count() as i32;
        let current = available
            .clone()
            .position(|(tool, _)| *tool == self.tool)
            .unwrap_or(0) as i32;
        let target = (current + steps.rem_euclid(count)).rem_euclid(count) as usize;
        available
            .into_iter()
            .nth(target)
            .map(|(tool, _)| *tool)
            .filter(|tool| *tool != self.tool)
    }

    pub(super) fn tick_equip(&mut self, dt: f32) {
        self.swap = (self.swap - dt).max(0.0);
        if self.swap <= SWAP_IN {
            if let Some(tool) = self.next_tool.take() {
                self.tool = tool;
            }
        }
    }
    fn spray(&mut self, pos: Point, lethal: bool, shattered: bool, species: usize) {
        let regent_split=shattered && species==4;
        let amount = if regent_split {
            10
        } else if shattered {
            36
        } else if lethal {
            15
        } else {
            8
        };
        let ground = self.chapter.definition().geometry.floor(pos);
        for n in 0..amount {
            let yaw = if shattered {
                n as f32 * 2.39996
            } else {
                self.angle + (n as f32 * 2.39996).sin() * 1.7
            };
            let speed = (0.36 + (n % 6) as f32 * 0.21) * if shattered { 2.35 } else { 1.0 };
            let fragment = if regent_split {
                n as u8+1
            } else if shattered {
                match n % 5 {
                    0 | 3 => 1,
                    1 => 2,
                    2 => 3,
                    _ => 0,
                }
            } else {
                0
            };
            self.blood.push(Blood {
                pos,
                z: ground + 0.29 + (n % 5) as f32 * 0.065,
                vx: yaw.cos() * speed,
                vy: yaw.sin() * speed,
                vz: 0.80 + (n % 4) as f32 * 0.52,
                landed: false,
                size: if regent_split {[0.25,0.19,0.23,0.18,0.16,0.24,0.20,0.17,0.15,0.22][n]} else {
                    (0.021 + (n % 7) as f32 * 0.010)
                    * if fragment > 0 {
                        if n % 6 == 0 {
                            2.7
                        } else {
                            1.65
                        }
                    } else {
                        1.0
                    }
                },
                fragment,
                pattern: if regent_split {254} else {n as u8},
                species,
            });
        }
        if lethal {
            self.blood.push(Blood {
                pos,
                z: ground + 0.006,
                vx: 0.0,
                vy: 0.0,
                vz: 0.0,
                landed: true,
                size: if regent_split {0.45} else if shattered { 0.32 } else { 0.25 },
                fragment: if shattered { 4 } else { 0 },
                pattern: 255,
                species,
            });
        }
        if shattered && !regent_split {
            let size = match species {
                0 => 0.18,
                1 => 0.22,
                2 => 0.20,
                _ => 0.26,
            };
            self.blood.push(Blood {
                pos,
                z: ground + size * 0.26,
                vx: 0.0,
                vy: 0.0,
                vz: 0.0,
                landed: true,
                size,
                fragment: 1,
                pattern: 254,
                species,
            });
        }
        const LIMIT: usize = 180;
        let persistent=|drop:&Blood|drop.pattern==254 || (drop.species==4 && drop.pattern==255);
        let ordinary = self.blood.iter().filter(|drop| !persistent(drop)).count();
        let mut excess = ordinary.saturating_sub(LIMIT);
        if excess > 0 {
            self.blood.retain(|drop| {
                if persistent(drop) || excess == 0 {
                    return true;
                }
                excess -= 1;
                false
            });
        }
    }
    pub(super) fn attack(&mut self, map: &Map) {
        if self.swap > 0.0 || self.tongue > 0.0 || self.pulse > 0.0 || self.finished || self.hp == 0
        {
            return;
        }
        if self.tool == Tool::Riveter {
            if self.rivet_reload > 0.000_001 || self.rivets == 0 || !self.riveter {
                return;
            }
            self.rivet_reload = RIVETER_COOLDOWN_TIME;
            self.rivets -= 1;
            self.sound = Some(Sound::RivetShot);
            let mut damage = vec![0u8; self.ants.len()];
            for spread in RIVETER_SPREAD {
                if let Some(i) = self.target(map, self.angle + spread, 6.2, 0.28) {
                    let range = distance(self.pos, self.ants[i].pos);
                    damage[i] += if range <= 2.15 {
                        RIVETER_PELLET_DAMAGE
                    } else if range <= 4.0 {
                        7
                    } else {
                        4
                    };
                }
            }
            for (i, damage) in damage
                .into_iter()
                .enumerate()
                .filter(|(_, damage)| *damage > 0)
            {
                self.hit_ant(i, damage);
            }
            return;
        }
        let (reach, damage, tolerance) = match self.tool {
            Tool::Tongue => {
                self.tongue = TONGUE_TIME;
                self.sound = Some(Sound::Lash);
                (TONGUE_REACH, TONGUE_DAMAGE, 0.44)
            }
            Tool::Resonator if self.ammo > 0 && self.owned && self.pulse_cd <= 0.000_001 => {
                self.ammo -= 1;
                self.pulse = PULSE_TIME;
                self.pulse_cd = PULSE_COOLDOWN;
                self.sound = Some(Sound::Pulse);
                (9.0, PULSE_DAMAGE, 0.40)
            }
            Tool::Repeater if self.repeater && self.ammo>0 && self.repeat_cd<=0.000_001 => {
                self.ammo-=1;
                self.repeat_cd=0.16;
                self.sound=Some(Sound::RepeatShot);
                (7.5, 6, 0.31)
            }
            Tool::Resonator | Tool::Riveter | Tool::Repeater => return,
        };
        if let Some(i) = self.target(map, self.angle, reach, tolerance) {
            self.hit_ant(i, damage);
        }
    }

    pub(super) fn target(
        &self,
        map: &Map,
        angle: f32,
        reach: f32,
        tolerance: f32,
    ) -> Option<usize> {
        let (sin, cos) = angle.sin_cos();
        let mut nearest = None;
        let mut best = reach;
        for (i, ant) in self.ants.iter().enumerate() {
            if ant.hp == 0 || ant.emergence > 0.0 || !self.enemy_active(i) {
                continue;
            }
            let dx = ant.pos.x - self.pos.x;
            let dy = ant.pos.y - self.pos.y;
            let range = dx.hypot(dy);
            if dx * cos + dy * sin > 0.0
                && (-dx * sin + dy * cos).abs() < tolerance
                && range <= best
                && visible(map, self.pos, ant.pos, self.core)
            {
                best = range;
                nearest = Some(i);
            }
        }
        nearest
    }

    pub(super) fn hit_ant(&mut self, i: usize, damage: u8) {
        let heavy = self.tool == Tool::Riveter
            && damage >= 40
            && distance(self.pos, self.ants[i].pos) <= 2.15;
        self.apply_ant_damage(i, damage, u8::from(heavy));
    }

    // Force 1 is the current close-range Riveter hit. Force 2 is reserved for heavier impacts.
    fn apply_ant_damage(&mut self, i: usize, damage: u8, shatter_force: u8) {
        let ant = &mut self.ants[i];
        let heavy=shatter_force>=if ant.lockkeeper {2} else {1};
        if ant.hp==0 {
            if ant.lockkeeper && heavy && !ant.shattered {
                ant.shattered=true;
                ant.death_slime=false;
                let pos=ant.pos;
                self.spray(pos,true,true,4);
            }
            return;
        }
        ant.dormant = false;
        let toward = point(self.pos.x - ant.pos.x, self.pos.y - ant.pos.y);
        let frontal = toward.x * ant.heading.cos() + toward.y * ant.heading.sin()
            > distance(self.pos, ant.pos) * 0.55;
        ant.rivet_flinch = self.tool == Tool::Riveter;
        ant.hit_visual = FLINCH_TIME;
        if ant.shell_braced() && frontal {
            ant.hp = ant.hp.saturating_sub((damage / 3).max(1));
            ant.alerted = true;
            ant.last_seen = Some(self.pos);
            if ant.hp > 0 {
                self.ant_sound = Some(Sound::Ant(AntSound::Hurt, true));
                return;
            }
        } else {
            ant.hp = ant.hp.saturating_sub(damage);
        }
        ant.flinch = FLINCH_TIME;
        ant.alerted = true;
        ant.last_seen = Some(self.pos);
        ant.flank_step = None;
        ant.repath = 0.0;
        let attacking = ant.windup > 0.0 || ant.charge > 0.0;
        let interrupt = self.tool == Tool::Tongue && attacking && ant.interrupt_cooldown == 0.0;
        if interrupt || ant.hp == 0 {
            ant.windup = 0.0;
            ant.charge = 0.0;
            ant.spit_target = None;
            ant.recovery = 0.20;
            ant.interrupt_cooldown = 1.05;
        } else if !attacking {
            ant.recovery = ant.recovery.max(0.11);
        }
        let (pos, lethal) = (ant.pos, ant.hp == 0);
        let cue = if lethal {
            AntSound::Death
        } else {
            AntSound::Hurt
        };
        self.ant_sound = Some(Sound::Ant(cue, ant.guard));
        ant.shattered = lethal && heavy;
        ant.death_slime = lethal && !heavy;
        let shattered = ant.shattered;
        let species = ant.remains_family();
        self.spray(pos, lethal, shattered, species);
    }

    pub(super) fn tick_combat_timers(&mut self, dt: f32) {
        self.tongue = (self.tongue - dt).max(0.0);
        self.pulse = (self.pulse - dt).max(0.0);
        self.pulse_cd = (self.pulse_cd - dt).max(0.0);
        self.repeat_cd = (self.repeat_cd - dt).max(0.0);
        let before_reload = self.rivet_reload;
        self.rivet_reload = (before_reload - dt).max(0.0);
        let rack_at = RIVETER_COOLDOWN_TIME - RIVETER_RELOAD_TIME * RIVETER_RACK_PROGRESS;
        if before_reload > rack_at && self.rivet_reload <= rack_at && self.tool == Tool::Riveter {
            self.sound.get_or_insert(Sound::RivetRack);
        }
        self.hurt = (self.hurt - dt).max(0.0);
        self.portrait_hurt = (self.portrait_hurt - dt).max(0.0);
        self.pickup_flash = self
            .pickup_flash
            .and_then(|(color, left)| (left > dt).then_some((color, left - dt)));
        self.tick_equip(dt);
    }

    pub(super) fn tick_combat_effects(&mut self, map: &Map, dt: f32, standing: f32) {
        for drop in self.blood.iter_mut().filter(|drop| !drop.landed) {
            let next = point(drop.pos.x + drop.vx * dt, drop.pos.y + drop.vy * dt);
            if !solid(map, next.x.floor() as i32, next.y.floor() as i32, self.core) {
                drop.pos = next;
            } else {
                drop.vx = 0.0;
                drop.vy = 0.0;
            }
            drop.z += drop.vz * dt;
            drop.vz -= 8.8 * dt;
            let ground = map.floor(drop.pos)
                + if drop.fragment > 0 && drop.pattern != 255 {
                    drop.size * 0.26
                } else {
                    0.006
                };
            if drop.z <= ground {
                drop.z = ground;
                drop.landed = true;
            }
        }
        for acid in &mut self.acid {
            acid.time -= dt;
            if acid.splash || acid.time <= 0.0 {
                continue;
            }
            let steps = (ACID_SPEED * dt / 0.09).ceil().max(1.0) as usize;
            let step = dt / steps as f32;
            for _ in 0..steps {
                let next = point(
                    acid.pos.x + acid.velocity.x * step,
                    acid.pos.y + acid.velocity.y * step,
                );
                let height = acid.height + acid.vertical_speed * step;
                let (x, y) = (next.x.floor() as i32, next.y.floor() as i32);
                if solid(map, x, y, self.core)
                    || height <= map.floor_at(x, y)
                    || height >= map.ceiling_at(x, y)
                {
                    acid.splash();
                    break;
                }
                acid.pos = next;
                acid.height = height;
                if distance(self.pos, next) < 0.24 && (height - standing - 0.42).abs() < 0.34 {
                    absorb_damage(&mut self.hp, &mut self.armor, ACID_DAMAGE);
                    self.hurt = PLAYER_HURT_TIME;
                    self.portrait_hurt = PORTRAIT_HURT_TIME;
                    self.hurt_side = (acid.velocity.x * self.angle.sin()
                        - acid.velocity.y * self.angle.cos())
                    .clamp(-1.0, 1.0);
                    acid.splash();
                    break;
                }
            }
        }
        self.acid.retain(|acid| acid.time > 0.0);
    }
}


#[cfg(test)]
mod weapon_timing_tests {
    use super::*;
    use crate::Chapter;

    #[test]
    fn tongue_needs_close_range_and_cannot_attack_mid_recovery() {
        let map=Chapter::BURROW.layout();
        let mut game=Chapter::BURROW.begin(None);
        for ant in &mut game.ants[1..] { ant.hp=0; }
        let target=point(12.5,10.2);
        game.ants[0].pos=target;
        game.angle=std::f32::consts::FRAC_PI_2;
        game.pos=point(12.5,target.y-TONGUE_REACH-0.1);
        assert!(visible(&map,game.pos,target,game.core));
        let hp=game.ants[0].hp;
        game.attack(&map);
        assert_eq!(game.ants[0].hp,hp);
        game.tick_combat_timers(TONGUE_TIME+0.001);
        game.pos=point(12.5,9.5);
        game.attack(&map);
        game.tick_combat_timers(TONGUE_TIME-0.01);
        game.attack(&map);
        assert_eq!(game.ants[0].hp,hp-TONGUE_DAMAGE);
        game.tick_combat_timers(0.02);
        game.attack(&map);
        assert_eq!(game.ants[0].hp,hp-2*TONGUE_DAMAGE);
    }

    #[test]
    fn regent_only_shatters_on_a_higher_force_impact() {
        let mut game=Chapter::SPILLWAY.begin(None);
        let boss=crate::spillway::LOCKKEEPER;
        game.ants[boss].hp=1;
        game.apply_ant_damage(boss,100,1);
        assert!(game.ants[boss].death_slime && !game.ants[boss].shattered);
        game.apply_ant_damage(boss,100,1);
        assert!(!game.ants[boss].shattered);
        game.apply_ant_damage(boss,100,2);
        assert!(game.ants[boss].shattered && !game.ants[boss].death_slime);
        let pieces=|game:&Game|game.blood.iter().filter(|drop|drop.species==4 && drop.pattern==254)
            .map(|drop|drop.fragment).collect::<Vec<_>>();
        assert_eq!(pieces(&game),(1..=10).collect::<Vec<_>>());
        game.apply_ant_damage(boss,100,2);
        assert_eq!(pieces(&game).len(),10);
        let map=game.chapter.layout();
        let standing=map.floor(game.pos);
        for _ in 0..120 {game.tick_combat_effects(&map,1.0/60.0,standing);}
        assert!(game.blood.iter().filter(|drop|drop.pattern==254).all(|drop|drop.landed));
        let mut game=Chapter::SPILLWAY.begin(None);
        game.ants[boss].hp=1;
        game.apply_ant_damage(boss,100,2);
        assert!(game.ants[boss].shattered);
    }

    #[test]
    fn repeater_uses_shared_cells_on_its_own_cadence() {
        let map=Chapter::SPILLWAY.layout();
        let mut game=Chapter::SPILLWAY.begin(None);
        assert!(game.cycled_tool(3).is_none());
        game.repeater=true;
        game.tool=Tool::Repeater;
        game.pulse_cd=PULSE_COOLDOWN;
        let ammo=game.ammo;
        game.attack(&map);
        game.attack(&map);
        assert_eq!(game.ammo,ammo-1);
        game.tick_combat_timers(0.17);
        game.attack(&map);
        assert_eq!(game.ammo,ammo-2);
        assert!(game.pulse_cd>0.0);
    }

    #[test]
    fn riveter_racks_on_the_pull_and_finishes_its_cooldown_after_the_pump() {
        let map=Chapter::SPILLWAY.layout();
        let mut game=Chapter::SPILLWAY.begin(None);
        game.tool=Tool::Riveter;
        let before=game.rivets;
        game.attack(&map);
        assert_eq!(game.rivets,before-1);
        assert_eq!(game.rivet_reload,RIVETER_COOLDOWN_TIME);
        game.sound=None;
        let rack_after=RIVETER_RELOAD_TIME*RIVETER_RACK_PROGRESS;
        game.tick_combat_timers(rack_after-0.02);
        assert!(game.sound.is_none());
        game.tick_combat_timers(0.04);
        assert!(game.sound==Some(Sound::RivetRack));
        game.sound=None;
        game.tick_combat_timers(RIVETER_COOLDOWN_TIME-rack_after-0.03);
        game.attack(&map);
        assert_eq!(game.rivets,before-1);
        game.tick_combat_timers(0.02);
        assert!(game.sound.is_none());
        game.attack(&map);
        assert_eq!(game.rivets,before-2);
    }

    #[test]
    fn swapping_allows_the_other_weapon_to_fire_on_its_own_timer() {
        let chapter=Chapter::SPILLWAY;
        let map=chapter.layout();
        let mut game=chapter.begin(None);
        game.tool=Tool::Riveter;
        game.attack(&map);
        game.equip(Tool::Resonator);
        game.tick_combat_timers(SWAP_TIME+0.01);
        let before=game.ammo;
        assert!(game.rivet_reload>0.0);
        game.attack(&map);
        assert_eq!(game.ammo,before-1);
        assert_eq!(game.pulse_cd,PULSE_COOLDOWN);
        game.equip(Tool::Riveter);
        game.tick_combat_timers(SWAP_TIME+0.01);
        let rivets=game.rivets;
        game.attack(&map);
        assert_eq!(game.rivets,rivets);
        assert_eq!(game.pulse_cd,0.0);
    }

    #[test]
    fn held_fire_uses_the_expected_number_of_simulation_steps() {
        let chapter=Chapter::SPILLWAY;
        let map=chapter.layout();
        for (tool,steps) in [(Tool::Resonator,24),(Tool::Riveter,63)] {
            let mut game=chapter.begin(None);
            game.tool=tool;
            game.attack(&map);
            let after_shot=(game.ammo,game.rivets);
            for step in 1..=steps {
                game.tick_combat_timers(crate::simulation::STEP);
                game.attack(&map);
                assert_eq!((game.ammo,game.rivets)==after_shot,step<steps);
            }
        }
    }
}
