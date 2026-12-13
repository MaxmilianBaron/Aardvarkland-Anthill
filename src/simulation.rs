use super::{audio::Sound, automap, combat::Tool, world::Map, Game};
use crate::{distance, linear_campaign, visible};
use std::time::Duration;

pub(super) const TICK: Duration = Duration::from_nanos(16_666_667);
pub(super) const STEP: f32 = 1.0 / 60.0;

// A backlog is bounded on long stalls so rendering can resume promptly.
#[derive(Default)]
pub(super) struct SimClock {
    debt: Duration,
}

impl SimClock {
    pub fn advance(&mut self, elapsed: Duration) -> usize {
        self.debt = (self.debt + elapsed.min(TICK * 8)).min(TICK * 8);
        let count = (self.debt.as_nanos() / TICK.as_nanos()) as u32;
        self.debt -= TICK * count;
        count as usize
    }
}

#[derive(Default)]
pub(super) struct InputFrame {
    pub forward: f32,
    pub strafe: f32,
    pub turn: f32,
    pub mouse_turn: f32,
    pub sprint: bool,
    pub equip: Option<Tool>,
    pub interact: bool,
    pub fire_press: bool,
    pub fire_hold: bool,
}

impl InputFrame {
    pub fn take_tick(&mut self) -> Self {
        Self {
            forward: self.forward,
            strafe: self.strafe,
            turn: self.turn,
            sprint: self.sprint,
            fire_hold: self.fire_hold,
            mouse_turn: std::mem::take(&mut self.mouse_turn),
            equip: self.equip.take(),
            interact: std::mem::take(&mut self.interact),
            fire_press: std::mem::take(&mut self.fire_press),
        }
    }
}

impl Game {
    // Approaching with forward still held should not close a panel or walk past it.
    fn read_instrument(&mut self, input: &InputFrame) -> bool {
        let back = input.forward < -0.1;
        let axis = (input.turn + input.strafe).clamp(-1.0, 1.0);
        let progress = &mut self.map_progress;
        if let Some(selected) = progress.workshop.selected {
            if back {
                progress.workshop.close();
            } else {
                progress.workshop.choose(axis, input.mouse_turn);
                if input.interact {
                    self.workshop_input(selected);
                }
            }
        } else if progress.pumps.active {
            if back {
                progress.pumps.close();
            } else {
                progress.pumps.select(axis, input.mouse_turn);
                if input.interact {
                    self.operate_pump(linear_campaign::pumps::Bank::Meter);
                }
            }
        } else if progress.tuner.active() {
            if back {
                progress.tuner.close();
            } else {
                progress.tuner.turn(axis * STEP * 0.42 + input.mouse_turn * 0.28);
                if input.interact {
                    self.lock_transmitter();
                }
            }
        } else if let Some(reading) = progress.reading {
            if back || !reading.in_range(self.pos) {
                progress.reading = None;
            } else {
                self.angle = (self.angle + input.mouse_turn + axis * STEP * 1.55).rem_euclid(std::f32::consts::TAU);
                if input.interact {
                    self.log_bearing(reading);
                }
            }
        } else {
            return false;
        }
        true
    }

