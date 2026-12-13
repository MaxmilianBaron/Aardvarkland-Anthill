use super::*;
use std::cell::RefCell;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{mpsc, Arc, OnceLock};

mod columns;
mod materials;

const RAY_HEIGHT: usize = HEIGHT;
const PROP_ALPHA: u8 = 225;
const PICKUP_SPRITES: usize = 14;
const FIREWOOD_SLOT: usize = PICKUP_SPRITES + burrow::hearth::CHAIR_VIEWS;
const FALLEN_LAMP_SLOT: usize = FIREWOOD_SLOT + 1;
const PROP_SPRITES: usize = FALLEN_LAMP_SLOT + 1;

struct SpriteBounds {
    left: usize,
    right: usize,
    bottom: usize,
    top: usize,
    base_left: usize,
    base_right: usize,
}
impl SpriteBounds {
    fn get(sprite: PickupSprite) -> &'static Self {
        static BOUNDS: [OnceLock<SpriteBounds>; PROP_SPRITES] = [const { OnceLock::new() }; PROP_SPRITES];
        BOUNDS[sprite.bounds_slot].get_or_init(|| {
            let edge = sprite.edge;
            let mut bounds = Self { left: edge, right: 0, bottom: 0, top: edge, base_left: edge, base_right: 0 };
            let image = sprite.pixels.chunks_exact(4);
            for (i, pixel) in image.clone().enumerate() {
                if pixel[3] < PROP_ALPHA {
                    continue;
                }
                let (x, y) = (i % edge, i / edge);
                bounds.left = bounds.left.min(x);
                bounds.right = bounds.right.max(x + 1);
                bounds.top = bounds.top.min(y);
                bounds.bottom = bounds.bottom.max(y + 1);
            }
            // Use the resting edge so an off-centre handle or barrel cannot shift the pedestal off its anchor.
            let base = bounds.bottom.saturating_sub(edge / 32) * edge;
            for (i, pixel) in image.enumerate().skip(base) {
                if pixel[3] < PROP_ALPHA {
                    continue;
                }
                let x = i % edge;
                bounds.base_left = bounds.base_left.min(x);
                bounds.base_right = bounds.base_right.max(x + 1);
            }
            bounds
        })
    }

    fn anchor(&self) -> f32 {
        (self.base_left + self.base_right) as f32 * 0.5
    }

    fn contact_radius(&self, size: f32, edge: usize) -> f32 {
        (self.base_right - self.base_left) as f32 * size * 0.45 / edge as f32
    }
}

// A pickup faces the camera. Its widest visible side can rotate toward any wall.
pub(super) fn pickup_extent(pickup: &Pickup) -> (f32, f32) {
    let sprite = pickup.kind.sprite();
    let b = SpriteBounds::get(sprite);
    let texel = pickup.size * sprite.scale / sprite.edge as f32;
    let radius = (b.anchor() - b.left as f32).max(b.right as f32 - b.anchor());
    (radius * texel, (b.bottom - b.top) as f32 * texel)
}

fn pickup_pixels(sprite: PickupSprite, scale: f32) -> (&'static [u8], usize) {
    static FILTERED: [OnceLock<mipmap::Pyramid>; PICKUP_SPRITES] = [const { OnceLock::new() }; PICKUP_SPRITES];
    if sprite.bounds_slot >= PICKUP_SPRITES || scale >= 0.70 {
        return (sprite.pixels, 0);
    }
    let mips = FILTERED[sprite.bounds_slot]
        .get_or_init(|| mipmap::Pyramid::new(sprite.pixels, sprite.edge, 4, Some(PROP_ALPHA)));
    let mut shift = 1;
    while shift < 4 && scale * ((1 << shift) as f32) < 0.70 {
        shift += 1;
    }
    (mips.level(shift), shift)
}

struct ProjectedProp {
    pos: Point,
    x: f32,
    depth: f32,
    ground: f32,
    texel_scale: f32,
    contact_radius: f32,
    room_glow: u32,
    pixels: &'static [u8],
    edge: usize,
    mip_shift: usize,
    bounds: &'static SpriteBounds,
    mirror: bool,
}

