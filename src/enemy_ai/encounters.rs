use super::{BURROW_INTERVAL, EMERGENCE_TIME, ENCOUNTER_INTERVAL};
use crate::audio::{AntSound, Sound};
use crate::maps::{Activation, ActivationState};
use crate::world::{distance, visible, Map, PLAYER_RADIUS};
use crate::Game;

const BURROW_TRIGGER: f32 = 4.65;
const BURROW_CLEARANCE: f32 = 3.55;
const PATROL_WAKE_RANGE: f32 = 13.5;

impl Game {
    pub(super) fn tick_encounters(&mut self, map: &Map, dt: f32) {
        self.encounter.wave_delay = (self.encounter.wave_delay - dt).max(0.0);
        self.encounter.encounter_delay =
            if self.encounter.encounter_delay <= dt + 0.000_001 { 0.0 } else { self.encounter.encounter_delay - dt };
        self.activate_ants(true);
        if let Some((_, left)) = &mut self.encounter.pressure_warning {
            *left -= dt;
        }
        self.tick_waves(map);
        self.wake_nearest_patrol(map);
    }

    fn start_burrow(&mut self, index: usize) {
        self.encounter.ants[index].active = true;
        self.encounter.ants[index].emergence = EMERGENCE_TIME;
        self.encounter.wave_delay = BURROW_INTERVAL;
        if distance(self.pos, self.encounter.ants[index].pos) <= BURROW_TRIGGER + 1.0 {
            self.sounds.burrow_sound = Some(Sound::Burrow);
        }
    }

    pub(crate) fn enemy_active(&self, index: usize) -> bool {
        // A dormant patrol already has a body. Only its decision-making is paused.
        self.encounter.ants.get(index).is_some_and(|ant| ant.active)
    }

    fn spawn_clear_of_ants(&self, index: usize) -> bool {
        let spawn = &self.encounter.ants[index];
        self.encounter.ants.iter().all(|other| {
            !other.active || other.hp == 0 || distance(spawn.pos, other.pos) >= spawn.radius() + other.radius()
        })
    }

    pub(crate) fn activate_ants(&mut self, allow_buried: bool) {
        if self.loadout.hp == 0 {
            return;
        }
        let requirements = ActivationState::from_game(self);
        for (index, spawn) in self.chapter.definition().spawns.iter().enumerate() {
            let ant = &self.encounter.ants[index];
            if ant.active || ant.hp == 0 {
                continue;
            }
            let buried = matches!(spawn.when, Activation::Buried);
            let range = distance(ant.pos, self.pos);
            let ready = if buried {
                allow_buried && self.encounter.wave_delay == 0.0 && (BURROW_CLEARANCE..=BURROW_TRIGGER).contains(&range)
            } else {
                self.encounter.encounter_delay == 0.0 && requirements.met(spawn.when)
            };
            if !ready {
                continue;
            }
            let has_room = range >= ant.radius() + PLAYER_RADIUS && self.spawn_clear_of_ants(index);
            if has_room && self.encounter.wave_delay == 0.0 {
                self.start_burrow(index);
                self.encounter.encounter_delay = ENCOUNTER_INTERVAL;
                break;
            }
        }
    }

    fn wake_nearest_patrol(&mut self, map: &Map) {
        if self.encounter.encounter_delay > 0.0 || self.loadout.hp == 0 {
            return;
        }
        let nearest = self
            .encounter
            .ants
            .iter()
            .enumerate()
            .filter(|(_, ant)| ant.active && ant.dormant && ant.hp > 0)
            .filter_map(|(index, ant)| {
                let range = distance(self.pos, ant.pos);
                (ant.last_seen.is_some() || (range < PATROL_WAKE_RANGE && visible(map, ant.pos, self.pos, self.core)))
                    .then_some((index, range))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1));
        if let Some((index, _)) = nearest {
            let ant = &mut self.encounter.ants[index];
            ant.dormant = false;
            if ant.last_seen.is_some() {
                ant.alerted = true;
                self.sounds.alert_sound.get_or_insert(Sound::Ant(AntSound::Alert, ant.voice()));
            }
            self.encounter.encounter_delay = ENCOUNTER_INTERVAL;
        }
    }

