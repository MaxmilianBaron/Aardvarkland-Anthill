use super::*;

type Area = (usize, usize, usize, usize);

const WALL_GAP: usize = 3;
pub(super) const WAY_SIGN: u8 = b':';

pub(super) struct Wing {
    left: usize,
    right: usize,
    top: usize,
    depth: usize,
    lanes: usize,
    posts: usize,
    entry: (usize, usize),
    heads_east: bool,
    name: &'static str,
}

pub(super) const fn wing(chapter: Chapter) -> Wing {
    let (left, right, top, depth, lanes, posts, entry, heads_east, name) = match chapter {
        Chapter::Burrow => (27, 51, 65, 7, 3, 3, (29, 56), true, "Watch tunnels"),
        Chapter::Foundry => (4, 75, 113, 9, 3, 5, (65, 102), false, "Cooling flues"),
        Chapter::Roots => (25, 79, 111, 9, 3, 5, (29, 97), true, "Root aqueduct"),
        Chapter::Relay => (33, 97, 112, 9, 3, 5, (36, 100), true, "Signal conduit"),
        Chapter::Vault => (9, 215, 138, 10, 3, 10, (208, 131), false, "Pressure bypass"),
        Chapter::Spillway => (55, 146, 83, 9, 3, 7, (140, 58), false, "Lower flood race"),
        Chapter::Survey => (45, 130, 104, 8, 2, 6, (48, 98), true, "Survey return tunnels"),
    };
    Wing { left, right, top, depth, lanes, posts, entry, heads_east, name }
}

impl Wing {
    const fn lane_top(&self, lane: usize) -> usize {
        self.top + lane * (self.depth + WALL_GAP)
    }

    const fn east(&self, lane: usize) -> bool {
        self.heads_east == (lane % 2 == 0)
    }

    const fn lane(&self, lane: usize) -> Area {
        let y = self.lane_top(lane);
        (self.left, y, self.right, y + self.depth - 1)
    }

    const fn turn(&self, lane: usize) -> Area {
        let x = if self.east(lane) { self.right - 2 } else { self.left };
        let y = self.lane_top(lane) + self.depth - 1;
        (x, y, x + 2, y + WALL_GAP + 1)
    }

    const fn throat(&self) -> Area {
        let (x, y) = self.entry;
        (x, y, x, self.top)
    }

    const fn end_x(&self) -> usize {
        if self.east(self.lanes - 1) { self.right - 2 } else { self.left + 2 }
    }

    const fn bottom(&self) -> usize {
        self.lane_top(self.lanes - 1) + self.depth - 1
    }

    pub const fn terminal(&self) -> (usize, usize) {
        (self.end_x(), self.bottom())
    }

    pub const fn extent(&self) -> (usize, usize) { (self.right + 2, self.bottom() + 4) }

    const fn post_x(&self, lane: usize, post: usize) -> usize {
        let distance = (post + 1) * (self.right - self.left) / (self.posts + 1);
        if self.east(lane) { self.left + distance } else { self.right - distance }
    }

    pub const fn count(&self) -> usize { self.lanes * self.posts }
    pub const fn posts_per_lane(&self) -> usize { self.posts }

    pub const fn supply_count(&self) -> usize { self.lanes * 2 }

    pub fn landmark(&self) -> Landmark {
        Landmark { tile: (self.entry.0 as i32, self.top as i32 + 1), label: self.name }
    }

    pub const fn pickup(&self, index: usize) -> Pickup {
        let lane = index / 2;
        let x = self.post_x(lane, 0);
        let x = if self.east(lane) { x - 2 } else { x + 2 };
        let top = self.lane_top(lane);
        let (y, kind) = if index % 2 == 0 {
            (top + 1, PickupKind::Cells(48))
        } else {
            (top + 3, PickupKind::FirstAid(30))
        };
        Pickup::new(point(x as f32 + 0.5, y as f32 + 0.5), kind, 0.53, 0.58)
    }

    const fn spawn(&self, index: usize) -> Spawn {
        let lane = index / self.posts;
        let post = index % self.posts;
        let x = self.post_x(lane, post);
        let y = self.lane_top(lane) + if post % 2 == 0 { 2 } else { self.depth - 3 };
        let pos = point(x as f32 + 0.5, y as f32 + 0.5);
        match (lane + post) % 4 {
            0 => Spawn::spitter(pos, Activation::Nearby),
            1 => Spawn::worker(pos, Activation::Buried),
            2 => Spawn::guard(pos, Activation::Nearby),
            _ => Spawn::worker(pos, Activation::Nearby),
        }
    }

