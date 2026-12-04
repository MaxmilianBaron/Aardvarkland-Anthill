use super::*;

pub(super) const OPEN_TIME:f32=0.85;
pub(super) const LIFT_BOARD_TIME:f32=3.10;
pub(super) const LIFT_ASCENT:f32=0.95;
#[derive(Clone)]
pub(super) struct Game {
    pub(super) pos:Point, pub(super) angle:f32, pub(super) core:bool, pub(super) objective_at:Option<f32>, pub(super) relay_sent_at:Option<f32>, pub(super) spillway_gate:[f32;2], pub(super) secret_exit:bool, pub(super) survey_markers:u8, pub(super) survey_gate:f32, pub(super) finished:bool, pub(super) chapter:Chapter, pub(super) episode_time:f32, pub(super) results_age:f32, pub(super) death_age:f32, pub(super) hurt_side:f32, pub(super) pickup_flash:Option<(u32,f32)>, pub(super) spit_cd:f32, pub(super) survey:automap::Survey,
    pub(super) wave_delay:f32, pub(super) encounter_delay:f32, pub(super) ants:Vec<Ant>, pub(super) active_ants:Vec<bool>, pub(super) hp:u8, pub(super) armor:u8, pub(super) blood:Vec<Blood>, pub(super) acid:Vec<Acid>, pub(super) tongue:f32, pub(super) pulse:f32, pub(super) pulse_cd:f32, pub(super) hurt:f32,
    pub(super) view_floor:f32, pub(super) velocity:Point, pub(super) gait:f32, pub(super) stride:f32, pub(super) lean:f32, pub(super) sound:Option<Sound>, pub(super) ant_sound:Option<Sound>, pub(super) tool:Tool, pub(super) next_tool:Option<Tool>, pub(super) swap:f32, pub(super) owned:bool, pub(super) ammo:u8, pub(super) riveter:bool, pub(super) repeater:bool, pub(super) repeat_cd:f32, pub(super) rivets:u8,  pub(super) rivet_reload:f32, pub(super) cache:bool, pub(super) time:f32, pub(super) door:f32,
    pub(super) collected:Vec<bool>, pub(super) secret_progress:Vec<(f32,bool)>, pub(super) secret_notice:Option<(&'static str,f32)>, pub(super) armory_door:f32, pub(super) cache_door:f32, pub(super) core_gate:f32, pub(super) lift_gate:f32, pub(super) lift_timer:f32,
    pub(super) lift_ride:f32, pub(super) lift_found:bool, pub(super) armory_found:bool,
    pub(super) portrait_hurt:f32,
}
impl Game {
    pub(super) fn new()->Self { Chapter::BURROW.begin(None) }
    pub(super) fn at_entry(chapter:Chapter)->Self {
        let map=chapter.definition();
        Self{pos:map.entry,angle:map.angle,core:false,objective_at:None,relay_sent_at:None,spillway_gate:[0.0;2],secret_exit:false,survey_markers:0,survey_gate:0.0,finished:false,chapter,episode_time:0.0,results_age:0.0,death_age:0.0,hurt_side:0.0,pickup_flash:None,spit_cd:0.0,survey:[0;H],
             wave_delay:0.0, encounter_delay:0.0, ants:map.spawns.iter().map(|spawn|spawn.create())
                 .chain(map.waves.iter().flat_map(|wave|(0..wave.count).map(|index|wave.spawn(index)))).collect(),
             active_ants:map.spawns.iter().map(|spawn|matches!(spawn.when,Activation::Always | Activation::Nearby))
                 .chain(std::iter::repeat_n(false,chapter.foes()-map.spawns.len())).collect(),
             hp:PLAYER_HP,armor:0,blood:Vec::new(),acid:Vec::new(),tongue:0.0,pulse:0.0,pulse_cd:0.0,hurt:0.0,
             view_floor:map.geometry.floor(map.entry),velocity:point(0.0,0.0),gait:0.0,stride:0.0,lean:0.0,sound:None,ant_sound:None,
             tool:Tool::Tongue,next_tool:None,swap:0.0,owned:false,ammo:0,riveter:false,repeater:false,repeat_cd:0.0,rivets:0,rivet_reload:0.0,cache:false,time:0.0,door:0.0,
             collected:vec![false;map.pickups.len()],secret_progress:vec![(0.0,false);map.secrets.len()],secret_notice:None,armory_door:0.0,cache_door:0.0,core_gate:0.0,lift_gate:0.0,lift_timer:0.0,
             lift_ride:0.0,lift_found:false,armory_found:false,portrait_hurt:0.0}
    }
    pub(super) fn secrets(&self)->usize {
        [self.armory_found,self.cache,self.lift_found].into_iter().filter(|found|*found).count()
            + self.secret_progress.iter().filter(|(_,found)|*found).count()
    }
    pub(super) fn objective(&mut self) {
        let map=self.chapter.definition();
        if let Some(update)=map.update { update(self); }
        for (index,pickup) in map.pickups.iter().enumerate() {
            if self.collected[index] || !pickup.when.met(self) || distance(self.pos,pickup.pos)>=pickup.radius { continue; }
            if pickup.kind.collect(self) {
                self.collected[index]=true;
                self.sound.get_or_insert(Sound::Click);
            }
        }
        for (secret,(motion,found)) in map.secrets.iter().zip(&mut self.secret_progress) {
            if !*found && *motion>=OPEN_TIME && secret.discovery.iter().any(|&p|distance(self.pos,p)<0.58) {
                *found=true;
                self.secret_notice=Some((secret.name,self.time+2.25));
            }
        }
        self.activate_ants(false);
        if self.door_open() && (map.exit.reached)(self.pos) { self.finished=true; }
    }
    pub(super) fn armory_open(&self)->bool { self.armory_door>=OPEN_TIME }
    pub(super) fn cache_open(&self)->bool { self.cache_door>=OPEN_TIME }
    pub(super) fn door_open(&self)->bool { self.door>=OPEN_TIME }
    pub(super) fn next_chapter(&self)->Option<Chapter> {
        if self.chapter==Chapter::ROOTS && self.secret_exit {
            Some(Chapter::SURVEY)
        } else {
            self.chapter.next()
        }
    }
    pub(super) fn level(&self,map:&Map)->Map {
        let definition=self.chapter.definition();
        let mut current=*map;
        if self.door_open() {
            for &(x,y) in definition.exit.tiles { current[y][x]=b'.'; }
        }
        for (secret,(motion,_)) in definition.secrets.iter().zip(&self.secret_progress) {
            if *motion>=OPEN_TIME {
                for &(x,y) in secret.doors { current[y][x]=b'.'; }
            }
        }
        if self.chapter==Chapter::SURVEY && self.survey_gate>=OPEN_TIME {
            let (x,y)=lost_survey::ARCHIVE_GATE;
            current[y][x]=b'.';
        }
        if self.chapter==Chapter::SPILLWAY {
            for tile in current.iter_mut().flatten() {
                if spillway::CROSSINGS.iter().zip(self.spillway_gate).any(|(crossing,phase)| *tile==crossing.gate && phase>=OPEN_TIME) {
                    *tile=b'.';
                }
            }
        }
        if self.core && self.core_gate<OPEN_TIME {
            for tile in current.iter_mut().flatten() {
                if *tile==b'G' { *tile=b'Q'; }
            }
        }
        if !definition.burrow_mechanisms { return current; }
        for ((x,y),open) in [
            (ARMORY_DOOR,self.armory_open()),(CACHE_DOOR,self.cache_open()),
            (LIFT_ENTRY,self.lift_gate>=OPEN_TIME && (self.lift_boarding() || self.lift_ride>0.0)),
            (LIFT_UPPER_GATE,self.lift_ride>=LIFT_ASCENT),
        ] { if open { current[y][x]=b'.'; } }
        current
    }
    pub(super) fn lift_boarding(&self)->bool { self.lift_timer>0.0 && self.lift_ride==0.0 }
    pub(super) fn on_lift(&self)->bool {
        self.chapter.definition().burrow_mechanisms
            && self.pos.x.floor() as usize==LIFT_ENTRY.0 && self.pos.y.floor() as usize==LIFT_ENTRY.1
    }
    pub(super) fn door_motion(&self,material:u8)->Option<f32> {
        let phase=match material {
            b'D'|b'F'=>self.door,
            b'd' if self.chapter==Chapter::SURVEY=>self.survey_gate,
            b'5' if self.chapter==Chapter::SPILLWAY=>self.spillway_gate[0],
            b'6' if self.chapter==Chapter::SPILLWAY=>self.spillway_gate[1],
            b'A'=>self.armory_door,
            b'C'=>self.cache_door,
            b'G'|b'Q'=>self.core_gate,
            b'L'=>self.lift_gate,
            b'U'=>((self.lift_ride-0.18)/(LIFT_ASCENT-0.18)).clamp(0.0,1.0)*OPEN_TIME,
            _=>{
                let index=self.chapter.definition().secrets.iter().position(|secret|secret.material==material)?;
                self.secret_progress[index].0
            }
        };
        let t=(phase/OPEN_TIME).clamp(0.0,1.0);
        Some(t*t*(3.0-2.0*t))
    }
    pub(super) fn platform_height(&self)->f32 {
        if self.lift_ride==0.0 { return 0.22; }
        let t=(self.lift_ride/LIFT_ASCENT).clamp(0.0,1.0);
        0.22+0.22*t*t*(3.0-2.0*t)
    }
    pub(super) fn use_control(&mut self,map:&Map)->bool {
        if self.use_exit(map) { return true; }
        let edge=trace(map,self.pos,self.angle.cos(),self.angle.sin(),self.core,|_,_,_|{});
        if edge.distance>1.40 { return false; }
        let tile=(edge.x as usize,edge.y as usize);
        if self.chapter==Chapter::ROOTS && tile==roots::LOST_SURVEY_PANEL && self.secret_progress[3].1 {
            self.sound=Some(if self.core { Sound::Mechanism } else { Sound::Click });
            if self.core {
                self.secret_exit=true;
                self.finished=true;
            }
            return true;
        }
        if self.chapter==Chapter::SURVEY {
            if let Some(index)=lost_survey::MARKERS.iter().position(|&marker|marker==tile) {
                if index==usize::from(self.survey_markers) {
                    self.survey_markers+=1;
                    self.sound=Some(Sound::SurveyTone(index as u8));
                } else {
                    self.sound=Some(Sound::Click);
                }
                return true;
            }
        }
        if let Some(index)=self.chapter.definition().secrets.iter().position(|secret|secret.doors.contains(&tile)) {
            if self.secret_progress[index].0==0.0 {
                self.secret_progress[index].0=0.0001;
                self.sound=Some(Sound::Mechanism);
                return true;
            }
        }
        if self.chapter==Chapter::SPILLWAY {
            if let Some(index)=spillway::CROSSINGS.iter().position(|crossing|crossing.panel==tile) {
                if self.spillway_gate[index]==0.0 {
                    self.spillway_gate[index]=0.0001;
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
            if self.door==0.0 {
                self.door=0.0001;
                self.sound=Some(Sound::Mechanism);
                if self.chapter == Chapter::RELAY {
                    self.relay_sent_at=Some(self.time);
                }
            }
            return true;
        }
        if !self.chapter.definition().burrow_mechanisms { return false; }
        match (edge.x as usize,edge.y as usize) {
            ARMORY_SWITCH if self.armory_door==0.0=>self.armory_door=0.0001,
            CACHE_DOOR if self.cache_door==0.0=>self.cache_door=0.0001,
            LIFT_SWITCH if self.core && self.lift_ride==0.0 && self.lift_timer==0.0=>self.lift_timer=LIFT_BOARD_TIME,
            LIFT_SWITCH if !self.core=> {
                self.sound.get_or_insert(Sound::Click);
                return true;
            }
            ARMORY_SWITCH|CACHE_DOOR|LIFT_SWITCH=>return true,
            _=>return false,
        }
        self.sound=Some(Sound::Mechanism);
        true
    }
    pub(super) fn facing_exit(&self,map:&Map)->bool {
        let exit=self.chapter.definition().exit;
        if exit.lever || self.door>0.0 { return false; }
        let edge=trace(map,self.pos,self.angle.cos(),self.angle.sin(),self.core,|_,_,_|{});
        edge.distance<=1.40 && (edge.x as usize,edge.y as usize)==exit.control
    }
    pub(super) fn use_exit(&mut self,map:&Map)->bool {
        if !self.facing_exit(map) { return false; }
        if self.chapter.definition().exit.ready(self) {
            self.door=0.0001;
            self.sound=Some(Sound::Mechanism);
        } else {
            self.sound=Some(Sound::Click);
        }
        true
    }
    pub(super) fn kills(&self)->usize { self.ants[..self.chapter.foes()].iter().filter(|ant|ant.hp==0).count() }
    pub(super) fn items(&self)->usize { self.collected.iter().filter(|&&taken|taken).count() }
    pub(super) fn complete_clear(&self)->bool {
        self.finished && self.hp>0 && self.kills()==self.ants.len()
            && self.items()==self.chapter.item_total() && self.secrets()==self.chapter.definition().secret_total
    }
    pub(super) fn walk_player(&mut self,map:&Map,dx:f32,dy:f32) {
        let ants=&self.ants;
        walk_blocked(map,&mut self.pos,dx,dy,self.core,&|from,next|
            ants.iter().zip(&self.active_ants).any(|(ant,active)|*active && ant.hp>0
                && body_blocks(from,next,ant.pos,PLAYER_RADIUS+ant.radius())));
    }
    pub(super) fn move_player(&mut self,map:&Map,forward:f32,side:f32,sprint:bool,dt:f32) {
        if self.lift_ride>0.0 && self.lift_ride<LIFT_ASCENT && self.on_lift() {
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
