//! Movement, detours and aiming for a single enemy.
use super::*;

impl Ant {
    pub(super) fn step_toward(
        &mut self,
        map: &Map,
        target: Point,
        dt: f32,
        core: bool,
        blocked: &impl Fn(Point, Point) -> bool,
    ) -> bool {
        let delta = point(target.x - self.pos.x, target.y - self.pos.y);
        let length = delta.x.hypot(delta.y);
        let speed = match self.kind {
            AntKind::Worker => WORKER_WALK_SPEED,
            AntKind::Guard | AntKind::Warden => 3.10,
            AntKind::Spitter => 2.45,
            AntKind::Regent => 2.55,
        };
        let fraction = (dt * speed / length.max(0.001)).min(1.0);
        let before = self.pos;
        walk_blocked(map, &mut self.pos, delta.x * fraction, delta.y * fraction, core, blocked);
        if distance(before, self.pos) <= 0.001 {
            return false;
        }
        self.heading = (self.pos.y - before.y).atan2(self.pos.x - before.x);
        self.step += dt * 13.0;
        self.moving = true;
        true
    }

    pub(super) fn leave_flank(&mut self) {
        self.combat_position = None;
        self.flank_step = None;
        self.repath = 0.0;
    }

    pub(super) fn move_to_combat_position(
        &mut self,
        map: &Map,
        target: Point,
        dt: f32,
        core: bool,
        slot: usize,
        blocked: &impl Fn(Point, Point) -> bool,
        occupied: &impl Fn(Point) -> bool,
    ) -> bool {
        // The player may have left the original lane. Reconsider using only the
        // last observed position, without searching for a fresh path every tick.
        if self.rethink == 0.0 {
            if let Some(goal) = self.combat_position {
                let range = distance(goal, target);
                let useful = if self.is_spitter() { 1.8..8.25 } else { 0.8..3.25 };
                if !useful.contains(&range) || !visible(map, goal, target, core) || occupied(goal) {
                    self.leave_flank();
                } else {
                    self.rethink = 0.4;
                }
            }
        }
        if self.combat_position.is_none() && self.rethink == 0.0 {
            self.combat_position = combat_position(map, self.pos, target, core, self.is_spitter(), slot, occupied);
            self.rethink = 1.20;
            self.flank_step = None;
            self.repath = 0.0;
        }
        let Some(destination) = self.combat_position else {
            return false;
        };
        if distance(self.pos, destination) < 0.20 {
            self.leave_flank();
            self.rethink = 1.35;
            return false;
        }
        if self.flank_step.is_none() && self.repath == 0.0 {
            self.flank_step = next_open_step(map, self.pos, destination, core, blocked);
            self.repath = 0.20;
        }
        let Some(waypoint) = self.flank_step else {
            return false;
        };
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

pub(super) fn next_open_step(
    map: &Map,
    from: Point,
    target: Point,
    core: bool,
    blocked: &impl Fn(Point, Point) -> bool,
) -> Option<Point> {
    let obstructed = |a: Point, b: Point| {
        let mid = point((a.x + b.x) * 0.5, (a.y + b.y) * 0.5);
        blocked(a, mid) || blocked(mid, b)
    };
    if (from.x.floor(), from.y.floor()) == (target.x.floor(), target.y.floor()) {
        return (!obstructed(from, target)).then_some(target);
    }
    let path = route(map, from, target, core);
    let first = *path.first()?;
    if !obstructed(from, first) {
        return Some(first);
    }
    // Rejoin the static route beyond a blocking body. Keep this local to the congestion.
    let mut visited = TileSet::empty();
    visited.insert(from.x as i32, from.y as i32);
    let mut queue = VecDeque::from([(from, None, 0)]);
    while let Some((at, initial, steps)) = queue.pop_front() {
        if steps == 7 {
            continue;
        }
        let (x, y) = (at.x as i32, at.y as i32);
        for (nx, ny) in [(x + 1, y), (x - 1, y), (x, y + 1), (x, y - 1)] {
            let next = point(nx as f32 + 0.5, ny as f32 + 0.5);
            if solid(map, nx, ny, core) || visited.contains(nx, ny) || !map.legal_step(at, next) || obstructed(at, next)
            {
                continue;
            }
            let step = initial.unwrap_or(next);
            if path.iter().take(7).any(|&waypoint| waypoint == next) {
                return Some(step);
            }
            visited.insert(nx, ny);
            queue.push_back((next, Some(step), steps + 1));
        }
    }
    None
}

// Commit to a point at the start of the tell. Only lead visible lateral movement,
// never a hidden destination or a runner who has already changed direction.
pub(super) fn spit_aim(map: &Map, from: Point, player: Point, velocity: Point, core: bool) -> Point {
    let d = distance(from, player).max(0.01);
    let tangent = point((from.y - player.y) / d, (player.x - from.x) / d);
    let lateral = velocity.x * tangent.x + velocity.y * tangent.y;
    let lead = (lateral * 0.19).clamp(-0.74, 0.74);
    let aim = point(player.x + tangent.x * lead, player.y + tangent.y * lead);
    if lead.abs() > 0.08
        && crate::clear(map, aim, core)
        && map.legal_step(player, aim)
        && visible(map, from, aim, core)
        && visible(map, player, aim, core)
    {
        aim
    } else {
        player
    }
}

pub(super) fn blocks_volley(from: Point, target: Point, ally: &Ant) -> bool {
    if ally.emergence > 0.0 {
        return false;
    }
    let dx = target.x - from.x;
    let dy = target.y - from.y;
    let ax = ally.pos.x - from.x;
    let ay = ally.pos.y - from.y;
    let along = ax * dx + ay * dy;
    let length2 = dx * dx + dy * dy;
    along > 0.0 && along < length2 && (ax * dy - ay * dx).powi(2) < (ally.radius() + 0.09).powi(2) * length2
}

fn combat_position(
    map: &Map,
    from: Point,
    target: Point,
    core: bool,
    spitter: bool,
    slot: usize,
    occupied: &impl Fn(Point) -> bool,
) -> Option<Point> {
    let start = (from.x as i32, from.y as i32);
    let mut seen = TileSet::empty();
    seen.insert(start.0, start.1);
    let mut queue = VecDeque::from([(start, 0)]);
    let facing = point(target.x - from.x, target.y - from.y);
    let distance_to_target = facing.x.hypot(facing.y).max(0.1);
    let preference = if (slot ^ (slot >> 1)) & 1 == 0 { 1.0 } else { -1.0 };
    let mut best = None::<(f32, Point)>;
    while let Some(((x, y), steps)) = queue.pop_front() {
        let candidate = point(x as f32 + 0.5, y as f32 + 0.5);
        let range = distance(candidate, target);
        let lateral = ((candidate.x - from.x) * facing.y - (candidate.y - from.y) * facing.x) / distance_to_target;
        let range_ok = if spitter { (2.85..5.75).contains(&range) } else { (1.05..2.85).contains(&range) };
        if steps > 0
            && range_ok
            && lateral.abs() >= 0.68
            && visible(map, candidate, target, core)
            && !occupied(candidate)
        {
            let ideal = if spitter { 4.2 } else { 1.65 };
            let score = lateral.abs().min(2.6) * 0.82 - (range - ideal).abs() * 0.8 - steps as f32 * 0.30
                + lateral.signum() * preference * 0.45;
            if best.is_none_or(|(old, _)| score > old) {
                best = Some((score, candidate));
            }
        }
        if steps == 11 {
            continue;
        }
        for (nx, ny) in [(x + 1, y), (x - 1, y), (x, y + 1), (x, y - 1)] {
            if solid(map, nx, ny, core) || !map.legal_step(candidate, point(nx as f32 + 0.5, ny as f32 + 0.5)) {
                continue;
            }
            if seen.insert(nx, ny) {
                queue.push_back(((nx, ny), steps + 1));
            }
        }
    }
    best.map(|(_, position)| position)
}