    pub(super) fn step_player(&mut self, base: &Map, input: InputFrame) {
        if self.finished || self.loadout.hp == 0 {
            return;
        }
        if input.interact || self.is_resting() {
            self.actions.fire_buffer = 0;
        }
        if self.is_resting() {
            self.step_rest(input.interact);
            return;
        }
        let level = self.level(base);
        if self.read_instrument(&input) {
            self.actions.fire_buffer = 0;
            self.finish_step(&level, STEP);
            return;
        }
        self.angle = (self.angle + input.mouse_turn + input.turn * STEP * 2.0).rem_euclid(std::f32::consts::TAU);
        self.move_player(&level, input.forward, input.strafe, input.sprint, STEP);
        if input.interact && self.sit_by_hearth(&level) {
            return;
        }
        if let Some(tool) = input.equip {
            self.equip(tool);
        }
        if input.interact {
            let reheat = input.sprint
                && self.chapter == crate::Chapter::Foundry
                && linear_campaign::vest_foundry::facing(
                    self,
                    crate::trace(&level, self.pos, self.angle.cos(), self.angle.sin(), self.core, |_, _, _| {}),
                )
                && self.map_progress.vest_job.retry(self.time);
            if reheat {
                self.sounds.sound = Some(Sound::Mechanism);
            } else {
                self.use_control(&level);
            }
            if self.finished {
                return;
            }
        }
        let panel = self.map_progress.workshop.selected.is_some()
            || self.map_progress.pumps.active
            || self.map_progress.tuner.active()
            || self.map_progress.reading.is_some();
        if panel || self.actions.swap > 0.0 || !self.has_ammo(self.loadout.tool) {
            self.actions.fire_buffer = 0;
        } else {
            // Remember one tap for up to five ticks. Holding fire never queues an extra shot.
            if input.fire_press {
                self.actions.fire_buffer = 6;
            }
            if input.fire_hold || self.actions.fire_buffer > 0 {
                self.attack(&level);
                self.actions.fire_buffer = self.actions.fire_buffer.saturating_sub(1);
            }
        }
        self.finish_step(&level, STEP);
        self.equip_loaded_weapon();
    }

    pub(super) fn finish_step(&mut self, level: &Map, dt: f32) {
        if self.finished {
            return;
        }
        self.tick_world(level, dt);
        if self.loadout.hp > 0 {
            self.objective();
            self.finish_workshop_job();
            self.map_progress.vest_job.tick(self.time);
            self.map_progress.tuner.advance(dt);
            if let Some(reading) = &mut self.map_progress.reading {
                reading.listen(self.angle, dt);
            }
        }
    }

    pub(super) fn tick_world(&mut self, map: &Map, dt: f32) {
        let hp_before = self.loadout.hp;
        automap::survey(map, &mut self.survey, self.pos, self.angle, self.core);
        if self.loadout.hp > 0 && !self.finished {
            self.time += dt;
        }
        if self.inscription_at.is_none() {
            let mark = linear_campaign::mission(self.chapter).inscription;
            if distance(self.pos, mark) < 3.0 && visible(map, self.pos, mark, self.core) {
                self.inscription_at = Some(self.time);
            }
        }
        if self.map_progress.reading.is_some_and(|r| !r.in_range(self.pos)) {
            self.map_progress.reading = None;
        }
        self.tick_combat_timers(dt);
        let standing = self.tick_movers(map, dt);
        // Move existing projectiles before enemies can launch new ones.
        self.tick_combat_effects(map, dt, standing);
        self.map_progress.tick_secrets(self.chapter.definition(), dt);
        self.tick_enemies(map, dt);
        if self.loadout.hp < hp_before {
            self.sounds.player_sound = Some(Sound::Aardvark(self.loadout.hp == 0));
        }
    }