struct FloorStain {
    pos: Point,
    ground: f32,
    radius: f32,
    slime: Option<usize>,
}
impl FloorStain {
    fn sample(&self, dx: f32, dy: f32) -> Option<(u32, u32)> {
        let (u, v) = (dx / self.radius, dy / (self.radius * 0.86));
        if self.slime == Some(4) {
            let (x, y) = ((u * 62.0 + 64.0) as i32, (v * 62.0 + 64.0) as i32);
            if !(0..128).contains(&x) || !(0..128).contains(&y) {
                return None;
            }
            let sheet = include_bytes!("../assets/flood-regent-debris.bgra");
            let i = ((10 * 128 + y as usize) * 128 + x as usize) * 4;
            return (sheet[i + 3] >= 150)
                .then(|| (rgb(sheet[i + 2] as u32, sheet[i + 1] as u32, sheet[i] as u32), 215));
        }
        let q = u * u + v * v;
        if q >= 0.83 + (u * 17.0 + v * 15.0).sin() * 0.13 {
            return None;
        }
        let color = match self.slime {
            Some(species) => slime_color(species, q < 0.44),
            None => {
                if q < 0.44 {
                    0x76272f
                } else {
                    0x431c24
                }
            }
        };
        Some((color, if self.slime.is_some() { 215 } else { 190 }))
    }
}

fn slime_color(species: usize, highlight: bool) -> u32 {
    [[0x542522, 0x985e38], [0x3c2437, 0x875458], [0x4c5d19, 0xa0ae32], [0x572a22, 0x9c5c37], [0x3e471b, 0x889747]]
        [species][usize::from(highlight)]
}

fn fragment_tile(drop: &Blood) -> usize {
    drop.species * 4
        + match drop.fragment {
            1 => {
                if drop.pattern % 2 == 0 {
                    0
                } else {
                    3
                }
            }
            2 => 1,
            _ => 2,
        }
}

struct Scene {
    map: Map,
    view_map: Map,
    pos: Point,
    floor: f32,
    chapter: Chapter,
    time: f32,
    hearth_time: f32,
    rows: usize,
    core: bool,
    exit_lever: LeverState,
    spillway_levers: [LeverState; 2],
    sector_levers: [LeverState; 3],
    pressure_alarm: Option<Point>,
    survey_markers: u8,
    doors: [Option<f32>; 256],
    cx: f32,
    cy: f32,
    dx: f32,
    dy: f32,
    focal: f32,
    dark: bool,
    actors: Vec<(f32, f32, Ant, ant_animation::SpritePose, bool)>,
    props: Vec<ProjectedProp>,
    acid_effects: Vec<(Acid, f32, f32)>,
    spray: Vec<(Blood, f32, f32)>,
    floor_marks: Vec<FloorStain>,
    sconces: Vec<torches::VisibleSconce>,
    burrows: Vec<(Point, f32, f32, usize)>,
    open_burrows: Vec<Option<Point>>,
    marked_tiles: Vec<usize>,
    illumination: lighting::Illumination,
    sky: [u32; RAY_HEIGHT],
}

impl Scene {
    fn new() -> Self {
        Self {
            map: Chapter::Burrow.layout(),
            view_map: Chapter::Burrow.layout(),
            pos: point(0.0, 0.0),
            floor: 0.0,
            chapter: Chapter::Burrow,
            time: 0.0,
            hearth_time: 0.0,
            rows: HUD as usize,
            core: false,
            exit_lever: LeverState::new(0.0, false),
            spillway_levers: [LeverState::new(0.0, true), LeverState::new(0.0, true)],
            sector_levers: [LeverState::new(0.0, true); 3],
            pressure_alarm: None,
            survey_markers: 0,
            doors: [None; 256],
            cx: 0.0,
            cy: 0.0,
            dx: 0.0,
            dy: 0.0,
            focal: 0.0,
            dark: false,
            actors: Vec::new(),
            props: Vec::new(),
            acid_effects: Vec::new(),
            spray: Vec::new(),
            floor_marks: Vec::new(),
            sconces: Vec::new(),
            burrows: Vec::new(),
            open_burrows: vec![None; W * H],
            marked_tiles: Vec::new(),
            illumination: lighting::Illumination::default(),
            sky: std::array::from_fn(|y| {
                let q = ((1.0 - (2.0 * y as f32 / HEIGHT as f32 - 1.0).abs()) * 18.0) as u32;
                rgb(53 + q, 31 + q, 26 + q)
            }),
        }
    }

