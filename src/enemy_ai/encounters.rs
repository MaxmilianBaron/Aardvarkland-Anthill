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
        self.wave_delay = (self.wave_delay - dt).max(0.0);
        self.encounter_delay = if self.encounter_delay <= dt + 0.000_001 {
            0.0
        } else {
            self.encounter_delay - dt
        };
        self.activate_ants(true);
        if let Some((_,left)) = &mut self.pressure_warning { *left -= dt; }
        self.tick_waves(map);
        self.wake_nearest_patrol(map);
    }

    fn start_burrow(&mut self, index: usize) {
        self.active_ants[index] = true;
        self.ants[index].emergence = EMERGENCE_TIME;
        self.wave_delay = BURROW_INTERVAL;
        if distance(self.pos,self.ants[index].pos)<=BURROW_TRIGGER+1.0 {
            self.burrow_sound = Some(Sound::Burrow);
        }
    }

    pub(crate) fn enemy_active(&self, index: usize) -> bool {
        // A dormant patrol already has a body. Only its decision-making is paused.
        self.active_ants.get(index).copied().unwrap_or(false)
    }

    fn spawn_clear_of_ants(&self, index: usize) -> bool {
        let spawn = &self.ants[index];
        self.ants.iter().zip(&self.active_ants).all(|(other, active)| {
            !active || other.hp == 0 || distance(spawn.pos, other.pos) >= spawn.radius() + other.radius()
        })
    }

    pub(crate) fn activate_ants(&mut self, allow_buried: bool) {
        if self.loadout.hp==0 { return; }
        let requirements = ActivationState::from_game(self);
        for (index, spawn) in self.chapter.definition().spawns.iter().enumerate() {
            let ant = &self.ants[index];
            if self.active_ants[index] || ant.hp==0 { continue; }
            let buried = matches!(spawn.when, Activation::Buried);
            let range = distance(ant.pos, self.pos);
            let ready = if buried {
                allow_buried && self.wave_delay==0.0 && (BURROW_CLEARANCE..=BURROW_TRIGGER).contains(&range)
            } else {
                self.encounter_delay==0.0 && requirements.met(spawn.when)
            };
            if !ready { continue; }
            let has_room = range >= ant.radius() + PLAYER_RADIUS && self.spawn_clear_of_ants(index);
            if has_room && self.wave_delay==0.0 {
                self.start_burrow(index);
                self.encounter_delay = ENCOUNTER_INTERVAL;
                break;
            }
        }
    }

    fn wake_nearest_patrol(&mut self, map: &Map) {
        if self.encounter_delay>0.0 || self.loadout.hp==0 { return; }
        let nearest=self.ants.iter().enumerate()
            .filter(|(index,ant)|self.active_ants[*index] && ant.dormant && ant.hp>0)
            .filter_map(|(index,ant)| {
                let range=distance(self.pos,ant.pos);
                (ant.last_seen.is_some()
                    || (range<PATROL_WAKE_RANGE && visible(map,ant.pos,self.pos,self.core)))
                    .then_some((index,range))
            })
            .min_by(|a,b|a.1.total_cmp(&b.1));
        if let Some((index,_))=nearest {
            let ant=&mut self.ants[index];
            ant.dormant=false;
            if ant.last_seen.is_some() {
                ant.alerted=true;
                self.alert_sound.get_or_insert(Sound::Ant(AntSound::Alert,ant.voice()));
            }
            self.encounter_delay=ENCOUNTER_INTERVAL;
        }
    }

    fn tick_waves(&mut self, map: &Map) {
        if self.wave_delay>0.0 || self.loadout.hp==0 { return; }
        let definition=self.chapter.definition();
        let start=definition.spawns.len();
        if self.ants[start..].iter().zip(&self.active_ants[start..])
            .filter(|(ant,active)|**active && ant.hp>0).take(2).count()==2 {
            return;
        }
        let vault_alarm = self.chapter == crate::Chapter::Vault && !crate::linear_campaign::reference_fixtures();
        if vault_alarm {
            if let Some((index,left))=self.pressure_warning {
                let origin=self.ants[index].pos;
                if !self.core || distance(self.pos,origin)<BURROW_CLEARANCE || !self.spawn_clear_of_ants(index) {
                    self.pressure_warning=None;
                } else {
                    if left<=0.0 {
                        self.pressure_warning=None;
                        self.start_burrow(index);
                    }
                    return;
                }
            }
        }
        let mut next=start;
        let requirements=ActivationState::from_game(self);
        for wave in definition.waves {
            let end=next+wave.count;
            if requirements.met(wave.requires) && distance(self.pos,wave.stand)<if vault_alarm {8.0} else {1.9} {
                let ready=(next..end).find(|&index| {
                    let ant=&self.ants[index];
                    !self.active_ants[index] && ant.hp>0
                        && (BURROW_CLEARANCE..=if vault_alarm {8.0} else {BURROW_TRIGGER}).contains(&distance(self.pos,ant.pos))
                        && visible(map,self.pos,ant.pos,self.core)
                        && self.spawn_clear_of_ants(index)
                });
                if let Some(index)=ready {
                    if vault_alarm {
                        self.pressure_warning=Some((index,0.8));
                        self.sound=Some(Sound::Mechanism);
                        return;
                    }
                    self.start_burrow(index);
                    return;
                }
            }
            next=end;
        }
    }

}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{point, Chapter};

    #[test]
    fn survey_wave_uses_an_open_vent_when_the_first_is_hidden() {
        let chapter=Chapter::SURVEY;
        let definition=chapter.definition();
        let wave=&definition.waves[1];
        let first=definition.spawns.len()+definition.waves[0].count;
        let mut game=chapter.begin(None);
        game.pos=point(wave.stand.x-0.017,wave.stand.y);
        let map=game.level(&chapter.layout());
        assert!(wave.vents.iter().all(|&vent|visible(&map,game.pos,vent,false)));

        let mut blocked=map;
        let hidden=wave.vents[0];
        let x=((wave.stand.x+hidden.x)*0.5) as usize;
        let y=((wave.stand.y+hidden.y)*0.5) as usize;
        blocked[y][x]=b'Z';
        assert!(!visible(&blocked,game.pos,wave.vents[0],false));
        assert!(visible(&blocked,game.pos,wave.vents[1],false));
        game.tick_waves(&blocked);
        assert!(!game.enemy_active(first));
        assert!(game.enemy_active(first+1));
        assert!(!game.enemy_active(first+2));
        assert_eq!(game.wave_delay,BURROW_INTERVAL);
        game.tick_waves(&map);
        assert!(!game.enemy_active(first));

        game.wave_delay=0.0;
        game.tick_waves(&map);
        assert!(game.enemy_active(first));
        game.wave_delay=0.0;
        game.tick_waves(&map);
        assert!(!game.enemy_active(first+2));
    }
}
