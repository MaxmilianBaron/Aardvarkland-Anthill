use super::audio::{AntSound, Sound};
use super::world::{clear, distance, point, solid, trace, visible_at_height, Map, Point};
use super::Game;
pub(super) use crate::weapons::Tool;

pub(super) const PLAYER_HP: u8 = 100;
pub(super) const TONGUE_DAMAGE: u16 = 10;
pub(super) const TONGUE_REACH: f32 = 1.75;
pub(super) const PULSE_DAMAGE: u16 = 14;
pub(super) const PULSE_COOLDOWN: f32 = 0.40;
pub(super) const PULSE_REACH: f32 = 11.0;
pub(super) const ACID_DAMAGE: u8 = 15;
pub(super) const REGENT_ACID_DAMAGE: u8 = 21;
pub(super) const REPEATER_DAMAGE: u16 = 13;
pub(super) const REPEATER_COOLDOWN: f32 = 0.16;
pub(super) const REPEATER_REACH: f32 = 8.5;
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
const RIVETER_PELLET_DAMAGE: u16 = 12;
const RIVETER_SPREAD: [f32; 7] = [-0.22, -0.146, -0.073, 0.0, 0.073, 0.146, 0.22];
pub(super) const PLAYER_HURT_TIME: f32 = 0.22;
pub(super) const PORTRAIT_HURT_TIME: f32 = 0.50;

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
    damage: u8,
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
            damage: ACID_DAMAGE,
        }
    }
    pub(super) fn from_mouth(origin: Point, heading: f32, target: Point, map: &Map, core: bool) -> Self {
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
        if wall.distance <= reach || height <= map.floor_at(x, y) || height >= map.ceiling_at(x, y) {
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
    pub(super) fn with_damage(mut self, damage: u8) -> Self {
        self.damage = damage;
        self
    }
}

pub(super) fn absorb_damage(hp: &mut u8, armor: &mut u8, damage: u8) {
    let absorbed = (*armor).min(damage / 2);
    *armor -= absorbed;
    *hp = hp.saturating_sub(damage - absorbed);
}

pub(super) fn death_slime(map: &Map, origin: Point, heading: f32, species: usize, core: bool) -> [Blood; 4] {
    std::array::from_fn(|n| {
        let scale = if species == 4 { 1.55 } else { 1.0 };
        let reach = [-0.12, 0.14, 0.31, 0.46][n] * scale;
        let out = point(origin.x + heading.cos() * reach, origin.y + heading.sin() * reach);
        let pos = if clear(map, out, core) && map.legal_step(origin, out) { out } else { origin };
        Blood {
            pos,
            z: map.floor(pos) + 0.006,
            vx: 0.0,
            vy: 0.0,
            vz: 0.0,
            landed: true,
            size: [0.22, 0.18, 0.12, 0.08][n] * scale,
            fragment: 4,
            pattern: 255,
            species,
        }
    })
}

impl Game {
    pub(super) fn owns_tool(&self, tool: Tool) -> bool {
        self.loadout.owns(tool)
    }

    pub(super) fn has_ammo(&self, tool: Tool) -> bool {
        self.loadout.has_ammo(tool)
    }

    pub(super) fn equip_loaded_weapon(&mut self) {
        if self.has_ammo(self.loadout.tool) || self.actions.swap > 0.0 || self.loadout.hp == 0 || self.finished {
            return;
        }
        // Give the final muzzle flash or pump cycle time to finish.
        if self.actions.pulse > 0.0 || (self.loadout.tool == Tool::Riveter && self.actions.rivet_reload > 0.05) {
            return;
        }
        for tool in Tool::ALL.into_iter().rev() {
            if self.owns_tool(tool) && self.has_ammo(tool) {
                self.equip(tool);
                break;
            }
        }
    }

    pub(super) fn equip(&mut self, tool: Tool) {
        if self.actions.swap > 0.0 || self.loadout.tool == tool || !self.owns_tool(tool) {
            return;
        }
        self.actions.fire_buffer = 0;
        self.actions.next_tool = Some(tool);
        self.actions.swap = SWAP_TIME;
    }
    pub(super) fn cycled_tool(&self, steps: i32) -> Option<Tool> {
        let mut available = Tool::ALL.into_iter().filter(|&tool| self.owns_tool(tool));
        let count = available.clone().count() as i32;
        let current = available.clone().position(|tool| tool == self.loadout.tool).unwrap_or(0) as i32;
        let target = (current + steps.rem_euclid(count)).rem_euclid(count) as usize;
        available.nth(target).filter(|tool| *tool != self.loadout.tool)
    }

    pub(super) fn tick_equip(&mut self, dt: f32) {
        self.actions.swap = (self.actions.swap - dt).max(0.0);
        if self.actions.swap <= SWAP_IN {
            if let Some(tool) = self.actions.next_tool.take() {
                self.loadout.tool = tool;
            }
        }
    }
    fn spray(&mut self, pos: Point, lethal: bool, shattered: bool, species: usize) {
        let regent_split = shattered && species == 4;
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
            let yaw = if shattered { n as f32 * 2.39996 } else { self.angle + (n as f32 * 2.39996).sin() * 1.7 };
            let speed = (0.36 + (n % 6) as f32 * 0.21) * if shattered { 2.35 } else { 1.0 };
            let fragment = if regent_split {
                n as u8 + 1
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
            self.encounter.blood.push(Blood {
                pos,
                z: ground + 0.29 + (n % 5) as f32 * 0.065,
                vx: yaw.cos() * speed,
                vy: yaw.sin() * speed,
                vz: 0.80 + (n % 4) as f32 * 0.52,
                landed: false,
                size: if regent_split {
                    [0.25, 0.19, 0.23, 0.18, 0.16, 0.24, 0.20, 0.17, 0.15, 0.22][n]
                } else {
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
                pattern: if regent_split { 254 } else { n as u8 },
                species,
            });
        }
        if lethal {
            self.encounter.blood.push(Blood {
                pos,
                z: ground + 0.006,
                vx: 0.0,
                vy: 0.0,
                vz: 0.0,
                landed: true,
                size: if regent_split {
                    0.45
                } else if shattered {
                    0.32
                } else {
                    0.25
                },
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
            self.encounter.blood.push(Blood {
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
        let persistent = |drop: &Blood| drop.pattern == 254 || (drop.species == 4 && drop.pattern == 255);
        let ordinary = self.encounter.blood.iter().filter(|drop| !persistent(drop)).count();
        let mut excess = ordinary.saturating_sub(LIMIT);
        if excess > 0 {
            self.encounter.blood.retain(|drop| {
                if persistent(drop) || excess == 0 {
                    return true;
                }
                excess -= 1;
                false
            });
        }
    }
    pub(super) fn attack(&mut self, map: &Map) {
        if self.actions.swap > 0.0
            || self.actions.tongue > 0.0
            || self.actions.pulse > 0.0
            || self.finished
            || self.loadout.hp == 0
        {
            return;
        }
        if self.loadout.tool == Tool::Riveter {
            if self.actions.rivet_reload > 0.000_001 || self.loadout.rivets == 0 || !self.owns_tool(Tool::Riveter) {
                return;
            }
            self.actions.fire_buffer = 0;
            self.actions.rivet_reload = RIVETER_COOLDOWN_TIME;
            self.loadout.rivets -= 1;
            self.sounds.sound = Some(Sound::RivetShot);
            let aim = self
                .target(map, self.angle, 6.2, 0.40)
                .map(|index| {
                    let pos = self.encounter.ants[index].pos;
                    (map.floor(pos) + 0.48 - self.shot_height(map)) / distance(self.pos, pos).max(0.01)
                })
                .unwrap_or(0.0);
            let mut damage = vec![0u16; self.encounter.ants.len()];
            let spread_factor = if self.loadout.guided_riveter { 0.65 } else { 1.0 };
            for spread in RIVETER_SPREAD {
                if let Some(i) = self.target_on_slope(map, self.angle + spread * spread_factor, 6.2, 0.28, Some(aim)) {
                    let range = distance(self.pos, self.encounter.ants[i].pos);
                    damage[i] += if range <= 2.15 {
                        RIVETER_PELLET_DAMAGE
                    } else if range <= 4.0 {
                        7
                    } else {
                        4
                    };
                }
            }
            for (i, damage) in damage.into_iter().enumerate().filter(|(_, damage)| *damage > 0) {
                self.hit_ant(i, damage);
            }
            self.hear_player(map, 12);
            return;
        }
        let (reach, damage, tolerance) = match self.loadout.tool {
            Tool::Tongue => {
                self.actions.tongue = TONGUE_TIME;
                self.sounds.sound = Some(Sound::Lash);
                (TONGUE_REACH, TONGUE_DAMAGE, 0.44)
            }
            Tool::Resonator
                if self.loadout.ammo > 0 && self.owns_tool(Tool::Resonator) && self.actions.pulse_cd <= 0.000_001 =>
            {
                self.loadout.ammo -= 1;
                self.actions.pulse = PULSE_TIME;
                self.actions.pulse_cd = PULSE_COOLDOWN;
                self.sounds.sound = Some(Sound::Pulse);
                (if self.loadout.focused_resonator { 16.0 } else { PULSE_REACH }, PULSE_DAMAGE, 0.40)
            }
            Tool::Repeater
                if self.owns_tool(Tool::Repeater) && self.loadout.ammo > 0 && self.actions.repeat_cd <= 0.000_001 =>
            {
                self.loadout.ammo -= 1;
                self.actions.repeat_cd = REPEATER_COOLDOWN;
                self.sounds.sound = Some(Sound::RepeatShot);
                (REPEATER_REACH, if self.loadout.tuned_repeater { REPEATER_DAMAGE + 4 } else { REPEATER_DAMAGE }, 0.36)
            }
            Tool::Resonator | Tool::Riveter | Tool::Repeater => return,
        };
        self.actions.fire_buffer = 0;
        if let Some(i) = self.target(map, self.angle, reach, tolerance) {
            self.hit_ant(i, damage);
        }
        self.hear_player(
            map,
            match self.loadout.tool {
                Tool::Tongue => 2,
                Tool::Resonator => 8,
                _ => 10,
            },
        );
    }

    pub(super) fn target(&self, map: &Map, angle: f32, reach: f32, tolerance: f32) -> Option<usize> {
        self.target_on_slope(map, angle, reach, tolerance, None)
    }

    fn shot_height(&self, map: &Map) -> f32 {
        let floor = map.floor(self.pos);
        floor + 0.56
    }

    fn target_on_slope(&self, map: &Map, angle: f32, reach: f32, tolerance: f32, slope: Option<f32>) -> Option<usize> {
        let (sin, cos) = angle.sin_cos();
        let from = self.shot_height(map);
        let mut nearest = None;
        let mut best = reach;
        for (i, ant) in self.encounter.ants.iter().enumerate() {
            if ant.hp == 0 || ant.emergence > 0.0 || !self.enemy_active(i) {
                continue;
            }
            let dx = ant.pos.x - self.pos.x;
            let dy = ant.pos.y - self.pos.y;
            // Reject distant/off-axis targets before the floor and sight queries.
            if dx * cos + dy * sin <= 0.0
                || (-dx * sin + dy * cos).abs() >= tolerance
                || dx.abs() > best
                || dy.abs() > best
            {
                continue;
            }
            let range = dx.hypot(dy);
            if range > best {
                continue;
            }
            let floor = map.floor(ant.pos);
            let to = slope.map_or(floor + 0.48, |slope| from + slope * range);
            if (floor + 0.10..=floor + 0.86).contains(&to)
                && (self.loadout.tool != Tool::Tongue || (to - from).abs() <= 0.38)
                && visible_at_height(map, self.pos, from, ant.pos, to, self.core)
            {
                best = range;
                nearest = Some(i);
            }
        }
        nearest
    }

    pub(super) fn hit_ant(&mut self, i: usize, damage: u16) {
        let heavy = self.loadout.tool == Tool::Riveter
            && damage >= 40
            && distance(self.pos, self.encounter.ants[i].pos) <= 2.15;
        self.apply_ant_damage(i, damage, u8::from(heavy));
    }

    // Force 1 is the current close-range Riveter hit. Force 2 is reserved for heavier impacts.
    fn apply_ant_damage(&mut self, i: usize, damage: u16, shatter_force: u8) {
        let ant = &mut self.encounter.ants[i];
        let heavy = shatter_force >= if ant.is_regent() { 2 } else { 1 };
        if ant.hp == 0 {
            if ant.is_regent() && heavy && !ant.shattered {
                ant.shattered = true;
                ant.death_slime = false;
                let pos = ant.pos;
                self.spray(pos, true, true, 4);
            }
            return;
        }
        let newly_alerted = !ant.alerted;
        ant.dormant = false;
        let toward = point(self.pos.x - ant.pos.x, self.pos.y - ant.pos.y);
        let frontal = toward.x * ant.heading.cos() + toward.y * ant.heading.sin() > distance(self.pos, ant.pos) * 0.55;
        ant.rivet_flinch = self.loadout.tool == Tool::Riveter;
        ant.hit_visual = FLINCH_TIME;
        if ant.shell_braced() && frontal {
            ant.hp = ant.hp.saturating_sub((damage / 3).max(1));
            ant.alerted = true;
            ant.last_seen = Some(self.pos);
            if ant.hp > 0 {
                if newly_alerted {
                    self.sounds.alert_sound.get_or_insert(Sound::Ant(AntSound::Alert, ant.voice()));
                }
                self.sounds.impact_sound.get_or_insert(Sound::Ant(AntSound::Hurt, ant.voice()));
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
        let interrupt = self.loadout.tool == Tool::Tongue && attacking && ant.interrupt_cooldown == 0.0;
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
        let cue = if lethal { AntSound::Death } else { AntSound::Hurt };
        if lethal {
            self.sounds.impact_sound = Some(Sound::Ant(cue, ant.voice()));
        } else {
            if newly_alerted {
                self.sounds.alert_sound.get_or_insert(Sound::Ant(AntSound::Alert, ant.voice()));
            }
            self.sounds.impact_sound.get_or_insert(Sound::Ant(cue, ant.voice()));
        }
        ant.shattered = lethal && heavy;
        ant.death_slime = lethal && !heavy;
        let shattered = ant.shattered;
        let species = ant.remains_family();
        self.spray(pos, lethal, shattered, species);
    }

    pub(super) fn tick_combat_timers(&mut self, dt: f32) {
        self.actions.tongue = (self.actions.tongue - dt).max(0.0);
        self.actions.pulse = (self.actions.pulse - dt).max(0.0);
        self.actions.pulse_cd = (self.actions.pulse_cd - dt).max(0.0);
        self.actions.repeat_cd = (self.actions.repeat_cd - dt).max(0.0);
        let before_reload = self.actions.rivet_reload;
        self.actions.rivet_reload = (before_reload - dt).max(0.0);
        let rack_at = RIVETER_COOLDOWN_TIME - RIVETER_RELOAD_TIME * RIVETER_RACK_PROGRESS;
        if before_reload > rack_at && self.actions.rivet_reload <= rack_at && self.loadout.tool == Tool::Riveter {
            self.sounds.sound.get_or_insert(Sound::RivetRack);
        }
        self.feedback.hurt = (self.feedback.hurt - dt).max(0.0);
        self.feedback.portrait_hurt = (self.feedback.portrait_hurt - dt).max(0.0);
        self.feedback.pickup_flash =
            self.feedback.pickup_flash.and_then(|(color, left)| (left > dt).then_some((color, left - dt)));
        self.tick_equip(dt);
    }

    pub(super) fn tick_combat_effects(&mut self, map: &Map, dt: f32, standing: f32) {
        for drop in self.encounter.blood.iter_mut().filter(|drop| !drop.landed) {
            let next = point(drop.pos.x + drop.vx * dt, drop.pos.y + drop.vy * dt);
            if !solid(map, next.x.floor() as i32, next.y.floor() as i32, self.core) {
                drop.pos = next;
            } else {
                drop.vx = 0.0;
                drop.vy = 0.0;
            }
            drop.z += drop.vz * dt;
            drop.vz -= 8.8 * dt;
            let ground =
                map.floor(drop.pos) + if drop.fragment > 0 && drop.pattern != 255 { drop.size * 0.26 } else { 0.006 };
            if drop.z <= ground {
                drop.z = ground;
                drop.landed = true;
            }
        }
        for acid in &mut self.encounter.acid {
            acid.time -= dt;
            if acid.splash || acid.time <= 0.0 {
                continue;
            }
            let steps = (ACID_SPEED * dt / 0.09).ceil().max(1.0) as usize;
            let step = dt / steps as f32;
            for _ in 0..steps {
                let next = point(acid.pos.x + acid.velocity.x * step, acid.pos.y + acid.velocity.y * step);
                let height = acid.height + acid.vertical_speed * step;
                let (x, y) = (next.x.floor() as i32, next.y.floor() as i32);
                if solid(map, x, y, self.core) || height <= map.floor_at(x, y) || height >= map.ceiling_at(x, y) {
                    acid.splash();
                    break;
                }
                acid.pos = next;
                acid.height = height;
                if distance(self.pos, next) < 0.24 && (height - standing - 0.42).abs() < 0.34 {
                    self.loadout.absorb_hit(acid.damage);
                    self.feedback.hurt = PLAYER_HURT_TIME;
                    self.feedback.portrait_hurt = PORTRAIT_HURT_TIME;
                    self.feedback.hurt_side =
                        (acid.velocity.x * self.angle.sin() - acid.velocity.y * self.angle.cos()).clamp(-1.0, 1.0);
                    acid.splash();
                    break;
                }
            }
        }
        self.encounter.acid.retain(|acid| acid.time > 0.0);
    }
}

#[cfg(test)]
mod weapon_timing_tests {
    use super::*;
    use crate::enemy_ai::AntKind;
    use crate::{visible, Ant, Chapter, Geometry, H, W, WORKER_HP};

    fn stepped_room() -> Map {
        static GEOMETRY: Geometry = Geometry::flat()
            .floor_region((5, 1, 5, 8), 0.20)
            .floor_region((6, 1, 6, 8), 0.40)
            .floor_region((7, 1, 12, 8), 0.60);
        let mut tiles = [[b'#'; W]; H];
        for row in &mut tiles[1..=8] {
            row[1..=12].fill(b'.');
        }
        Map::new(tiles, &GEOMETRY)
    }

    #[test]
    fn guns_autoaim_across_floors_and_stop_at_cover() {
        let open = stepped_room();
        let low = point(3.5, 4.5);
        let high = point(8.5, 4.5);
        let mut closed = open;
        closed[4][5] = b'#';
        for (attacker, target, angle) in [(low, high, 0.0), (high, low, std::f32::consts::PI)] {
            for tool in [Tool::Resonator, Tool::Riveter, Tool::Repeater] {
                let mut game = Chapter::Burrow.begin(None);
                for ant in &mut game.encounter.ants[1..] {
                    ant.hp = 0;
                }
                game.encounter.ants[0] = Ant::new(target, AntKind::Worker);
                game.encounter.ants[0].active = true;
                game.pos = attacker;
                game.angle = angle;
                game.loadout.grant(Tool::Resonator);
                game.loadout.grant(Tool::Repeater);
                game.loadout.grant(Tool::Riveter);
                game.loadout.ammo = 1;
                game.loadout.rivets = 1;
                game.loadout.tool = tool;
                let hp = game.encounter.ants[0].hp;
                let mut blocked = game.clone();
                blocked.attack(&closed);
                assert_eq!(blocked.encounter.ants[0].hp, hp);
                game.attack(&open);
                assert!(game.encounter.ants[0].hp < hp);
            }
        }
    }

    #[test]
    fn empty_weapons_switch_after_their_animation() {
        use crate::simulation::{InputFrame, STEP};
        let map = stepped_room();
        let mut game = Chapter::Burrow.begin(None);
        game.pos = point(3.5, 4.5);
        for ant in &mut game.encounter.ants {
            ant.hp = 0;
        }
        game.loadout.grant(Tool::Resonator);
        game.loadout.grant(Tool::Repeater);
        game.loadout.grant(Tool::Riveter);
        game.loadout.ammo = 1;
        game.loadout.rivets = 1;
        game.loadout.tool = Tool::Resonator;
        game.step_player(&map, InputFrame { fire_press: true, ..InputFrame::default() });
        assert_eq!(game.loadout.ammo, 0);
        assert!(game.actions.pulse > 0.0 && game.actions.next_tool.is_none());
        for _ in 0..((PULSE_TIME + SWAP_TIME) / STEP).ceil() as usize + 2 {
            game.step_player(&map, InputFrame::default());
        }
        assert!(game.loadout.tool == Tool::Riveter);
        game.step_player(&map, InputFrame { fire_press: true, ..InputFrame::default() });
        assert_eq!(game.loadout.rivets, 0);
        assert!(game.actions.next_tool.is_none());
        for _ in 0..((RIVETER_COOLDOWN_TIME + SWAP_TIME) / STEP).ceil() as usize + 2 {
            game.step_player(&map, InputFrame::default());
        }
        assert!(game.loadout.tool == Tool::Tongue);
    }

    #[test]
    fn armor_absorbs_only_what_the_player_has_and_never_underflows() {
        let (mut hp, mut armor) = (100, 50);
        absorb_damage(&mut hp, &mut armor, 12);
        assert_eq!((hp, armor), (94, 44));
        absorb_damage(&mut hp, &mut armor, REGENT_ACID_DAMAGE);
        assert_eq!((hp, armor), (83, 34));
        let (mut hp, mut armor) = (100, 3);
        absorb_damage(&mut hp, &mut armor, 15);
        assert_eq!((hp, armor), (88, 0));
        absorb_damage(&mut hp, &mut armor, 15);
        assert_eq!((hp, armor), (73, 0));
        absorb_damage(&mut hp, &mut armor, 100);
        assert_eq!((hp, armor), (0, 0));
    }

    #[test]
    fn tongue_needs_close_range_and_cannot_attack_mid_recovery() {
        let map = crate::diagnostics::test_arena();
        let mut game = Chapter::Burrow.begin(None);
        for ant in &mut game.encounter.ants[1..] {
            ant.hp = 0;
        }
        let target = point(12.5, 10.2);
        game.encounter.ants[0] = Ant::new(target, AntKind::Worker);
        game.encounter.ants[0].active = true;
        game.angle = std::f32::consts::FRAC_PI_2;
        game.pos = point(12.5, target.y - TONGUE_REACH - 0.1);
        assert!(visible(&map, game.pos, target, game.core));
        let hp = game.encounter.ants[0].hp;
        game.attack(&map);
        assert_eq!(game.encounter.ants[0].hp, hp);
        game.tick_combat_timers(TONGUE_TIME + 0.001);
        game.pos = point(12.5, 9.5);
        game.attack(&map);
        game.tick_combat_timers(TONGUE_TIME - 0.01);
        game.attack(&map);
        assert_eq!(game.encounter.ants[0].hp, hp - TONGUE_DAMAGE);
        game.tick_combat_timers(0.02);
        game.attack(&map);
        assert_eq!(game.encounter.ants[0].hp, hp - 2 * TONGUE_DAMAGE);
    }

    #[test]
    fn regent_only_shatters_on_a_higher_force_impact() {
        let mut game = Chapter::Spillway.begin(None);
        let boss = game.encounter.ants.iter().position(|ant| ant.is_regent()).unwrap();
        game.encounter.ants[boss].hp = 1;
        game.apply_ant_damage(boss, 100, 1);
        assert!(game.encounter.ants[boss].death_slime && !game.encounter.ants[boss].shattered);
        game.apply_ant_damage(boss, 100, 1);
        assert!(!game.encounter.ants[boss].shattered);
        game.apply_ant_damage(boss, 100, 2);
        assert!(game.encounter.ants[boss].shattered && !game.encounter.ants[boss].death_slime);
        let pieces = |game: &Game| {
            game.encounter
                .blood
                .iter()
                .filter(|drop| drop.species == 4 && drop.pattern == 254)
                .map(|drop| drop.fragment)
                .collect::<Vec<_>>()
        };
        assert_eq!(pieces(&game), (1..=10).collect::<Vec<_>>());
        game.apply_ant_damage(boss, 100, 2);
        assert_eq!(pieces(&game).len(), 10);
        let map = game.chapter.layout();
        let standing = map.floor(game.pos);
        for _ in 0..120 {
            game.tick_combat_effects(&map, 1.0 / 60.0, standing);
        }
        assert!(game.encounter.blood.iter().filter(|drop| drop.pattern == 254).all(|drop| drop.landed));
        let mut game = Chapter::Spillway.begin(None);
        game.encounter.ants[boss].hp = 1;
        game.apply_ant_damage(boss, 100, 2);
        assert!(game.encounter.ants[boss].shattered);
    }

    #[test]
    fn repeater_uses_shared_cells_on_its_own_cadence() {
        let map = Chapter::Spillway.layout();
        let mut game = Chapter::Spillway.begin(None);
        assert!(!game.owns_tool(Tool::Repeater));
        assert!(game.cycled_tool(2).is_none());
        game.loadout.grant(Tool::Repeater);
        game.loadout.tool = Tool::Repeater;
        game.actions.pulse_cd = PULSE_COOLDOWN;
        let ammo = game.loadout.ammo;
        game.attack(&map);
        game.attack(&map);
        assert_eq!(game.loadout.ammo, ammo - 1);
        game.tick_combat_timers(0.17);
        game.attack(&map);
        assert_eq!(game.loadout.ammo, ammo - 2);
        assert!(game.actions.pulse_cd > 0.0);
    }

    #[test]
    fn repeater_deals_damage_on_each_shared_cell() {
        let map = Chapter::Burrow.layout();
        let mut game = Chapter::Burrow.begin(None);
        game.encounter.ants[0] = Ant::new(game.pos, AntKind::Guard);
        game.encounter.ants[0].active = true;
        game.angle = 0.0;
        game.encounter.ants[0].pos = point(game.pos.x + 1.5, game.pos.y);
        let hp = game.encounter.ants[0].hp;
        game.loadout.grant(Tool::Repeater);
        game.loadout.ammo = 2;
        game.loadout.tool = Tool::Repeater;
        game.attack(&map);
        assert_eq!((game.loadout.ammo, game.encounter.ants[0].hp), (1, hp - REPEATER_DAMAGE));
        game.tick_combat_timers(REPEATER_COOLDOWN);
        game.attack(&map);
        assert_eq!((game.loadout.ammo, game.encounter.ants[0].hp), (0, hp - 2 * REPEATER_DAMAGE));
        game.encounter.ants[0].hp = hp;
        game.loadout.tuned_repeater = true;
        game.loadout.ammo = 2;
        game.tick_combat_timers(REPEATER_COOLDOWN);
        game.attack(&map);
        game.attack(&map);
        assert_eq!((game.loadout.ammo, game.encounter.ants[0].hp), (1, hp - 17));
    }

    #[test]
    fn repeater_trades_cell_economy_and_range_for_sustained_damage() {
        static GEOMETRY: Geometry = Geometry::flat();
        let mut tiles = [[b'#'; W]; H];
        tiles[6][3..=17].fill(b'.');
        let map = Map::new(tiles, &GEOMETRY);
        let mut game = Chapter::Spillway.begin(None);
        for ant in &mut game.encounter.ants {
            ant.hp = 0;
        }
        game.loadout.grant(Tool::Repeater);
        game.loadout.ammo = 32;
        game.pos = point(5.5, 6.5);
        game.angle = 0.0;
        game.encounter.ants[0] = Ant::new(point(15.5, 6.5), AntKind::Worker);
        let mut repeat = game.clone();
        game.loadout.tool = Tool::Resonator;
        repeat.loadout.tool = Tool::Repeater;
        game.attack(&map);
        repeat.attack(&map);
        assert_eq!(game.encounter.ants[0].hp, WORKER_HP - PULSE_DAMAGE);
        assert_eq!(repeat.encounter.ants[0].hp, WORKER_HP);

        let measure = |mut game: Game| {
            game.encounter.ants[0] = Ant::new(point(10.5, 6.5), AntKind::Worker);
            game.loadout.ammo = 32;
            game.actions.pulse = 0.0;
            game.actions.pulse_cd = 0.0;
            game.actions.repeat_cd = 0.0;
            for frame in 0..60 {
                game.attack(&map);
                if game.encounter.ants[0].hp == 0 {
                    return (frame, 32 - game.loadout.ammo);
                }
                game.tick_combat_timers(crate::simulation::STEP);
            }
            panic!("the weapon could not kill a worker in its effective range");
        };
        let (pulse_frames, pulse_cells) = measure(game);
        let (repeat_frames, repeat_cells) = measure(repeat);
        assert!(repeat_frames < pulse_frames && repeat_cells > pulse_cells);
    }

    #[test]
    fn riveter_racks_on_the_pull_and_finishes_its_cooldown_after_the_pump() {
        let map = Chapter::Spillway.layout();
        let mut game = Chapter::Spillway.begin(None);
        game.loadout.grant(Tool::Riveter);
        game.loadout.tool = Tool::Riveter;
        let before = game.loadout.rivets;
        game.attack(&map);
        assert_eq!(game.loadout.rivets, before - 1);
        assert_eq!(game.actions.rivet_reload, RIVETER_COOLDOWN_TIME);
        game.sounds.sound = None;
        let rack_after = RIVETER_RELOAD_TIME * RIVETER_RACK_PROGRESS;
        game.tick_combat_timers(rack_after - 0.02);
        assert!(game.sounds.sound.is_none());
        game.tick_combat_timers(0.04);
        assert!(game.sounds.sound == Some(Sound::RivetRack));
        game.sounds.sound = None;
        game.tick_combat_timers(RIVETER_COOLDOWN_TIME - rack_after - 0.03);
        game.attack(&map);
        assert_eq!(game.loadout.rivets, before - 1);
        game.tick_combat_timers(0.02);
        assert!(game.sounds.sound.is_none());
        game.attack(&map);
        assert_eq!(game.loadout.rivets, before - 2);
    }

    #[test]
    fn swapping_allows_the_other_weapon_to_fire_on_its_own_timer() {
        let chapter = Chapter::Spillway;
        let map = chapter.layout();
        let mut game = chapter.begin(None);
        game.loadout.grant(Tool::Riveter);
        game.loadout.tool = Tool::Riveter;
        game.attack(&map);
        game.equip(Tool::Resonator);
        game.tick_combat_timers(SWAP_TIME + 0.01);
        let before = game.loadout.ammo;
        assert!(game.actions.rivet_reload > 0.0);
        game.attack(&map);
        assert_eq!(game.loadout.ammo, before - 1);
        assert_eq!(game.actions.pulse_cd, PULSE_COOLDOWN);
        game.equip(Tool::Riveter);
        game.tick_combat_timers(SWAP_TIME + 0.01);
        let rivets = game.loadout.rivets;
        game.attack(&map);
        assert_eq!(game.loadout.rivets, rivets);
        assert_eq!(game.actions.pulse_cd, 0.0);
    }

    #[test]
    fn held_fire_uses_the_expected_number_of_simulation_steps() {
        let chapter = Chapter::Spillway;
        let map = chapter.layout();
        for (tool, steps) in [(Tool::Resonator, 24), (Tool::Riveter, 63)] {
            let mut game = chapter.begin(None);
            game.loadout.grant(tool);
            game.loadout.tool = tool;
            game.attack(&map);
            let after_shot = (game.loadout.ammo, game.loadout.rivets);
            for step in 1..=steps {
                game.tick_combat_timers(crate::simulation::STEP);
                game.attack(&map);
                assert_eq!((game.loadout.ammo, game.loadout.rivets) == after_shot, step < steps);
            }
        }
    }
}