    fn update(&mut self, map: &Map, g: &Game, dark: bool) {
        let fall = (g.feedback.death_age / 0.62).clamp(0.0, 1.0);
        let rest_drop = g.rest_camera_drop();
        let drop = fall * fall * (3.0 - 2.0 * fall) * 0.49 + rest_drop;
        let phase = g.motion.stride * std::f32::consts::TAU / 1.52;
        let bob = (phase * 2.0).cos() * g.motion.gait * 2.2;
        // Ease the seated view wide enough to fit the fireplace and both reliefs.
        let seated_tilt = rest_drop * HEIGHT as f32 * 0.18;
        let (cx, cy) =
            (WIDTH as f32 / 2.0, HEIGHT as f32 / 2.0 + (bob - (g.motion.view_floor - drop) * 68.0) + seated_tilt);
        let standing_focal = WIDTH as f32 * 0.66;
        let focal = standing_focal
            + (burrow::hearth::seated_focal(WIDTH as f32) - standing_focal) * (rest_drop / rest::SEATED_CAMERA_DROP);
        let (dx, dy) = (g.angle.cos(), g.angle.sin());
        let project = |p: Point| {
            let (x, y) = (p.x - g.pos.x, p.y - g.pos.y);
            let z = x * dx + y * dy;
            (cx + (-x * dy + y * dx) * focal / z.max(0.01), z)
        };
        self.burrows.clear();
        for tile in self.marked_tiles.drain(..) {
            self.open_burrows[tile] = None;
        }
        if dark {
            self.illumination.update(g.chapter, g.time, g.hearth_time());
        }
        let definition = g.chapter.definition();
        let mut mark = |pos: Point, remaining: f32, opened: bool| {
            if opened || remaining <= enemy_ai::BURROW_CLIMB_TIME {
                let (x, y) = (pos.x.floor() as usize, pos.y.floor() as usize);
                self.marked_tiles.push(y * W + x);
                self.open_burrows[y * W + x] = Some(pos);
            }
            const SOIL_ANIMATION_TIME: f32 = 0.92;
            let elapsed = enemy_ai::EMERGENCE_TIME - remaining;
            if elapsed >= SOIL_ANIMATION_TIME {
                return;
            }
            let (x, z) = project(pos);
            if z <= 0.1 {
                return;
            }
            let phase = ((elapsed * 4.0 / SOIL_ANIMATION_TIME) as usize).min(3);
            self.burrows.push((pos, x, z, phase));
        };
        for (index, spawn) in definition.spawns.iter().enumerate() {
            if !matches!(spawn.when, Activation::Always | Activation::Nearby) && g.enemy_active(index) {
                mark(spawn.pos, g.encounter.ants[index].emergence, false);
            }
        }
        let mut start = definition.spawns.len();
        for wave in &definition.waves {
            for (vent, &pos) in wave.vents.iter().enumerate() {
                let latest =
                    (vent..wave.count).step_by(wave.vents.len()).filter(|&i| g.enemy_active(start + i)).next_back();
                if let Some(i) = latest {
                    mark(pos, g.encounter.ants[start + i].emergence, i != vent);
                }
            }
            start += wave.count;
        }
        self.actors.clear();
        for (i, ant) in g.encounter.ants.iter().enumerate() {
            if ant.shattered || !g.enemy_active(i) || ant.emergence > enemy_ai::BURROW_CLIMB_TIME {
                continue;
            }
            let (x, z) = project(ant.pos);
            // Include the widest possible sprite half-width at the edge of the view.
            if z > 0.1 && (x - cx).abs() <= cx + 0.76 * focal / z {
                let view = (g.pos.y - ant.pos.y).atan2(g.pos.x - ant.pos.x);
                let delta = (view - ant.heading + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU)
                    - std::f32::consts::PI;
                let turn = delta.abs();
                let facing = if ant.emergence > 0.0 {
                    0
                } else if ant.hp == 0 && ant.fall >= 0.255 {
                    2
                } else if turn < 0.44 {
                    0
                } else if turn < 1.17 {
                    1
                } else if turn < 2.35 {
                    2
                } else {
                    3
                };
                let pose = ant_animation::SpritePose::new(ant, facing, g.time);
                self.actors.push((
                    x,
                    z,
                    ant.clone(),
                    pose,
                    !(ant.hp == 0 && ant.fall >= 0.255) && delta < 0.0 && matches!(facing, 1 | 2),
                ));
            }
        }
        self.actors.sort_by(|a, b| b.1.total_cmp(&a.1));
        self.props.clear();
        let mut project_prop = |pos: Point, size: f32, sprite: PickupSprite, mirror: bool| {
            let (x, depth) = project(pos);
            let bounds = SpriteBounds::get(sprite);
            if depth > 0.1 && bounds.bottom > bounds.top {
                let size = size * sprite.scale;
                let (tx, ty) = (pos.x.floor() as i32, pos.y.floor() as i32);
                let ground = map.floor_at(tx, ty);
                let projected_size = focal * size / depth;
                let screen_size =
                    if sprite.bounds_slot < PICKUP_SPRITES { projected_size.min(310.0) } else { projected_size };
                if x + projected_size < 0.0 || x - projected_size > WIDTH as f32 {
                    return;
                }
                let texel_scale = screen_size / sprite.edge as f32;
                let (pixels, mip_shift) = pickup_pixels(sprite, texel_scale);
                self.props.push(ProjectedProp {
                    pos,
                    x,
                    depth,
                    ground,
                    contact_radius: bounds.contact_radius(size, sprite.edge),
                    texel_scale,
                    pixels,
                    mip_shift,
                    edge: sprite.edge >> mip_shift,
                    bounds,
                    mirror,
                    room_glow: self.illumination.patch(tx, ty).sample(pos.x.fract(), pos.y.fract()),
                });
            }
        };
        for (index, pickup) in g.chapter.definition().pickups.iter().enumerate() {
            if !g.collected[index] {
                project_prop(pickup.pos, pickup.size, pickup.kind.sprite(), false);
            }
        }
        if matches!(g.map_progress.vest_job, linear_campaign::vest_foundry::Job::OnRack { .. }) {
            project_prop(linear_campaign::vest_foundry::rack(), 0.89, PickupKind::Vest(50).sprite(), false);
        }
        if g.chapter == Chapter::Survey {
            if let Some(camp) = g
                .chapter
                .definition()
                .landmarks
                .iter()
                .find(|l| matches!(l.label, "Elara's camp" | "Elara's datum camp"))
            {
                let pos = point(camp.tile.0 as f32 + 0.5, camp.tile.1 as f32 + 0.5);
                let observer =
                    point(g.pos.x - pos.x + burrow::hearth::SEAT.x, g.pos.y - pos.y + burrow::hearth::SEAT.y);
                let (frame, pixels, mirror) = burrow::hearth::chair(observer);
                let edge = burrow::hearth::PROP_EDGE;
                project_prop(point(pos.x + 0.6, pos.y + 0.65), 0.50, torches::fallen_lamp(FALLEN_LAMP_SLOT), false);
                project_prop(
                    pos,
                    0.78,
                    PickupSprite { pixels, edge, bounds_slot: PICKUP_SPRITES + frame, scale: 1.0 },
                    mirror,
                );
                project_prop(
                    point(pos.x + 1.3, pos.y),
                    0.50,
                    PickupSprite {
                        pixels: burrow::hearth::FIREWOOD_PIXELS,
                        edge,
                        bounds_slot: FIREWOOD_SLOT,
                        scale: 1.0,
                    },
                    false,
                );
            }
        }
        if g.chapter == Chapter::Burrow {
            let edge = burrow::hearth::PROP_EDGE;
            let logs =
                PickupSprite { pixels: burrow::hearth::FIREWOOD_PIXELS, edge, bounds_slot: FIREWOOD_SLOT, scale: 1.0 };
            project_prop(burrow::hearth::FIREWOOD, 0.50, logs, false);
            if !g.is_resting() {
                let (frame, pixels, mirror) = burrow::hearth::chair(g.pos);
                let sprite = PickupSprite { pixels, edge, bounds_slot: PICKUP_SPRITES + frame, scale: 1.0 };
                project_prop(burrow::hearth::SEAT, 0.79, sprite, mirror);
            }
        }
        self.props.sort_by(|a, b| b.depth.total_cmp(&a.depth));
        self.acid_effects.clear();
        self.acid_effects.extend(g.encounter.acid.iter().filter_map(|acid| {
            let (x, z) = project(acid.pos);
            (z > 0.10).then_some((acid.clone(), x, z))
        }));
        self.spray.clear();
        self.floor_marks.clear();
        for drop in &g.encounter.blood {
            if drop.landed && (drop.fragment == 0 || drop.pattern == 255) {
                let offset = point(drop.pos.x - g.pos.x, drop.pos.y - g.pos.y);
                let forward = offset.x * dx + offset.y * dy;
                let side = (offset.y * dx - offset.x * dy).abs();
                if forward + drop.size <= 0.024 || side > forward * cx / focal + drop.size * 1.5 {
                    continue;
                }
                self.floor_marks.push(FloorStain {
                    pos: drop.pos,
                    ground: map.floor(drop.pos),
                    radius: drop.size,
                    slime: (drop.fragment == 4).then_some(drop.species),
                });
            } else {
                let (x, z) = project(drop.pos);
                if z > 0.22 {
                    self.spray.push((drop.clone(), x, z));
                }
            }
        }
        self.spray.sort_by(|a, b| b.2.total_cmp(&a.2));
        let mut view_map = *map;
        self.doors = std::array::from_fn(|material| g.door_motion(material as u8));
        let passable = self.doors.map(|door| door.is_some_and(|open| open > 0.0));
        for (y, row) in view_map.iter_mut().enumerate() {
            for (x, tile) in row.iter_mut().enumerate() {
                if *tile == b'W' {
                    *tile = b'.';
                }
                if passable[*tile as usize] && !map.sector_interlocked(x as i32, y as i32) {
                    *tile = b'.';
                }
            }
        }
        torches::visible_sconces(g.chapter, g.pos, point(dx, dy), g.time, &mut self.sconces);
        self.map = *map;
        self.view_map = view_map;
        self.pos = g.pos;
        self.floor = g.motion.view_floor - drop;
        self.chapter = g.chapter;
        self.time = g.time;
        self.pressure_alarm = g.encounter.pressure_warning.and_then(|(i, left)| {
            if left <= 0.0 {
                return None;
            }
            let vent = g.encounter.ants[i].pos;
            g.chapter
                .definition()
                .landmarks
                .iter()
                .filter(|l| l.label == "Pressure alarm")
                .map(|l| point(l.tile.0 as f32 + 0.5, l.tile.1 as f32 + 0.5))
                .min_by(|a, b| distance(*a, vent).total_cmp(&distance(*b, vent)))
        });
        self.hearth_time = g.hearth_time();
        self.rows = if g.is_resting() { HEIGHT } else { HUD as usize };
        self.core = g.core;
        self.exit_lever = LeverState::new(g.map_progress.door, g.chapter.definition().exit.ready(g));
        self.spillway_levers = g.map_progress.spillway_gate.map(|phase| LeverState::new(phase, true));
        self.sector_levers = g.map_progress.sector_gates.map(|phase| LeverState::new(phase, true));
        self.survey_markers = g.map_progress.survey_markers;
        self.cx = cx;
        self.cy = cy;
        self.dx = dx;
        self.dy = dy;
        self.focal = focal;
        self.dark = dark;
    }
}

