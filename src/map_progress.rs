use crate::{burrow, maps::MapDefinition, world::Map};
use burrow::lift::Lift;

pub(super) const OPEN_TIME: f32 = 0.85;

type Tile = (usize, usize);

#[derive(Clone, Copy)]
pub(super) struct Door {
    pub panel: Option<Tile>,
    pub tiles: &'static [Tile],
    pub material: u8,
    opening: Opening,
}

#[derive(Clone, Copy)]
enum Opening {
    Slide,
    Brickwork { duration: f32 },
}

impl Door {
    pub const fn sliding(panel: Tile, tiles: &'static [Tile], material: u8) -> Self {
        Self { panel: Some(panel), tiles, material, opening: Opening::Slide }
    }

    pub const fn secret(tiles: &'static [Tile], material: u8) -> Self {
        Self { panel: None, tiles, material, opening: Opening::Slide }
    }

    pub const fn brickwork(tiles: &'static [Tile], material: u8, duration: f32) -> Self {
        Self { opening: Opening::Brickwork { duration }, ..Self::secret(tiles, material) }
    }

    pub fn controls_at(self, tile: Tile) -> bool {
        self.panel.map_or_else(|| self.tiles.contains(&tile), |panel| panel == tile)
    }

    pub fn clear_passage(self, map: &mut Map, phase: f32) {
        if phase >= OPEN_TIME {
            for &(x, y) in self.tiles {
                map[y][x] = b'.';
            }
        }
    }

    pub fn tick(self, phase: &mut f32, dt: f32) {
        let step = match self.opening {
            Opening::Slide => dt,
            Opening::Brickwork { duration } => dt * OPEN_TIME / duration,
        };
        tick_opening(phase, step);
    }

    pub fn motion(self, phase: f32) -> f32 {
        match self.opening {
            Opening::Slide => sliding_motion(phase),
            Opening::Brickwork { .. } => (phase / OPEN_TIME).clamp(0.0, 1.0),
        }
    }
}

pub(super) fn start_opening(phase: &mut f32) -> bool {
    if *phase != 0.0 {
        return false;
    }
    *phase = 0.0001;
    true
}

fn tick_opening(phase: &mut f32, dt: f32) {
    if *phase > 0.0 {
        *phase = (*phase + dt).min(OPEN_TIME);
    }
}

pub(super) fn sliding_motion(phase: f32) -> f32 {
    let t = (phase / OPEN_TIME).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[derive(Clone, Default)]
pub(super) struct MapProgress {
    pub door: f32,
    pub armory_door: f32,
    pub cache_door: f32,
    pub core_gate: f32,
    pub sector_gates: [f32; 3],
    pub spillway_gate: [f32; 2],
    pub survey_gate: f32,
    pub survey_markers: u8,
    pub bearing_logged_at: Option<f32>,
    pub pumps: crate::linear_campaign::pumps::Circuit,
    pub tuner: crate::linear_campaign::transmitter::Tuner,
    pub relay_crystal_at: Option<f32>,
    pub reading: Option<crate::linear_campaign::survey::Reading>,
    pub workshop: crate::linear_campaign::workshop::Progress,
    pub vest_job: crate::linear_campaign::vest_foundry::Job,
    pub secret_progress: Vec<(f32, bool)>,
    pub survey_exit_prompt: bool,
    pub secret_exit: bool,
    pub exit_opened_at: Option<f32>,
    pub relay_sent_at: Option<f32>,
    pub archive_opened_at: Option<f32>,
    pub sector_notice: Option<(usize, f32)>,
    pub secret_notice: Option<(&'static str, f32)>,
    pub armory_found: bool,
    pub lift_found: bool,
    pub cache: bool,
    pub lift: Lift,
}

impl MapProgress {
    pub fn new(definition: &MapDefinition) -> Self {
        Self { secret_progress: vec![(0.0, false); definition.secrets.len()], ..Self::default() }
    }

    pub fn tick_doors(&mut self, definition: &MapDefinition, core: bool, dt: f32) {
        definition.exit.door.tick(&mut self.door, dt);
        burrow::ARMORY_GATE.tick(&mut self.armory_door, dt);
        burrow::CACHE_GATE.tick(&mut self.cache_door, dt);
        for phase in self.spillway_gate.iter_mut().chain(&mut self.sector_gates) {
            tick_opening(phase, dt);
        }
        if self.survey_markers == 3 {
            self.survey_gate = (self.survey_gate + dt).min(OPEN_TIME);
        }
        if core {
            self.core_gate = (self.core_gate + dt).min(OPEN_TIME);
        }
    }

    pub fn tick_secrets(&mut self, definition: &MapDefinition, dt: f32) {
        for (secret, (phase, _)) in definition.secrets.iter().zip(&mut self.secret_progress) {
            secret.door.tick(phase, dt);
        }
    }
}
