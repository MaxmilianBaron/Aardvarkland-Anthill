use super::*;
use crate::map_progress::{MapProgress, sliding_motion, start_opening};
use crate::weapons::PlayerLoadout;

pub(super) use crate::map_progress::OPEN_TIME;

#[derive(Clone)]
pub(super) struct Game {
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
    pub(super) view_floor: f32,
    pub(super) velocity: Point,
    pub(super) gait: f32,
    pub(super) stride: f32,
    pub(super) lean: f32,

    pub(super) ants: Vec<Ant>,
    pub(super) active_ants: Vec<bool>,
    pub(super) wave_delay: f32,
    pub(super) pressure_warning: Option<(usize,f32)>,
    pub(super) encounter_delay: f32,
    pub(super) blood: Vec<Blood>,
    pub(super) acid: Vec<Acid>,
    pub(super) tongue: f32,
    pub(super) pulse: f32,
    pub(super) pulse_cd: f32,
    pub(super) fire_buffer: u8,
    pub(super) spit_cd: f32,
    pub(super) repeat_cd: f32,
    pub(super) rivet_reload: f32,
    pub(super) next_tool: Option<Tool>,
    pub(super) swap: f32,
    pub(super) death_age: f32,
    pub(super) hurt: f32,
    pub(super) hurt_side: f32,
    pub(super) portrait_hurt: f32,
    pub(super) pickup_flash: Option<(u32, f32)>,

    pub(super) sound: Option<Sound>,
    pub(super) ant_sound: Option<Sound>,
    pub(super) alert_sound: Option<Sound>,
    pub(super) impact_sound: Option<Sound>,
    pub(super) player_sound: Option<Sound>,
    pub(super) burrow_sound: Option<Sound>,
}