// A strip fits a cache line per scanline. Workers share the remaining strips,
// so a slow ray through a long hall cannot hold up an entire fixed partition.
const STRIP: usize = 16;
const _: () = assert!(WIDTH % STRIP == 0);

struct Strip {
    x: usize,
    pixels: Vec<[u32; STRIP]>,
}

#[derive(Default)]
struct Batch {
    strips: Vec<Strip>,
    count: usize,
    wall: f32,
}

impl Batch {
    fn trace(&mut self, scene: &Scene, detail: settings::Detail, next: &AtomicUsize) {
        let mut depth = [f32::INFINITY; RAY_HEIGHT];
        let mut column = [0; RAY_HEIGHT];
        let mut extra = [0; RAY_HEIGHT];
        let width = if detail == settings::Detail::Fast { 2 } else { 1 };
        self.count = 0;
        self.wall = 0.0;
        loop {
            let start = next.fetch_add(STRIP, Ordering::Relaxed);
            if start >= WIDTH {
                break;
            }
            if self.count == self.strips.len() {
                self.strips.push(Strip { x: start, pixels: vec![[0; STRIP]; RAY_HEIGHT] });
            }
            let strip = &mut self.strips[self.count];
            self.count += 1;
            strip.x = start;
            for dx in (0..STRIP).step_by(width) {
                let x = start + dx;
                column[..scene.rows].copy_from_slice(&scene.sky[..scene.rows]);
                depth[..scene.rows].fill(f32::INFINITY);
                let hit = scene.draw_ray(x as f32, &mut column, &mut depth);
                if x == WIDTH / 2 {
                    self.wall = hit;
                }
                if detail == settings::Detail::Fine {
                    extra[..scene.rows].copy_from_slice(&scene.sky[..scene.rows]);
                    depth[..scene.rows].fill(f32::INFINITY);
                    scene.draw_ray(x as f32 + 0.5, &mut extra, &mut depth);
                    for (a, &b) in column[..scene.rows].iter_mut().zip(&extra) {
                        *a = (*a & b) + (((*a ^ b) & 0xfefefe) >> 1);
                    }
                }
                for (line, &pixel) in strip.pixels[..scene.rows].iter_mut().zip(&column) {
                    line[dx] = pixel;
                    if width == 2 {
                        line[dx + 1] = pixel;
                    }
                }
            }
        }
    }

