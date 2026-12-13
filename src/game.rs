use super::*;
mod interaction;
mod movement;
mod state;
use crate::map_progress::{sliding_motion, start_opening, MapProgress};
use crate::weapons::PlayerLoadout;
use state::*;

pub(super) use crate::map_progress::OPEN_TIME;

#[derive(Clone)]
pub(super) struct Game {
    pub(super) actions: ActionTimers,
    pub(super) feedback: PlayerFeedback,
    pub(super) sounds: SoundQueue,
    pub(super) motion: Motion,
    pub(super) encounter: Encounter,
    pub(super) map_progress: MapProgress,
    pub(super) loadout: PlayerLoadout,
    pub(super) chapter: Chapter,
    pub(super) core: bool,
    pub(super) objective_at: Option<f32>,
    pub(super) inscription_at: Option<f32>,
    pub(super) collected: Vec<bool>,
    pub(super) survey: world::TileSet,
    pub(super) finished: bool,
    pub(super) time: f32,
    pub(super) episode_time: f32,
    pub(super) results_age: f32,
    pub(super) chair_rest: Option<rest::ChairRest>,
    pub(super) rest_elapsed: f32,

    pub(super) pos: Point,
    pub(super) angle: f32,
}

impl Game {
    pub(super) fn new() -> Self {
        linear_campaign::EPISODES[0].start().begin(None)
    }

    pub(super) fn at_entry(chapter: Chapter) -> Self {
        let map = chapter.definition();
        Self {
            map_progress: MapProgress::new(map),
            loadout: PlayerLoadout::new(),
            chapter,
            core: false,
            objective_at: None,
            inscription_at: None,
            collected: vec![false; map.pickups.len()],
            survey: world::TileSet::empty(),
            finished: false,
            time: 0.0,
            episode_time: 0.0,
            results_age: 0.0,
            chair_rest: None,
            rest_elapsed: 0.0,
            pos: map.entry,
            angle: map.angle,
            motion: Motion { view_floor: map.geometry.floor(map.entry), ..Default::default() },
            encounter: Encounter::new(map),
            actions: ActionTimers::default(),
            feedback: PlayerFeedback::default(),
            sounds: SoundQueue::default(),
        }
    }

    pub(super) fn take_sounds(&mut self) -> [Option<Sound>; 6] {
        std::mem::take(&mut self.sounds).channels()
    }
    pub(super) fn secrets(&self) -> usize {
        self.map_progress.secret_progress.iter().filter(|(_, found)| *found).count()
    }
    pub(super) fn objective(&mut self) {
        let map = self.chapter.definition();
        for (index, pickup) in map.pickups.iter().enumerate() {
            if self.collected[index] || distance(self.pos, pickup.pos) >= pickup.radius {
                continue;
            }
            if pickup.kind.collect(self) {
                self.collected[index] = true;
                self.sounds.sound.get_or_insert(Sound::Click);
            }
        }
        for (secret, (motion, found)) in map.secrets.iter().zip(&mut self.map_progress.secret_progress) {
            if !*found && *motion >= OPEN_TIME && secret.discovery.iter().any(|&p| distance(self.pos, p) < 0.58) {
                *found = true;
                self.map_progress.secret_notice = Some((secret.name, self.time + 2.25));
            }
        }
        self.activate_ants(false);
    }
    pub(super) fn door_open(&self) -> bool {
        self.map_progress.door >= OPEN_TIME
    }
    pub(super) fn next_chapter(&self) -> Option<Chapter> {
        self.chapter.next()
    }
    pub(super) fn level(&self, map: &Map) -> Map {
        let definition = self.chapter.definition();
        let progress = &self.map_progress;
        let mut current = *map;
        definition.exit.door.clear_passage(&mut current, progress.door);
        for (secret, (phase, _)) in definition.secrets.iter().zip(&progress.secret_progress) {
            secret.door.clear_passage(&mut current, *phase);
        }
        if self.core && progress.core_gate < OPEN_TIME {
            for tile in current.iter_mut().flatten() {
                if *tile == b'G' {
                    *tile = b'Q';
                }
            }
        }
        sectors::close(self.chapter, &mut current, progress.sector_gates, self.core);

        if let Some(((x, y), half)) = linear_campaign::mission(self.chapter).drawbridge {
            let phase = match self.chapter {
                Chapter::Relay if progress.relay_crystal_at.is_some() => progress.core_gate,
                Chapter::Spillway => {
                    linear_campaign::floodway::open_gallery(&mut current, progress.spillway_gate[0]);
                    progress.spillway_gate[1]
                }
                _ => 0.0,
            };
            if phase < OPEN_TIME {
                let deck = map.floor_at(x as i32, y as i32) + 1.55 * (1.0 - map_progress::sliding_motion(phase));
                current.set_floor_strip(x, y - half, y + half, deck);
            }
        }

        current
    }
    pub(super) fn door_motion(&self, material: u8) -> Option<f32> {
        let definition = self.chapter.definition();
        let progress = &self.map_progress;
        let phase = match material {
            b'@' | b'%' | b'&' => progress.sector_gates[sectors::gate_index(material)?],
            b'D' | b'F' => return Some(definition.exit.door.motion(progress.door)),
            b'd' if self.chapter == Chapter::Survey => progress.survey_gate,
            b'5' if self.chapter == Chapter::Spillway => progress.spillway_gate[0],
            b'6' if self.chapter == Chapter::Spillway => progress.spillway_gate[1],
            b'G' | b'Q' => progress.core_gate,
            _ => {
                let (index, secret) =
                    definition.secrets.iter().enumerate().find(|(_, secret)| secret.door.material == material)?;
                return Some(secret.door.motion(progress.secret_progress[index].0));
            }
        };
        Some(sliding_motion(phase))
    }

    pub(super) fn kills(&self) -> usize {
        self.encounter.ants.iter().filter(|ant| ant.hp == 0).count()
    }
    pub(super) fn items(&self) -> usize {
        self.collected.iter().filter(|&&taken| taken).count()
    }
    pub(super) fn complete_clear(&self) -> bool {
        self.finished
            && self.loadout.hp > 0
            && self.kills() == self.encounter.ants.len()
            && self.items() == self.chapter.item_total()
            && self.secrets() == self.chapter.definition().secrets.len()
    }
}