impl Game {
    pub(super) fn new() -> Self {
        Chapter::BURROW.begin(None)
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
            view_floor: map.geometry.floor(map.entry),
            velocity: point(0.0, 0.0),
            gait: 0.0,
            stride: 0.0,
            lean: 0.0,
            ants: map.spawns.iter().map(|spawn| spawn.create())
                .chain(map.waves.iter().flat_map(|wave| (0..wave.count).map(|index| wave.spawn(index))))
                .collect(),
            active_ants: map.spawns.iter().map(|spawn| matches!(spawn.when, Activation::Always | Activation::Nearby))
                .chain(std::iter::repeat_n(false, chapter.foes() - map.spawns.len()))
                .collect(),
            wave_delay: 0.0,
            pressure_warning: None,
            encounter_delay: 0.0,
            blood: Vec::new(),
            acid: Vec::new(),
            tongue: 0.0,
            pulse: 0.0,
            pulse_cd: 0.0,
            fire_buffer: 0,
            spit_cd: 0.0,
            repeat_cd: 0.0,
            rivet_reload: 0.0,
            next_tool: None,
            swap: 0.0,
            death_age: 0.0,
            hurt: 0.0,
            hurt_side: 0.0,
            portrait_hurt: 0.0,
            pickup_flash: None,
            sound: None,
            ant_sound: None,
            alert_sound: None,
            impact_sound: None,
            player_sound: None,
            burrow_sound: None,
        }
    }

    pub(super) fn sounds(&self)->[Option<Sound>;6] {
        [self.sound,self.alert_sound,self.impact_sound,self.ant_sound,self.burrow_sound,self.player_sound]
    }
    pub(super) fn take_sounds(&mut self)->[Option<Sound>;6] {
        [self.sound.take(),self.alert_sound.take(),self.impact_sound.take(),
         self.ant_sound.take(),self.burrow_sound.take(),self.player_sound.take()]
    }
    pub(super) fn secrets(&self)->usize {
        [self.map_progress.armory_found,self.map_progress.cache,self.map_progress.lift_found].into_iter().filter(|found|*found).count()
            + self.map_progress.secret_progress.iter().filter(|(_,found)|*found).count()
    }
    pub(super) fn objective(&mut self) {
        let map=self.chapter.definition();
        if let Some(update)=map.update { update(self); }
        for (index,pickup) in map.pickups.iter().enumerate() {
            if self.collected[index] || distance(self.pos,pickup.pos)>=pickup.radius { continue; }
            if pickup.kind.collect(self) {
                self.collected[index]=true;
                self.sound.get_or_insert(Sound::Click);
            }
        }
        for (secret,(motion,found)) in map.secrets.iter().zip(&mut self.map_progress.secret_progress) {
            if !*found && *motion>=OPEN_TIME && secret.discovery.iter().any(|&p|distance(self.pos,p)<0.58) {
                *found=true;
                self.map_progress.secret_notice=Some((secret.name,self.time+2.25));
            }
        }
        self.activate_ants(false);
    }
    pub(super) fn armory_open(&self)->bool { self.map_progress.armory_door>=OPEN_TIME }
    pub(super) fn cache_open(&self)->bool { self.map_progress.cache_door>=OPEN_TIME }
    pub(super) fn door_open(&self)->bool { self.map_progress.door>=OPEN_TIME }
    pub(super) fn next_chapter(&self)->Option<Chapter> {
        if self.chapter==Chapter::ROOTS && self.map_progress.secret_exit {
            Some(Chapter::SURVEY)
        } else {
            self.chapter.next()
        }
    }
    pub(super) fn level(&self,map:&Map)->Map {
        let definition=self.chapter.definition();
        let progress = &self.map_progress;
        let mut current=*map;
        definition.exit.door.clear_passage(&mut current, progress.door);
        if self.chapter == Chapter::BURROW && linear_campaign::reference_fixtures() && self.door_open() {
            for &(x, y) in forward_route::AMBER_SHORTCUT { current[y][x] = b'.'; }
        }
        for (secret, (phase, _)) in definition.secrets.iter().zip(&progress.secret_progress) {
            secret.door.clear_passage(&mut current, *phase);
        }
        if self.chapter==Chapter::SURVEY && linear_campaign::reference_fixtures() && self.map_progress.survey_gate>=OPEN_TIME {
            for &(x,y) in lost_survey::ARCHIVE_GATE { current[y][x]=b'.'; }
        }
        if self.chapter==Chapter::SPILLWAY && linear_campaign::reference_fixtures() {
            for (crossing, phase) in spillway::CROSSINGS.iter().zip(self.map_progress.spillway_gate) {
                if phase>=OPEN_TIME {
                    for &(x,y) in crossing.tiles { current[y][x]=b'.'; }
                }
            }
        }
        if self.core && progress.core_gate<OPEN_TIME {
            for tile in current.iter_mut().flatten() {
                if *tile==b'G' { *tile=b'Q'; }
            }
        }
        sectors::close(self.chapter,&mut current,progress.sector_gates,self.core);
        if !linear_campaign::reference_fixtures() {
            if let Some(((x,y),half)) = linear_campaign::mission(self.chapter).drawbridge {
                let phase = match self.chapter {
                    Chapter::Relay if progress.relay_crystal_at.is_some() => progress.core_gate,
                    Chapter::Spillway => {
                        linear_campaign::floodway::open_gallery(&mut current, progress.spillway_gate[0]);
                        progress.spillway_gate[1]
                    }
                    _ => 0.0,
                };
                if phase < OPEN_TIME {
                    let deck=map.floor_at(x as i32,y as i32)+1.55*(1.0-map_progress::sliding_motion(phase));
                    current.set_floor_strip(x,y-half,y+half,deck);
                }
            }
        }
        if !definition.burrow_mechanisms { return current; }
        burrow::ARMORY_GATE.clear_passage(&mut current, progress.armory_door);
        burrow::CACHE_GATE.clear_passage(&mut current, progress.cache_door);
        for ((x,y),open) in [
            (LIFT_ENTRY,progress.lift.platform_accessible()),
            (LIFT_UPPER_GATE,progress.lift.at_upper_landing()),
        ] { if open { current[y][x]=b'.'; } }
        current.set_moving_floor(LIFT_ENTRY, self.platform_height());
        current
    }
    pub(super) fn on_lift(&self)->bool {
        self.chapter.definition().burrow_mechanisms
            && self.pos.x.floor() as usize==LIFT_ENTRY.0 && self.pos.y.floor() as usize==LIFT_ENTRY.1
    }
    pub(super) fn centered_on_lift(&self)->bool {
        self.on_lift()
            && (PLAYER_RADIUS..=1.0-PLAYER_RADIUS).contains(&self.pos.x.fract())
            && (PLAYER_RADIUS..=1.0-PLAYER_RADIUS).contains(&self.pos.y.fract())
    }
    pub(super) fn occupies_lift(&self)->bool {
        let (x,y)=(LIFT_ENTRY.0 as f32,LIFT_ENTRY.1 as f32);
        (x-PLAYER_RADIUS..=x+1.0+PLAYER_RADIUS).contains(&self.pos.x)
            && (y-PLAYER_RADIUS..=y+1.0+PLAYER_RADIUS).contains(&self.pos.y)
    }
    pub(super) fn door_motion(&self,material:u8)->Option<f32> {
        let definition = self.chapter.definition();
        let progress = &self.map_progress;
        let phase=match material {
            b'@'|b'%'|b'&'=>progress.sector_gates[sectors::gate_index(material)?],
            b'D'|b'F'=>return Some(definition.exit.door.motion(progress.door)),
            b'd' if self.chapter==Chapter::SURVEY=>progress.survey_gate,
            b'5' if self.chapter==Chapter::SPILLWAY=>progress.spillway_gate[0],
            b'6' if self.chapter==Chapter::SPILLWAY=>progress.spillway_gate[1],
            b'A'=>return Some(burrow::ARMORY_GATE.motion(progress.armory_door)),
            b'C'=>return Some(burrow::CACHE_GATE.motion(progress.cache_door)),
            b'G'|b'Q'=>progress.core_gate,
            b'L'=>progress.lift.lower_opening(),
            b'U'=>progress.lift.upper_opening(),
            _ => {
                let (index, secret) = definition.secrets.iter().enumerate()
                    .find(|(_, secret)| secret.door.material == material)?;
                return Some(secret.door.motion(progress.secret_progress[index].0));
            }
        };
        Some(sliding_motion(phase))
    }
    pub(super) fn platform_height(&self)->f32 {
        self.map_progress.lift.height()
    }
    pub(super) fn use_control(&mut self,map:&Map)->bool {
        if let Some(reading) = self.map_progress.reading {
            if reading.in_range(self.pos) {
                self.log_bearing(reading);
                return true;
            }
            self.map_progress.reading = None;
        }
        if self.map_progress.pumps.active { self.operate_pump(linear_campaign::pumps::Bank::Meter); return true; }
        if self.map_progress.tuner.active() { self.lock_transmitter(); return true; }
        if self.use_exit(map) { return true; }
        let (sin,cos)=self.angle.sin_cos();
        let edge=trace(map,self.pos,cos,sin,self.core,|_,_,_|{});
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
        if edge.distance>linear_campaign::INSTRUMENT_REACH { return false; }
        let tile=(edge.x as usize,edge.y as usize);
        let remote_instrument= !linear_campaign::reference_fixtures() && match self.chapter {
            Chapter::Survey=>linear_campaign::markers().contains(&tile),
            Chapter::Relay=>map[tile.1][tile.0]==linear_campaign::transmitter::MATERIAL,
            _=>false,
        };
        if !remote_instrument && edge.distance>1.40 {return false;}
        if self.chapter == Chapter::Relay && map[tile.1][tile.0] == linear_campaign::transmitter::MATERIAL {
            self.map_progress.tuner.open();
            return true;
        }
        let plan=sectors::plan(self.chapter);
        if plan.exit.faces_panel(edge,cos,sin) {
            if self.can_depart() {
                self.finished=true;
                self.sound=Some(Sound::Mechanism);
            } else {
                self.sound=Some(Sound::Click);
            }
            return true;
        }
        if let Some(index)=plan.links.iter().position(|link|link.faces_panel(edge,cos,sin)) {
            let state=sectors::gate_state(self.map_progress.sector_gates,index);
            let needs_mark = self.chapter == Chapter::SURVEY && !linear_campaign::reference_fixtures()
                && usize::from(self.map_progress.survey_markers) <= index;
            if needs_mark {
                self.sound = Some(Sound::Click);
                return true;
            }
            if state==sectors::GateState::Ready {
                start_opening(&mut self.map_progress.sector_gates[index]);
                self.sound=Some(Sound::Mechanism);
                self.map_progress.sector_notice=Some((index,self.time+3.0));
            }
            if self.chapter == Chapter::BURROW && linear_campaign::reference_fixtures() && index == 2 && state != sectors::GateState::Locked
                && self.chapter.definition().exit.ready(self) {
                self.start_exit_door();
            } else if state==sectors::GateState::Locked {
                self.sound=Some(Sound::Click);
            }
            return true;
        }
        if self.chapter==Chapter::ROOTS && roots::is_survey_exit(tile) && self.map_progress.secret_progress[roots::LOST_SURVEY_SECRET].1 {
            if self.core && self.map_progress.survey_exit_prompt {
                self.map_progress.survey_exit_prompt=false;
                self.map_progress.secret_exit=true;
                self.finished=true;
                self.sound=Some(Sound::Mechanism);
            } else {
                self.map_progress.survey_exit_prompt=self.core;
                self.sound=Some(Sound::Click);
            }
            return true;
        }
        if self.chapter==Chapter::SURVEY {
            if let Some(index)=linear_campaign::markers().iter().position(|&marker|marker==tile) {
                if index==usize::from(self.map_progress.survey_markers) {
                    if !linear_campaign::reference_fixtures() {
                        self.map_progress.reading = Some(linear_campaign::survey::Reading::new(index, self.pos));
                        self.sound = Some(Sound::SurveyTone(index as u8));
                        return true;
                    }
                    self.map_progress.survey_markers+=1;
                    if self.map_progress.survey_markers==3 { self.map_progress.archive_opened_at=Some(self.time); }
                    self.sound=Some(Sound::SurveyTone(index as u8));
                } else {
                    self.sound=Some(Sound::Click);
                }
                return true;
            }
        }
        if let Some(index)=self.chapter.definition().secrets.iter().position(|secret|secret.door.controls_at(tile)) {
            if start_opening(&mut self.map_progress.secret_progress[index].0) {
                self.sound=Some(if self.chapter==Chapter::BURROW && index==burrow::HEARTH_SECRET {
                    Sound::HearthStoneDoor
                } else { Sound::Mechanism });
                return true;
            }
        }
        if self.chapter==Chapter::SPILLWAY {
            if let Some(index)=spillway::panel_index(tile) {
                if start_opening(&mut self.map_progress.spillway_gate[index]) {
                    self.sound=Some(Sound::Mechanism);
                }
                return true;
            }
        }
        if let Some(lever)=self.chapter.lever() {
            if (edge.x as usize,edge.y as usize)!=lever { return false; }
            if !self.chapter.definition().exit.ready(self) {
                self.sound.get_or_insert(Sound::Click);
                return true;
            }
            self.start_exit_door();
            return true;
        }
        if !self.chapter.definition().burrow_mechanisms { return false; }
        for (door, phase) in [
            (burrow::ARMORY_GATE, &mut self.map_progress.armory_door),
            (burrow::CACHE_GATE, &mut self.map_progress.cache_door),
        ] {
            if door.controls_at(tile) {
                if start_opening(phase) { self.sound = Some(Sound::Mechanism); }
                return true;
            }
        }
        if tile != LIFT_SWITCH { return false; }
        if !self.core {
            self.sound.get_or_insert(Sound::Click);
        } else if self.map_progress.lift.call() {
            self.sound = Some(Sound::Mechanism);
        }
        true
    }
    pub(super) fn dismiss_survey_exit_if_out_of_range(&mut self,map:&Map) {
        if self.map_progress.survey_exit_prompt {
            let edge=trace(map,self.pos,self.angle.cos(),self.angle.sin(),self.core,|_,_,_| {});
            self.map_progress.survey_exit_prompt=self.loadout.hp>0 && edge.distance<=1.40
                && roots::is_survey_exit((edge.x as usize,edge.y as usize));
        }
    }
    pub(super) fn can_depart(&self)->bool {
        self.door_open() && self.map_progress.sector_gates[2]>=OPEN_TIME && self.chapter.definition().exit.ready(self)
    }
    pub(super) fn facing_exit(&self,map:&Map)->bool {
        let exit=self.chapter.definition().exit;
        if exit.lever || self.map_progress.door>0.0 { return false; }
        let edge=trace(map,self.pos,self.angle.cos(),self.angle.sin(),self.core,|_,_,_|{});
        edge.distance<=1.40 && exit.door.controls_at((edge.x as usize,edge.y as usize))
    }
    pub(super) fn use_exit(&mut self,map:&Map)->bool {
        if !self.facing_exit(map) { return false; }
        if self.chapter.definition().exit.ready(self) {
            self.start_exit_door();
        } else {
            self.sound=Some(Sound::Click);
        }
        true
    }
    fn start_exit_door(&mut self) {
        if start_opening(&mut self.map_progress.door) {
            self.map_progress.exit_opened_at = Some(self.time);
            self.sound = Some(Sound::Mechanism);
            if self.chapter == Chapter::RELAY {
                self.map_progress.relay_sent_at = Some(self.time);
            }
        }
    }
    pub(super) fn kills(&self)->usize { self.ants[..self.chapter.foes()].iter().filter(|ant|ant.hp==0).count() }
    pub(super) fn items(&self)->usize { self.collected.iter().filter(|&&taken|taken).count() }
    pub(super) fn complete_clear(&self)->bool {
        self.finished && self.loadout.hp>0 && self.kills()==self.ants.len()
            && self.items()==self.chapter.item_total() && self.secrets()==self.chapter.definition().secret_total
    }
    pub(super) fn walk_player(&mut self,map:&Map,dx:f32,dy:f32) {
        if self.map_progress.lift.moving() && self.on_lift() { return; }
        let ants=&self.ants;
        walk_blocked(map,&mut self.pos,dx,dy,self.core,&|from,next|
            (self.chapter==Chapter::BURROW && body_blocks(from,next,burrow::hearth::SEAT,PLAYER_RADIUS+0.29))
                || ants.iter().zip(&self.active_ants).any(|(ant,active)|*active && ant.hp>0
                    && body_blocks(from,next,ant.pos,PLAYER_RADIUS+ant.radius())));
    }
    pub(super) fn move_player(&mut self,map:&Map,forward:f32,side:f32,sprint:bool,dt:f32) {
        if self.map_progress.lift.moving() && self.on_lift() {
            self.velocity=point(0.0,0.0);
            self.update_gait(self.pos,dt);
            return;
        }
        let (sin,cos)=self.angle.sin_cos();
        let speed=(if sprint {5.6} else {3.7})/forward.hypot(side).max(1.0);
        let target=point((cos*forward-sin*side)*speed,(sin*forward+cos*side)*speed);
        let delta=point(target.x-self.velocity.x,target.y-self.velocity.y);
        let rate=if forward==0.0 && side==0.0 {29.0} else {23.0};
        let fraction=(rate*dt/delta.x.hypot(delta.y).max(0.0001)).min(1.0);
        self.velocity.x+=delta.x*fraction;
        self.velocity.y+=delta.y*fraction;
        let old=self.pos;
        let steps=(self.velocity.x.hypot(self.velocity.y)*dt/0.11).ceil().max(1.0) as usize;
        let step=dt/steps as f32;
        for _ in 0..steps {
            let from=self.pos;
            self.walk_player(map,self.velocity.x*step,self.velocity.y*step);
            if (self.pos.x-from.x).abs()<0.00001 { self.velocity.x=0.0; }
            if (self.pos.y-from.y).abs()<0.00001 { self.velocity.y=0.0; }
        }
        self.update_gait(old,dt);
    }
    pub(super) fn update_gait(&mut self,old:Point,dt:f32) {
        let dx=self.pos.x-old.x;
        let dy=self.pos.y-old.y;
        let distance=dx.hypot(dy);
        let speed=(distance/dt.max(0.001)/5.6).min(1.0);
        let blend=1.0-(-dt*13.0).exp();
        self.gait+=(speed-self.gait)*blend;
        let sideways=(-dx*self.angle.sin()+dy*self.angle.cos())/dt.max(0.001);
        self.lean+=((sideways/5.6).clamp(-1.0,1.0)-self.lean)*blend;
        self.stride+=distance;
        self.stride=self.stride.rem_euclid(1.52);
    }
}