    fn blit(&self, frame: &mut [u32], rows: usize) -> f32 {
        for strip in &self.strips[..self.count] {
            for (dst, src) in frame.chunks_exact_mut(WIDTH).zip(&strip.pixels[..rows]) {
                dst[strip.x..strip.x + STRIP].copy_from_slice(src);
            }
        }
        self.wall
    }
}

type Job = (Arc<Scene>, settings::Detail, Batch);
struct RayWorker {
    submit: mpsc::SyncSender<Job>,
    receive: mpsc::Receiver<Batch>,
    batch: Batch,
}

impl RayWorker {
    fn new(next: Arc<AtomicUsize>) -> Self {
        let (submit, queue) = mpsc::sync_channel::<Job>(1);
        let (send, receive) = mpsc::sync_channel(1);
        std::thread::spawn(move || {
            while let Ok((scene, detail, mut batch)) = queue.recv() {
                batch.trace(&scene, detail, &next);
                drop(scene);
                if send.send(batch).is_err() {
                    break;
                }
            }
        });
        Self { submit, receive, batch: Batch::default() }
    }
}

struct Renderer {
    scene: Arc<Scene>,
    workers: Vec<RayWorker>,
    next: Arc<AtomicUsize>,
    local: Batch,
}

impl Renderer {
    fn new() -> Self {
        let count = std::thread::available_parallelism().map_or(1, |n| n.get().saturating_sub(1).clamp(1, 12));
        let next = Arc::new(AtomicUsize::new(0));
        let workers = (1..count).map(|_| RayWorker::new(Arc::clone(&next))).collect();
        Self { scene: Arc::new(Scene::new()), workers, next, local: Batch::default() }
    }

