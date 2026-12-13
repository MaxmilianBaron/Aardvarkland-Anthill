use super::*;

impl Game {
    pub(crate) fn use_control(&mut self, map: &Map) -> bool {
        if let Some(reading) = self.map_progress.reading {
            if reading.in_range(self.pos) {
                self.log_bearing(reading);
                return true;
            }
            self.map_progress.reading = None;
        }
        if self.map_progress.pumps.active {
            self.operate_pump(linear_campaign::pumps::Bank::Meter);
            return true;
        }
        if self.map_progress.tuner.active() {
            self.lock_transmitter();
            return true;
        }
        if self.use_exit(map) {
            return true;
        }
        let (sin, cos) = self.angle.sin_cos();
        let edge = trace(map, self.pos, cos, sin, self.core, |_, _, _| {});
        if let Some(bank) = linear_campaign::pumps::facing(self, edge) {
            self.operate_pump(bank);
            return true;
        }
        if let Some(station) = linear_campaign::workshop::facing(self, edge) {
            self.workshop_input(station);
            return true;
        }
        if linear_campaign::vest_foundry::facing(self, edge) {
            self.work_at_furnace();
            return true;
        }
        if edge.distance > linear_campaign::INSTRUMENT_REACH {
            return false;
        }
        let tile = (edge.x as usize, edge.y as usize);
        let remote_instrument = match self.chapter {
            Chapter::Survey => linear_campaign::markers().contains(&tile),
            Chapter::Relay => map[tile.1][tile.0] == linear_campaign::transmitter::MATERIAL,
            _ => false,
        };
        if !remote_instrument && edge.distance > 1.40 {
            return false;
        }
        if self.chapter == Chapter::Relay && map[tile.1][tile.0] == linear_campaign::transmitter::MATERIAL {
            self.map_progress.tuner.open();
            return true;
        }
        let plan = sectors::plan(self.chapter);
        if plan.exit.faces_panel(edge, cos, sin) {
            if self.can_depart() {
                self.finished = true;
                self.sounds.sound = Some(Sound::Mechanism);
            } else {
                self.sounds.sound = Some(Sound::Click);
            }
            return true;
        }
        if let Some(index) = plan.links.iter().position(|link| link.faces_panel(edge, cos, sin)) {
            let state = sectors::gate_state(self.map_progress.sector_gates, index);
            let needs_mark = self.chapter == Chapter::Survey && usize::from(self.map_progress.survey_markers) <= index;
            if needs_mark {
                self.sounds.sound = Some(Sound::Click);
                return true;
            }
            if state == sectors::GateState::Ready {
                start_opening(&mut self.map_progress.sector_gates[index]);
                self.sounds.sound = Some(Sound::Mechanism);
                self.map_progress.sector_notice = Some((index, self.time + 3.0));
            }
            if state == sectors::GateState::Locked {
                self.sounds.sound = Some(Sound::Click);
            }
            return true;
        }

        if self.chapter == Chapter::Survey {
            if let Some(index) = linear_campaign::markers().iter().position(|&marker| marker == tile) {
                if index == usize::from(self.map_progress.survey_markers) {
                    self.map_progress.reading = Some(linear_campaign::survey::Reading::new(index, self.pos));
                    self.sounds.sound = Some(Sound::SurveyTone(index as u8));
                } else {
                    self.sounds.sound = Some(Sound::Click);
                }
                return true;
            }
        }
        if let Some(index) = self.chapter.definition().secrets.iter().position(|secret| secret.door.controls_at(tile)) {
            if start_opening(&mut self.map_progress.secret_progress[index].0) {
                self.sounds.sound = Some(
                    if self.chapter == Chapter::Burrow
                        && self.chapter.definition().secrets[index].door.material
                            == burrow::hearth::SECRET.door.material
                    {
                        Sound::HearthStoneDoor
                    } else {
                        Sound::Mechanism
                    },
                );
                return true;
            }
        }
        if self.chapter == Chapter::Spillway {
            if let Some(index) = spillway::panel_index(tile) {
                if start_opening(&mut self.map_progress.spillway_gate[index]) {
                    self.sounds.sound = Some(Sound::Mechanism);
                }
                return true;
            }
        }
        if let Some(lever) = self.chapter.lever() {
            if (edge.x as usize, edge.y as usize) != lever {
                return false;
            }
            if !self.chapter.definition().exit.ready(self) {
                self.sounds.sound.get_or_insert(Sound::Click);
                return true;
            }
            self.start_exit_door();
            return true;
        }
        false
    }
    pub(crate) fn can_depart(&self) -> bool {
        self.door_open() && self.map_progress.sector_gates[2] >= OPEN_TIME && self.chapter.definition().exit.ready(self)
    }
    pub(crate) fn facing_exit(&self, map: &Map) -> bool {
        let exit = self.chapter.definition().exit;
        if exit.lever || self.map_progress.door > 0.0 {
            return false;
        }
        let edge = trace(map, self.pos, self.angle.cos(), self.angle.sin(), self.core, |_, _, _| {});
        edge.distance <= 1.40 && exit.door.controls_at((edge.x as usize, edge.y as usize))
    }
    pub(crate) fn use_exit(&mut self, map: &Map) -> bool {
        if !self.facing_exit(map) {
            return false;
        }
        if self.chapter.definition().exit.ready(self) {
            self.start_exit_door();
        } else {
            self.sounds.sound = Some(Sound::Click);
        }
        true
    }
    fn start_exit_door(&mut self) {
        if start_opening(&mut self.map_progress.door) {
            self.map_progress.exit_opened_at = Some(self.time);
            self.sounds.sound = Some(Sound::Mechanism);
            if self.chapter == Chapter::Relay {
                self.map_progress.relay_sent_at = Some(self.time);
            }
        }
    }
}
