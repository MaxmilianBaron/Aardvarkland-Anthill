use super::*;
use crate::maps::{MapDefinition, Spawn};
#[derive(Clone, Default)]
pub(crate) struct ActionTimers {
    pub(crate) tongue: f32,
    pub(crate) pulse: f32,
    pub(crate) pulse_cd: f32,
    pub(crate) fire_buffer: u8,
    pub(crate) repeat_cd: f32,
    pub(crate) rivet_reload: f32,
    pub(crate) next_tool: Option<Tool>,
    pub(crate) swap: f32,
}
#[derive(Clone, Default)]
pub(crate) struct PlayerFeedback {
    pub(crate) death_age: f32,
    pub(crate) hurt: f32,
    pub(crate) hurt_side: f32,
    pub(crate) portrait_hurt: f32,
    pub(crate) pickup_flash: Option<(u32, f32)>,
}
#[derive(Clone, Default)]
pub(crate) struct SoundQueue {
    pub(crate) sound: Option<Sound>,
    pub(crate) ant_sound: Option<Sound>,
    pub(crate) alert_sound: Option<Sound>,
    pub(crate) impact_sound: Option<Sound>,
    pub(crate) player_sound: Option<Sound>,
    pub(crate) burrow_sound: Option<Sound>,
}
#[derive(Clone, Default)]
pub(crate) struct Motion {
    pub(crate) view_floor: f32,
    pub(crate) velocity: Point,
    pub(crate) gait: f32,
    pub(crate) stride: f32,
    pub(crate) lean: f32,
}
#[derive(Clone, Default)]
pub(crate) struct Encounter {
    pub(crate) ants: Vec<Ant>,
    pub(crate) wave_delay: f32,
    pub(crate) pressure_warning: Option<(usize, f32)>,
    pub(crate) encounter_delay: f32,
    pub(crate) blood: Vec<Blood>,
    pub(crate) acid: Vec<Acid>,
    pub(crate) spit_cd: f32,
}

impl Encounter {
    pub(super) fn new(map: &MapDefinition) -> Self {
        let patrols = map.spawns.iter().map(Spawn::create);
        let reinforcements = map.waves.iter().flat_map(|wave| (0..wave.count).map(|i| wave.spawn(i)));
        Self { ants: patrols.chain(reinforcements).collect(), ..Default::default() }
    }
}
impl SoundQueue {
    pub(super) fn channels(&self) -> [Option<Sound>; 6] {
        [self.sound, self.alert_sound, self.impact_sound, self.ant_sound, self.burrow_sound, self.player_sound]
    }
}
