use super::*;
use std::sync::OnceLock;
mod chambers;
mod itineraries;
pub(crate) use itineraries::{
    FLOODWAY, PUMP_CENTERS, QUENCH_SUMP, REGENT_BASIN, RELAY_GALLERY, ROOT_TRAIL_END, ROOT_TRAIL_START,
    SOUNDING_CHAMBER,
};
mod architecture;
pub(crate) mod floodway;
mod furnishings;
mod passages;
pub(super) use architecture::{district, pier_texture, vista, JAMB, PIER};

pub(crate) fn instrument(index: usize, u: f32, v: f32) -> u32 {
    const PIXELS: &[u8; 320 * 320 * 3 * 4] = include_bytes!("../assets/burrow-instruments.rgb");
    let x = ((u * 320.) as usize).min(319);
    let y = ((v * 320.) as usize).min(319);
    let i = ((index * 320 + y) * 320 + x) * 3;
    u32::from_be_bytes([0, PIXELS[i], PIXELS[i + 1], PIXELS[i + 2]])
}
pub(crate) mod pumps;
pub(crate) mod survey;
pub(crate) mod transmitter;
pub(crate) mod vest_foundry;
pub(crate) mod workshop;

// A tap or a short mouse sweep moves one detent. Holding a key cannot skip over choices.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Selector {
    movement: f32,
    held: bool,
}
impl Selector {
    fn poll(&mut self, axis: f32, mouse: f32) -> i32 {
        self.movement += mouse;
        let key = axis.abs() > 0.4;
        let step = if key && !self.held {
            axis.signum()
        } else if self.movement.abs() >= 0.18 {
            self.movement.signum()
        } else {
            0.0
        };
        if step != 0.0 {
            self.movement = 0.0;
        }
        self.held = key;
        step as i32
    }
}

mod assembly;
mod catalog;
mod story;
mod validation;
use assembly::build;
pub(crate) use catalog::{Chapter, Episode, EPISODES};
pub(super) use story::radio;
pub(super) use validation::check_floorplans;
pub(super) const INSTRUMENT_REACH: f32 = 2.6;
type Cell = (usize, usize);
type Area = (usize, usize, usize, usize);

#[derive(Clone, Copy)]
pub(super) enum Feature {
    Origin,
    Kiln,
    Breach,
    Workshop,
    Vista,
}

#[derive(Clone, Copy)]
pub(super) struct Facade {
    pub kind: Feature,
    pub wall: Cell,
    pub face: (isize, isize),
    pub width: usize,
}

impl Facade {
    // All coordinates are in the player's frame: across runs left to right, depth into the room.
    pub fn tile(self, across: isize, depth: isize) -> Cell {
        let (dx, dy) = self.face;
        (
            self.wall.0.wrapping_add_signed(-depth * dx - across * dy),
            self.wall.1.wrapping_add_signed(-depth * dy + across * dx),
        )
    }
    pub fn coordinate(self, hit: Hit, rx: f32, ry: f32) -> Option<f32> {
        let (dx, dy) = self.face;
        if hit.side != (dx != 0) || rx * dx as f32 + ry * dy as f32 <= 0.0 {
            return None;
        }
        let (x, y) = (hit.x - self.wall.0 as i32, hit.y - self.wall.1 as i32);
        if x * dx as i32 + y * dy as i32 != 0 {
            return None;
        }
        let u = y * dx as i32 - x * dy as i32 + (self.width / 2) as i32;
        if !(0..self.width as i32).contains(&u) {
            return None;
        }
        // At a tile seam the DDA can enter the previous cell while the hit
        // rounds to its far edge. Keep that edge at 1 instead of wrapping to 0.
        let along_cell = if hit.side { hit.y } else { hit.x };
        let within = (hit.along - along_cell as f32).clamp(0.0, 1.0);
        let fraction = if dx - dy > 0 { within } else { 1.0 - within };
        Some((u as f32 + fraction) / self.width as f32)
    }
}

pub(super) struct Mission {
    pub(super) map: Map,
    pub definition: MapDefinition,
    pub plan: sectors::Plan,
    pub transmitter_panel: Option<Cell>,
    pub inscription: Point,
    pub seed_gate: Option<Cell>,
    pub markers: [Cell; 3],
    pub receiver_stands: Vec<Cell>,
    pub facades: Vec<Facade>,
    pub workshop: Option<workshop::Bench>,
    pub drawbridge: Option<(Cell, usize)>,
    pub reliefs: Vec<ancient_burrow::ReliefPanel>,
}

pub(super) fn mission(chapter: Chapter) -> &'static Mission {
    static MAPS: [OnceLock<Mission>; Chapter::COUNT] = [const { OnceLock::new() }; Chapter::COUNT];
    MAPS[chapter.index()].get_or_init(|| (chapter.episode().build)(chapter))
}

pub(super) fn layout(chapter: Chapter) -> Map {
    mission(chapter).map
}
pub(super) fn extent(chapter: Chapter) -> (usize, usize) {
    mission(chapter).definition.map_extent
}

pub(super) fn markers() -> &'static [Cell; 3] {
    &mission(Chapter::Survey).markers
}

pub(super) fn regent(game: &Game) -> &Ant {
    game.encounter.ants.iter().find(|ant| ant.is_regent()).expect("Spillway has a Regent")
}

fn center((x, y): Cell) -> Point {
    point(x as f32 + 0.5, y as f32 + 0.5)
}

const WAVE_SIZE: usize = 6;

struct Builder {
    tiles: world::Tiles,
    geometry: Box<Geometry>,
    spawns: Vec<Spawn>,
    pickups: Vec<Pickup>,
    waves: Vec<Wave>,
    secrets: Vec<Secret>,
    landmarks: Vec<Landmark>,
}

impl Builder {
    fn room(&mut self, bounds: Area, roof: f32) {
        let (left, top, right, bottom) = bounds;
        for row in &mut self.tiles[top..=bottom] {
            row[left..=right].fill(b'.');
        }
        self.geometry.set_ceiling(bounds, roof);
    }

    fn stock(&mut self, at: Cell, kind: PickupKind) {
        self.pickups.push(Pickup::new(center(at), kind, 0.59, 0.58));
    }

    fn encounter(&mut self, pos: Point, style: usize, buried: bool) {
        let activation = if buried { Activation::Buried } else { Activation::Nearby };
        let spawn = match style % 5 {
            0 | 3 => Spawn::spitter(pos, activation),
            1 | 4 => Spawn::worker(pos, activation),
            _ => Spawn::guard(pos, activation),
        };
        self.spawns.push(spawn);
    }

    fn boss(&mut self, pos: Point, regent: bool) {
        let spawn =
            if regent { Spawn::lockkeeper(pos, Activation::Nearby) } else { Spawn::warden(pos, Activation::Nearby) };
        self.spawns.push(spawn);
    }

    fn wave(&mut self, stand: Cell, requires: Activation) {
        self.waves.push(Wave { stand: center(stand), vents: Box::default(), count: WAVE_SIZE, requires });
    }
}