    fn fill(&self, tiles: &mut world::Tiles) {
        paint(tiles, self.throat(), b'.');
        for lane in 0..self.lanes {
            paint(tiles, self.lane(lane), b'.');
            if lane + 1 < self.lanes {
                let (left, _, right, _) = self.turn(lane);
                paint(tiles, self.turn(lane), b'.');
                let marker = if self.east(lane) { left - 1 } else { right + 1 };
                tiles[self.lane_top(lane) + self.depth][marker] = WAY_SIGN;
            }
            let top = self.lane_top(lane);
            for post in 0..self.posts {
                let x = self.post_x(lane, post);
                let cover_x = if self.east(lane) { x + 2 } else { x - 2 };
                let (wall_y, y0, y1) = if post % 2 == 0 {
                    (top - 1, top, top + self.depth / 2 - 1)
                } else {
                    (top + self.depth, top + self.depth / 2 + 1, top + self.depth - 1)
                };
                paint(tiles, (cover_x, y0, cover_x, y1), b'M');
                tiles[wall_y][x] = b'I';
            }
        }
    }

    const fn geometry(&self, mut geometry: Geometry) -> Geometry {
        geometry = geometry.ceiling_region(self.throat(), 1.64);
        let mut lane = 0;
        while lane < self.lanes {
            let roof = if lane == 1 { 1.72 } else { 2.24 };
            geometry = geometry.ceiling_region(self.lane(lane), roof);
            if lane + 1 < self.lanes {
                geometry = geometry.ceiling_region(self.turn(lane), 1.64);
            }
            lane += 1;
        }
        geometry
    }
}

fn paint(tiles: &mut world::Tiles, (left, top, right, bottom): Area, material: u8) {
    for row in &mut tiles[top..=bottom] {
        row[left..=right].fill(material);
    }
}

// These panels extend the existing red route after its story objective.
pub(super) const AMBER_SHORTCUT: &[(usize, usize)] = &[(34, 18), (35, 18), (36, 18)];
const ROOT_WING: Wing = wing(Chapter::Roots);
pub(super) const SURVEY_BRANCH: (usize, usize) = (ROOT_WING.end_x() - 2, ROOT_WING.bottom() + 1);
pub(super) const SURVEY_BRANCH_STAND: Point =
    point(SURVEY_BRANCH.0 as f32 + 0.5, SURVEY_BRANCH.1 as f32 - 0.5);

pub(super) fn fit(chapter: Chapter, tiles: &mut world::Tiles) {
    wing(chapter).fill(tiles);
    if chapter == Chapter::BURROW {
        paint(tiles, (34, 13, 36, 34), b'.');
        paint(tiles, (24, 34, 36, 36), b'.');
        for &(x, y) in AMBER_SHORTCUT { tiles[y][x] = b'D'; }
    }
    if chapter == Chapter::ROOTS {
        tiles[SURVEY_BRANCH.1][SURVEY_BRANCH.0] = b'R';
    }
}

pub(super) const fn geometry(chapter: Chapter, base: Geometry) -> Geometry {
    let base = wing(chapter).geometry(base);
    if matches!(chapter, Chapter::Burrow) {
        base.ceiling_region((34, 13, 36, 34), 1.76)
            .ceiling_region((24, 34, 36, 36), 1.76)
    } else {
        base
    }
}

pub(super) const fn spawns<const N: usize>(chapter: Chapter, base: &[Spawn]) -> [Spawn; N] {
    let wing = wing(chapter);
    assert!(N == base.len() + wing.count());
    let mut result = [wing.spawn(0); N];
    let mut i = 0;
    while i < N {
        result[i] = if i < base.len() { base[i] } else { wing.spawn(i - base.len()) };
        i += 1;
    }
    result
}

pub(super) const fn pickups<const N: usize>(chapter: Chapter, base: &[Pickup]) -> [Pickup; N] {
    let wing = wing(chapter);
    assert!(N == base.len() + wing.supply_count() + 2);
    let mut result = [wing.pickup(0); N];
    let mut i = 0;
    while i < base.len() {
        result[i] = base[i];
        i += 1;
    }
    let store = ancient_burrow::store_pickups(chapter);
    result[i] = store[0];
    result[i + 1] = store[1];
    i += 2;
    let first = i;
    while i < N {
        result[i] = wing.pickup(i - first);
        i += 1;
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn amber_red_control_opens_a_shorter_route_to_the_descent() {
        let chapter = Chapter::BURROW;
        let map = chapter.layout();
        let mut game = chapter.begin(None);
        let plan = sectors::plan(chapter);
        let lever = &plan.links[2];
        game.pos = lever.stand;
        game.angle = 0.0;
        game.map_progress.sector_gates = [OPEN_TIME, OPEN_TIME, 0.0];

        game.use_control(&game.level(&map));
        assert_eq!(game.map_progress.door, 0.0, "Shortcut requires the core");

        game.core = true;
        game.map_progress.core_gate = OPEN_TIME;
        game.use_control(&game.level(&map));
        assert!(game.map_progress.door > 0.0);
        game.tick_world(&game.level(&map), OPEN_TIME);
        let open = game.level(&map);
        let direct = route(&open, lever.stand, plan.exit.stand, true);
        let mut old = open;
        for &(x, y) in AMBER_SHORTCUT { old[y][x] = b'#'; }
        let via_workshop = route(&old, lever.stand, plan.exit.stand, true);
        assert!(!direct.is_empty() && !via_workshop.is_empty());
        assert!(direct.len() + 10 < via_workshop.len(), "Expected a useful shortcut, got {} vs {}", direct.len(), via_workshop.len());
    }
}
