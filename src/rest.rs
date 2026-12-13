use std::f32::consts::{PI, TAU};

use super::{burrow::hearth, point, simulation::STEP, visible, Chapter, Game, Map, Point};

const TRANSITION_TICKS: u8 = 22;
pub(super) const SEATED_CAMERA_DROP: f32 = 0.22;

#[derive(Clone, Copy)]
pub(super) struct ChairRest {
    position: Point,
    angle: f32,
    ticks: u8,
    rising: bool,
}

impl ChairRest {
    fn blend(self) -> f32 {
        let progress = f32::from(self.ticks) / f32::from(TRANSITION_TICKS);
        progress * progress * (3.0 - 2.0 * progress)
    }
}

impl Game {
    pub(super) fn is_resting(&self) -> bool {
        self.chair_rest.is_some()
    }

    pub(super) fn hearth_time(&self) -> f32 {
        self.time + self.rest_elapsed
    }

    pub(super) fn rest_camera_drop(&self) -> f32 {
        self.chair_rest.map_or(0.0, |rest| SEATED_CAMERA_DROP * rest.blend())
    }

    pub(super) fn facing_hearth_chair(&self, map: &Map) -> bool {
        if self.chapter != Chapter::Burrow || self.finished || self.loadout.hp == 0 {
            return false;
        }
        let dx = hearth::SEAT.x - self.pos.x;
        let dy = hearth::SEAT.y - self.pos.y;
        let range = dx.hypot(dy);
        range <= 1.15
            && dx * self.angle.cos() + dy * self.angle.sin() >= range * 0.72
            && visible(map, self.pos, hearth::SEAT, self.core)
    }

    pub(super) fn sit_by_hearth(&mut self, map: &Map) -> bool {
        if !self.facing_hearth_chair(map) {
            return false;
        }
        self.chair_rest = Some(ChairRest { position: self.pos, angle: self.angle, ticks: 0, rising: false });
        self.motion.velocity = point(0.0, 0.0);
        self.motion.gait = 0.0;
        self.motion.lean = 0.0;
        true
    }

    pub(super) fn step_rest(&mut self, resume_pressed: bool) {
        let Some(mut rest) = self.chair_rest else { return };
        self.rest_elapsed += STEP;
        rest.rising |= resume_pressed;
        rest.ticks = if rest.rising { rest.ticks.saturating_sub(1) } else { (rest.ticks + 1).min(TRANSITION_TICKS) };

        let blend = rest.blend();
        let turn = (hearth::ANGLE - rest.angle + PI).rem_euclid(TAU) - PI;
        self.pos = point(
            rest.position.x + (hearth::SEAT.x - rest.position.x) * blend,
            rest.position.y + (hearth::SEAT.y - rest.position.y) * blend,
        );
        self.angle = (rest.angle + turn * blend).rem_euclid(TAU);
        self.chair_rest = (!rest.rising || rest.ticks > 0).then_some(rest);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{simulation::InputFrame, Tool};

    #[test]
    fn chair_pauses_combat_and_returns_to_the_approach_without_consuming_ammo() {
        let map = Chapter::Burrow.layout();
        let mut game = Game::new();
        let interact = || InputFrame { interact: true, ..InputFrame::default() };
        game.step_player(&map, interact());
        assert!(!game.is_resting());

        let approach = point(hearth::SEAT.x - 0.9, hearth::SEAT.y);
        game.pos = approach;
        game.angle = PI;
        assert!(!game.facing_hearth_chair(&map));
        game.angle = hearth::ANGLE;
        game.loadout.grant(Tool::Resonator);
        game.loadout.tool = Tool::Resonator;
        game.loadout.ammo = 12;
        let ammo = game.loadout.ammo;
        let time = game.time;
        game.step_player(&map, interact());
        assert!(game.is_resting());
        for _ in 0..TRANSITION_TICKS + 8 {
            game.step_player(
                &map,
                InputFrame {
                    forward: 1.0,
                    mouse_turn: 1.5,
                    fire_hold: true,
                    equip: Some(Tool::Tongue),
                    ..InputFrame::default()
                },
            );
        }
        assert_eq!(game.pos, hearth::SEAT);
        assert_eq!(game.angle, hearth::ANGLE);
        assert_eq!(game.time, time);
        assert!(game.hearth_time() > time);
        assert!(game.rest_camera_drop() > 0.2);
        assert_eq!(game.loadout.ammo, ammo);
        assert_eq!(game.loadout.tool, Tool::Resonator);
        game.step_player(&map, interact());
        for _ in 0..TRANSITION_TICKS {
            game.step_player(&map, InputFrame::default());
        }
        assert!(!game.is_resting());
        assert_eq!(game.pos, approach);
        assert_eq!(game.rest_camera_drop(), 0.0);
        game.step_player(&map, InputFrame { fire_press: true, ..InputFrame::default() });
        assert_eq!(game.loadout.ammo, ammo - 1);
    }
}