    fn draw(&mut self, map: &Map, g: &Game, frame: &mut [u32], dark: bool, detail: settings::Detail) -> (i32, f32) {
        Arc::get_mut(&mut self.scene).expect("ray workers still hold the previous scene").update(map, g, dark);
        self.next.store(0, Ordering::Relaxed);
        for worker in &mut self.workers {
            let job = (Arc::clone(&self.scene), detail, std::mem::take(&mut worker.batch));
            worker.submit.send(job).expect("ray worker stopped");
        }
        self.local.trace(&self.scene, detail, &self.next);
        let mut center_wall = self.local.blit(frame, self.scene.rows);
        for worker in &mut self.workers {
            worker.batch = worker.receive.recv().expect("ray worker stopped");
            center_wall += worker.batch.blit(frame, self.scene.rows);
        }
        (self.scene.cy as i32, center_wall)
    }
}

thread_local! {
    static RENDERER:RefCell<Renderer>=RefCell::new(Renderer::new());
}

pub(super) fn render(map: &Map, g: &Game, frame: &mut [u32], dark: bool, detail: settings::Detail) -> (i32, f32) {
    RENDERER.with(|renderer| renderer.borrow_mut().draw(map, g, frame, dark, detail))
}

#[cfg(test)]
mod pickup_tests {
    use super::*;

    #[test]
    fn work_distribution_preserves_every_pixel_and_the_center_distance() {
        let game = Game::new();
        let map = game.level(&game.chapter.layout());
        let mut serial = Renderer {
            scene: Arc::new(Scene::new()),
            workers: Vec::new(),
            next: Arc::new(AtomicUsize::new(0)),
            local: Batch::default(),
        };
        let mut threaded = Renderer::new();
        let mut expected = vec![0; WIDTH * HEIGHT];
        let mut actual = vec![0; WIDTH * HEIGHT];
        use settings::Detail::{Fast, Fine, Full};
        for detail in [Full, Fast, Fine, Full] {
            expected.fill(0);
            actual.fill(u32::MAX);
            let result = serial.draw(&map, &game, &mut expected, true, detail);
            assert_eq!(threaded.draw(&map, &game, &mut actual, true, detail), result);
            let end = serial.scene.rows * WIDTH;
            assert!(expected[..end] == actual[..end]);
            assert!(actual[end..].iter().all(|&p| p == u32::MAX));
        }
    }

