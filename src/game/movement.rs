use super::*;

impl Game {
    pub(crate) fn walk_player(&mut self, map: &Map, dx: f32, dy: f32) {
        let ants = &self.encounter.ants;
        walk_blocked(map, &mut self.pos, dx, dy, self.core, &|from, next| {
            (self.chapter == Chapter::Burrow && body_blocks(from, next, burrow::hearth::SEAT, PLAYER_RADIUS + 0.29))
                || ants.iter().any(|ant| {
                    ant.active && ant.hp > 0 && body_blocks(from, next, ant.pos, PLAYER_RADIUS + ant.radius())
                })
        });
    }
    pub(crate) fn move_player(&mut self, map: &Map, forward: f32, side: f32, sprint: bool, dt: f32) {
        let (sin, cos) = self.angle.sin_cos();
        let speed = (if sprint { 5.6 } else { 3.7 }) / forward.hypot(side).max(1.0);
        let target = point((cos * forward - sin * side) * speed, (sin * forward + cos * side) * speed);
        let delta = point(target.x - self.motion.velocity.x, target.y - self.motion.velocity.y);
        let rate = if forward == 0.0 && side == 0.0 { 29.0 } else { 23.0 };
        let fraction = (rate * dt / delta.x.hypot(delta.y).max(0.0001)).min(1.0);
        self.motion.velocity.x += delta.x * fraction;
        self.motion.velocity.y += delta.y * fraction;
        let old = self.pos;
        let steps = (self.motion.velocity.x.hypot(self.motion.velocity.y) * dt / 0.11).ceil().max(1.0) as usize;
        let step = dt / steps as f32;
        for _ in 0..steps {
            let from = self.pos;
            self.walk_player(map, self.motion.velocity.x * step, self.motion.velocity.y * step);
            if (self.pos.x - from.x).abs() < 0.00001 {
                self.motion.velocity.x = 0.0;
            }
            if (self.pos.y - from.y).abs() < 0.00001 {
                self.motion.velocity.y = 0.0;
            }
        }
        self.update_gait(old, dt);
    }
    pub(crate) fn update_gait(&mut self, old: Point, dt: f32) {
        let dx = self.pos.x - old.x;
        let dy = self.pos.y - old.y;
        let distance = dx.hypot(dy);
        let speed = (distance / dt.max(0.001) / 5.6).min(1.0);
        let blend = 1.0 - (-dt * 13.0).exp();
        self.motion.gait += (speed - self.motion.gait) * blend;
        let sideways = (-dx * self.angle.sin() + dy * self.angle.cos()) / dt.max(0.001);
        self.motion.lean += ((sideways / 5.6).clamp(-1.0, 1.0) - self.motion.lean) * blend;
        self.motion.stride += distance;
        self.motion.stride = self.motion.stride.rem_euclid(1.52);
    }
}