    fn tick_waves(&mut self, map: &Map) {
        if self.encounter.wave_delay > 0.0 || self.loadout.hp == 0 {
            return;
        }
        let definition = self.chapter.definition();
        let start = definition.spawns.len();
        if self.encounter.ants[start..].iter().filter(|ant| ant.active && ant.hp > 0).take(2).count() == 2 {
            return;
        }
        let vault_alarm = self.chapter == crate::Chapter::Vault;
        if vault_alarm {
            if let Some((index, left)) = self.encounter.pressure_warning {
                let origin = self.encounter.ants[index].pos;
                if !self.core || distance(self.pos, origin) < BURROW_CLEARANCE || !self.spawn_clear_of_ants(index) {
                    self.encounter.pressure_warning = None;
                } else {
                    if left <= 0.0 {
                        self.encounter.pressure_warning = None;
                        self.start_burrow(index);
                    }
                    return;
                }
            }
        }
        let mut next = start;
        let requirements = ActivationState::from_game(self);
        for wave in &definition.waves {
            let end = next + wave.count;
            if requirements.met(wave.requires) && distance(self.pos, wave.stand) < if vault_alarm { 8.0 } else { 1.9 } {
                let ready = (next..end).find(|&index| {
                    let ant = &self.encounter.ants[index];
                    !ant.active
                        && ant.hp > 0
                        && (BURROW_CLEARANCE..=if vault_alarm { 8.0 } else { BURROW_TRIGGER })
                            .contains(&distance(self.pos, ant.pos))
                        && visible(map, self.pos, ant.pos, self.core)
                        && self.spawn_clear_of_ants(index)
                });
                if let Some(index) = ready {
                    if vault_alarm {
                        self.encounter.pressure_warning = Some((index, 0.8));
                        self.sounds.sound = Some(Sound::Mechanism);
                        return;
                    }
                    self.start_burrow(index);
                    return;
                }
            }
            next = end;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{point, Chapter};

    #[test]
    fn survey_wave_uses_an_open_vent_when_the_first_is_hidden() {
        let chapter = Chapter::Survey;
        let definition = chapter.definition();
        let wave = &definition.waves[0];
        let first = definition.spawns.len();
        let mut game = chapter.begin(None);
        game.pos = point(wave.stand.x - 0.017, wave.stand.y);
        for ant in &mut game.encounter.ants[..first] {
            ant.hp = 0;
        }
        let map = game.level(&chapter.layout());
        assert!(wave.vents.iter().all(|&vent| visible(&map, game.pos, vent, false)));

        let mut blocked = map;
        let hidden = wave.vents[0];
        let x = ((wave.stand.x + hidden.x) * 0.5) as usize;
        let y = ((wave.stand.y + hidden.y) * 0.5) as usize;
        blocked[y][x] = b'Z';
        assert!(!visible(&blocked, game.pos, wave.vents[0], false));
        assert!(visible(&blocked, game.pos, wave.vents[1], false));
        game.tick_waves(&blocked);
        assert!(!game.enemy_active(first));
        assert!(game.enemy_active(first + 1));
        assert!(!game.enemy_active(first + 2));
        assert_eq!(game.encounter.wave_delay, BURROW_INTERVAL);
        game.tick_waves(&map);
        assert!(!game.enemy_active(first));

        game.encounter.wave_delay = 0.0;
        game.tick_waves(&map);
        assert!(game.enemy_active(first));
        game.encounter.wave_delay = 0.0;
        game.tick_waves(&map);
        assert!(!game.enemy_active(first + 2));
    }
}