    fn tick_movers(&mut self, map: &Map, dt: f32) -> f32 {
        let unlock = if self.chapter == crate::Chapter::Relay {
            self.map_progress.relay_crystal_at.is_some()
        } else {
            self.core
        };
        self.map_progress.tick_doors(self.chapter.definition(), unlock, dt);
        let standing = map.floor(self.pos);
        self.motion.view_floor += (standing - self.motion.view_floor) * (dt * 12.0).min(1.0);
        standing
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map_progress::OPEN_TIME;
    use crate::maps::Chapter;
    use crate::{checkpoint::Checkpoint, combat::Acid, point, sectors};
    #[test]
    fn tap_near_recovery_fires_once_and_never_carries_over_a_swap() {
        let map = Chapter::Foundry.layout();
        let mut g = Chapter::Foundry.begin(None);
        let ammo = g.loadout.ammo;
        let tap = || InputFrame { fire_press: true, ..Default::default() };
        g.actions.pulse_cd = 3.0 * STEP;
        g.step_player(&map, tap());
        assert_eq!(g.loadout.ammo, ammo);
        for _ in 0..28 {
            g.step_player(&map, InputFrame::default());
        }
        assert_eq!(g.loadout.ammo, ammo - 1);
        g.actions.pulse_cd = 8.0 * STEP;
        g.step_player(&map, tap());
        for _ in 0..11 {
            g.step_player(&map, InputFrame::default());
        }
        assert_eq!(g.loadout.ammo, ammo - 1);
        g.actions.pulse_cd = 2.0 * STEP;
        g.step_player(&map, tap());
        g.step_player(&map, InputFrame { equip: Some(Tool::Tongue), ..Default::default() });
        assert_eq!(g.actions.fire_buffer, 0);
    }

    #[test]
    fn twenty_hz_and_sixty_hz_drive_the_same_simulation() {
        let map = Chapter::Burrow.layout();
        let simulate = |frames, elapsed| {
            let mut clock = SimClock::default();
            let mut game = Game::new();
            for _ in 0..frames {
                for _ in 0..clock.advance(elapsed) {
                    game.step_player(&map, InputFrame { forward: 1.0, ..InputFrame::default() });
                }
            }
            game
        };
        let slow = simulate(20, TICK * 3);
        let fast = simulate(60, TICK);
        assert_eq!(slow.pos, fast.pos);
        assert_eq!(slow.time, fast.time);
        assert_eq!(slow.loadout.hp, fast.loadout.hp);
        assert_eq!(SimClock::default().advance(Duration::from_secs(2)), 8);
    }

    #[test]
    fn edge_actions_only_apply_on_the_first_catch_up_tick() {
        let mut input = InputFrame {
            mouse_turn: 0.4,
            equip: Some(Tool::Resonator),
            interact: true,
            fire_press: true,
            fire_hold: true,
            ..InputFrame::default()
        };
        let first = input.take_tick();
        assert!(first.interact && first.fire_press && first.fire_hold && first.equip.is_some());
        assert_eq!(first.mouse_turn, 0.4);
        let next = input.take_tick();
        assert!(!next.interact && !next.fire_press && next.fire_hold && next.equip.is_none());
        assert_eq!(next.mouse_turn, 0.0);
    }

    #[test]
    fn accepting_the_exit_precedes_a_lethal_projectile_and_keeps_the_checkpoint_loadable() -> std::io::Result<()> {
        let chapter = Chapter::Burrow;
        let map = chapter.layout();
        let mut game = chapter.begin(None);
        game.pos = sectors::plan(chapter).exit.stand;
        let (x, y) = sectors::plan(chapter).exit.panel;
        game.angle = (y as f32 + 0.5 - game.pos.y).atan2(x as f32 + 0.5 - game.pos.x);
        game.core = true;
        game.map_progress.core_gate = OPEN_TIME;
        game.map_progress.door = OPEN_TIME;
        game.map_progress.sector_gates = [OPEN_TIME; 3];
        game.loadout.hp = 1;
        for ant in &mut game.encounter.ants {
            ant.hp = 0;
        }
        let from = point(game.pos.x - 0.1, game.pos.y);
        game.encounter.acid.push(Acid::new(&map, from, game.pos));

        let mut waiting = game.clone();
        waiting.step_player(&map, InputFrame::default());
        assert_eq!(waiting.loadout.hp, 0);

        game.step_player(&map, InputFrame { interact: true, fire_press: true, ..InputFrame::default() });
        assert!(game.finished);
        assert_eq!(game.loadout.hp, 1);
        assert_eq!(game.actions.tongue, 0.0);
        assert!(!game.encounter.acid[0].splash);

        let next = game.next_chapter().unwrap().begin(Some(&game));
        let checkpoint = Checkpoint::after_exit(&game, Some(&next));
        let dir = std::env::temp_dir().join(format!("anthill-exit-{}", crate::file_store::nonce()));
        std::fs::create_dir(&dir)?;
        let path = dir.join("campaign-v1.txt");
        checkpoint.write(&path)?;
        let restored = Checkpoint::load(&path)?.and_then(Checkpoint::resume).unwrap();
        assert_eq!(restored.chapter, Chapter::Foundry);
        assert_eq!(restored.loadout.hp, 1);
        std::fs::remove_dir_all(dir)
    }
}