    #[test]
    fn full_detail_samples_the_missing_columns_without_moving_the_camera() {
        let g = Game::new();
        let map = g.level(&g.chapter.layout());
        let mut fast = vec![0; WIDTH * HEIGHT];
        let mut full = fast.clone();
        let mut again = fast.clone();
        use settings::Detail::{Fast, Fine, Full};
        let center = render(&map, &g, &mut fast, true, Fast);
        assert_eq!(render(&map, &g, &mut full, true, Full), center);
        assert_eq!(render(&map, &g, &mut again, true, Fast), center);
        assert!(fast == again);
        assert_eq!(render(&map, &g, &mut again, true, Fine), center);
        assert!(again.iter().zip(&full).any(|(a, b)| a != b));
        assert!(fast.chunks_exact(2).all(|p| p[0] == p[1]));
        assert!(full.chunks_exact(2).any(|p| p[0] != p[1]));
        assert!(fast.iter().step_by(2).eq(full.iter().step_by(2)));
    }

    #[test]
    fn resting_edges_fit_the_surfaces_under_all_campaign_pickups() {
        for chapter in Chapter::all() {
            let map = chapter.layout();
            for pickup in &chapter.definition().pickups {
                let sprite = pickup.kind.sprite();
                let bounds = SpriteBounds::get(sprite);
                assert!(
                    bounds.top < bounds.bottom
                        && bounds.left < bounds.right
                        && bounds.left <= bounds.base_left
                        && bounds.base_left < bounds.base_right
                        && bounds.base_right <= bounds.right,
                    "Invalid sprite support bounds for slot {}",
                    sprite.bounds_slot
                );
                let size = pickup.size * sprite.scale;
                let texel = size / sprite.edge as f32;
                let radius = bounds.contact_radius(size, sprite.edge);
                let height = (bounds.bottom - bounds.top) as f32 * texel;
                let ground = map.floor(pickup.pos);
                for dx in [-radius, radius] {
                    for dy in [-radius, radius] {
                        let x = (pickup.pos.x + dx).floor() as i32;
                        let y = (pickup.pos.y + dy).floor() as i32;
                        assert!(
                            !solid(&map, x, y, false)
                                && map.floor_at(x, y) == ground
                                && ground + height < map.ceiling_at(x, y),
                            "{} pickup at {:?} intersects terrain",
                            chapter.title(),
                            pickup.pos
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn foreground_cover_hides_both_the_pickup_and_its_contact() {
        let chapter = Chapter::Foundry;
        let (pickup, spot) = chapter
            .definition()
            .pickups
            .iter()
            .enumerate()
            .find(|(_, p)| {
                let (x, y) = (p.pos.x as i32, p.pos.y as i32);
                (0..=3).all(|offset| !solid(&chapter.layout(), x, y + offset, false))
            })
            .unwrap();
        let p = spot.pos;
        let open = chapter.layout();
        let mut blocked = open;
        blocked[p.y as usize + 1][p.x as usize] = b'#';
        let mut game = chapter.begin(None);
        for ant in &mut game.encounter.ants {
            ant.active = false;
        }
        game.collected.fill(true);
        game.pos = point(p.x, p.y + 2.7);
        game.motion.view_floor = open.floor(game.pos);
        game.angle = -FRAC_PI_2;
        let mut scene = Scene::new();
        let mut capture = |map: &Map, game: &Game| {
            scene.update(map, game, true);
            let mut column = [0; RAY_HEIGHT];
            let mut depth = [f32::INFINITY; RAY_HEIGHT];
            scene.draw_ray((WIDTH / 2) as f32, &mut column, &mut depth);
            column
        };
        let empty = capture(&open, &game);
        let covered = capture(&blocked, &game);
        game.collected[pickup] = false;
        assert_ne!(capture(&open, &game), empty);
        assert_eq!(capture(&blocked, &game), covered);
    }
}

#[cfg(test)]
mod door_tests {
    use super::*;
    use crate::simulation::{InputFrame, STEP};

    fn first_gate(chapter: Chapter) -> (Point, Point, f32) {
        let link = &sectors::plan(chapter).links[0];
        let (x, y) = link.gate_tiles().nth(1).unwrap();
        let (x, y) = (x as f32 + 0.5, y as f32 + 0.5);
        let dx = ((x - link.stand.x) / 2.0).trunc();
        let dy = ((y - link.stand.y) / 2.0).trunc();
        (point(x - 3.0 * dx, y - 3.0 * dy), point(x + 1.0 * dx, y + 1.0 * dy), dy.atan2(dx))
    }
    #[test]
    fn amber_run_first_gate_opens_without_the_core() {
        let chapter = Chapter::Burrow;
        let base = chapter.layout();
        let mut game = chapter.begin(None);
        game.encounter.ants.iter_mut().for_each(|ant| ant.hp = 0);
        let (entry, far_side, angle) = first_gate(chapter);
        let mut scene = Scene::new();
        let mut gate_depths = |game: &mut Game| {
            let level = game.level(&base);
            game.pos = entry;
            game.angle = angle;
            game.motion.view_floor = level.floor(entry);
            scene.update(&level, game, true);
            let mut column = [0; RAY_HEIGHT];
            let mut depth = [f32::INFINITY; RAY_HEIGHT];
            scene.draw_ray((WIDTH / 2) as f32, &mut column, &mut depth);
            depth[..HUD as usize].iter().filter(|&&d| (d - 2.5).abs() < 0.001).count()
        };
        let closed = gate_depths(&mut game);
        assert!(closed > 0);
        let link = &sectors::plan(chapter).links[0];
        game.pos = link.stand;
        game.angle = (link.panel.1 as f32 + 0.5 - game.pos.y).atan2(link.panel.0 as f32 + 0.5 - game.pos.x);
        game.step_player(&base, InputFrame { interact: true, ..InputFrame::default() });
        for _ in 0..24 {
            game.step_player(&base, InputFrame::default());
        }
        let moving = gate_depths(&mut game);
        assert!(moving > 0 && moving < closed, "Shutter pixels: closed {closed}, moving {moving}");
        assert!(!visible(&game.level(&base), entry, far_side, false));
        for _ in 0..(OPEN_TIME / STEP).ceil() as usize {
            game.step_player(&base, InputFrame::default());
        }
        assert!(!game.core);
        assert!(gate_depths(&mut game) < moving);
        assert!(visible(&game.level(&base), entry, far_side, false));
        for _ in 0..90 {
            game.step_player(&base, InputFrame { forward: 1.0, ..InputFrame::default() });
        }
        assert!(distance(entry, game.pos) >= distance(entry, far_side), "Player stopped at {:?}", game.pos);
    }

    #[test]
    fn enemy_charge_cannot_cross_the_amber_run_shutter_while_it_moves() {
        let chapter = Chapter::Burrow;
        let base = chapter.layout();
        let mut game = chapter.begin(None);
        let (entry, far_side, angle) = first_gate(chapter);
        game.pos = entry;
        game.encounter.ants.iter_mut().for_each(|ant| ant.hp = 0);
        game.encounter.ants[0] = Ant::new(far_side, AntKind::Worker);
        game.encounter.ants[0].active = true;
        game.encounter.ants[0].heading = angle + std::f32::consts::PI;
        game.encounter.ants[0].charge = 1.0;
        game.map_progress.sector_gates[0] = OPEN_TIME / 2.0;
        let level = game.level(&base);
        for _ in 0..30 {
            game.tick_enemies(&level, STEP);
        }
        assert!(distance(game.encounter.ants[0].pos, entry) >= 3.5);
        assert!(game.encounter.acid.is_empty());
        game.map_progress.sector_gates[0] = OPEN_TIME;
        let level = game.level(&base);
        for _ in 0..30 {
            game.tick_enemies(&level, STEP);
        }
        assert!(distance(game.encounter.ants[0].pos, entry) < 2.5);
    }

    #[test]
    fn seed_shortcut_stays_closed_until_its_own_animation_finishes() {
        let chapter = Chapter::Roots;
        let base = chapter.layout();
        let mut game = chapter.begin(None);
        let mut scene = Scene::new();
        game.map_progress.sector_gates = [OPEN_TIME, OPEN_TIME / 2.0, 0.0];
        let (x, y) = linear_campaign::mission(chapter).seed_gate.unwrap();
        let level = game.level(&base);
        scene.update(&level, &game, true);
        assert!(solid(&level, x as i32, y as i32, false));
        assert!(solid(&scene.view_map, x as i32, y as i32, false));
        game.core = true;
        let opening = game.level(&base);
        assert!(solid(&opening, x as i32, y as i32, true));
        game.map_progress.core_gate = OPEN_TIME;
        let level = game.level(&base);
        scene.update(&level, &game, true);
        assert!(!solid(&level, x as i32, y as i32, true));
        assert!(!solid(&scene.view_map, x as i32, y as i32, true));
    }
}
