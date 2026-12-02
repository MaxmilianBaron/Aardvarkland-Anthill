mod simulation;
mod settings;
mod update_notes;
mod file_store;
mod profile_store;
mod desktop_error;
#[allow(dead_code)]
mod release_paths;
mod checkpoint;
mod menu;
mod relay;
mod ant_models;
mod maps;
mod burrow;
use maps::*;
use burrow::{
    AMBER, ARMORY_DOOR, ARMORY_SWITCH, ARMORY_WINDOW, CACHE, CACHE_DOOR, CELL, CELL_AMMO,
    DOOR_X, DOOR_Y, EXIT_APPROACH, EXIT_LANDING, LIFT_CELLS, LIFT_ENTRY, LIFT_MEDKIT, LIFT_SWITCH,
    LIFT_UPPER_GATE, LIFT_VIEW, LIFT_WINDOW, MEDKIT, PISTOL, RAIL_CELLS, SECRET_TOTAL, START,
    START_AMMO, VAULT_CELLS, VAULT_MEDKIT, VEST,
};
mod win32;
mod audio;
mod full_run;
mod automap;
mod foundry;
mod roots;
mod weapon_animation;
mod scene;
mod ant_animation;
mod music;
use audio::{AntSound,Sound};
use std::collections::VecDeque;
use std::f32::consts::FRAC_PI_2;
use std::time::Instant;
use win32::{HEIGHT, WIDTH};

const W: usize = 32;
const H: usize = 27;
mod world;
use world::{Geometry,Map};

#[derive(Clone,Copy,Debug,PartialEq)]
struct Point { x: f32, y: f32 }
const fn point(x:f32,y:f32)->Point { Point{x,y} }
const ITEM_TOTAL:usize=burrow::PICKUPS.len();
const VEST_SPRITE:&[u8;192*192*4]=include_bytes!("../assets/miner-breastplate.bgra");
const MEDKIT_SPRITE:&[u8;192*192*4]=include_bytes!("../assets/medkit.bgra");
const PLAYER_HP:u8=100;
const WORKER_HP:u8=36;
const GUARD_HP:u8=68;
const TONGUE_DAMAGE:u8=9;
const PULSE_DAMAGE:u8=14;
const PULSE_COOLDOWN:f32=0.75;
const WORKER_BITE:u8=15;
const GUARD_BITE:u8=25;
const ACID_DAMAGE:u8=18;
const ACID_SPEED:f32=3.45;
const MOUTH_FORWARD:f32=0.49;
const MOUTH_OFFSET:f32=0.0;
const MOUTH_HEIGHT:f32=0.73;
const OPEN_TIME:f32=0.85;
const RESONATOR_STAND:&[u8;192*192*4]=include_bytes!("../assets/resonator-stand.bgra");
const PICKUPS:&[u8;192*192*4*4]=include_bytes!("../assets/mine-pickups-finish.bgra");
const HUD: i32 = 506;
const STATUS_Y:i32=506;
const SWAP_OUT:f32=0.19;
const SWAP_IN:f32=0.25;
const SWAP_TIME:f32=SWAP_OUT+SWAP_IN;
const RESONATOR: &[u8;116*116*4] = include_bytes!("../assets/resonator-engraved.bgra");
const PORTRAIT_W:usize=424;
const PORTRAIT_H:usize=308;
const PORTRAIT:&[u8;PORTRAIT_W*PORTRAIT_H*4]=include_bytes!("../assets/hud-aardvark-neck-hd.bgra");


fn map()->Map { burrow::layout() }
fn tile(map:&Map,x:i32,y:i32)->u8 {
    if x<0 || y<0 { return b'#'; }
    map.get(y as usize).and_then(|row| row.get(x as usize)).copied().unwrap_or(b'#')
}
fn solid(map:&Map,x:i32,y:i32,core:bool)->bool {
    let t=tile(map,x,y);
    !matches!(t,b'.'|b'G') || (t==b'G' && !core)
}
fn clear(map:&Map,p:Point,core:bool)->bool {
    [-0.19,0.19].into_iter().all(|dy| [-0.19,0.19].into_iter().all(|dx|
        !solid(map,(p.x+dx).floor() as i32,(p.y+dy).floor() as i32,core)))
}
fn distance(a:Point,b:Point)->f32 { (a.x-b.x).hypot(a.y-b.y) }
const PLAYER_RADIUS:f32=0.24;

fn walk(map:&Map,p:&mut Point,dx:f32,dy:f32,core:bool) {
    walk_blocked(map,p,dx,dy,core,&|_,_|false);
}

fn walk_blocked(map:&Map,p:&mut Point,dx:f32,dy:f32,core:bool,blocked:&impl Fn(Point,Point)->bool) {
    let steps=(dx.hypot(dy)/0.11).ceil().max(1.0) as usize;
    for _ in 0..steps {
        for delta in [point(dx/steps as f32,0.0),point(0.0,dy/steps as f32)] {
            let next=point(p.x+delta.x,p.y+delta.y);
            if clear(map,next,core) && map.legal_step(*p,next) && !blocked(*p,next) { *p=next; }
        }
    }
}

fn body_blocks(from:Point,next:Point,center:Point,radius:f32)->bool {
    let squared=|p:Point|(p.x-center.x).powi(2)+(p.y-center.y).powi(2);
    let after=squared(next);
    after<radius*radius && after<squared(from)
}

#[derive(Clone,Copy)]
struct Hit { distance:f32, along:f32, side:bool, x:i32,y:i32 }
fn trace(map:&Map,p:Point,dx:f32,dy:f32,core:bool,mut visit:impl FnMut(i32,i32,Hit)) -> Hit {
    let (mut x,mut y)=(p.x.floor() as i32,p.y.floor() as i32);
    let ax=1.0/dx.abs().max(0.00001);
    let ay=1.0/dy.abs().max(0.00001);
    let sx=if dx<0.0 {-1} else {1};
    let sy=if dy<0.0 {-1} else {1};
    let mut tx=if dx<0.0 {p.x-x as f32} else {x as f32+1.0-p.x}*ax;
    let mut ty=if dy<0.0 {p.y-y as f32} else {y as f32+1.0-p.y}*ay;
    loop {
        let (old_x,old_y)=(x,y);
        let side=tx<ty;
        let t;
        if side { x+=sx; t=tx; tx+=ax; } else { y+=sy; t=ty; ty+=ay; }
        let edge=Hit{distance:t,along:if side {p.y+dy*t} else {p.x+dx*t},side,x,y};
        visit(old_x,old_y,edge);
        if solid(map,x,y,core) { return edge; }
    }
}
fn visible(map:&Map,a:Point,b:Point,core:bool)->bool {
    let d=distance(a,b);
    if d<0.001 { return true; }
    let from=map.floor(a)+0.56;
    let to=map.floor(b)+0.48;
    let mut occluded=false;
    let wall=trace(map,a,(b.x-a.x)/d,(b.y-a.y)/d,core,|_,_,edge| {
        if edge.distance>=d { return; }
        let z=from+(to-from)*edge.distance/d;
        if z<=map.floor_at(edge.x,edge.y) || z>=map.ceiling_at(edge.x,edge.y) { occluded=true; }
    });
    !occluded && wall.distance>=d
}
#[derive(Clone)]
struct Ant { pos:Point, hp:u8, windup:f32, recovery:f32, guard:bool, warden:bool, shattered:bool, death_slime:bool, heading:f32, step:f32, moving:bool, flinch:f32, charge:f32, fall:f32, alerted:bool, spitter:bool, spit_target:Option<Point>, last_seen:Option<Point>, flank_step:Option<Point>, combat_position:Option<Point>, rethink:f32, attack_cd:f32, repath:f32, interrupt_cooldown:f32 }
impl Ant {
    fn spitter(pos:Point)->Self {
        Self{spitter:true,..Self::new(pos,true)}
    }
    fn warden(pos:Point)->Self {
        Self{warden:true,hp:90,..Self::new(pos,true)}
    }
    fn shell_braced(&self)->bool {
        self.warden && self.hp>0 && self.windup<=0.0 && self.charge<=0.0 && self.recovery<=0.10
    }
    fn new(pos:Point,guard:bool)->Self {
        Self{pos,hp:if guard {GUARD_HP} else {WORKER_HP},windup:0.0,recovery:0.0,guard,warden:false,shattered:false,death_slime:false,heading:1.75,step:0.0,moving:false,flinch:0.0,charge:0.0,fall:0.0,alerted:false,spitter:false,spit_target:None,last_seen:None,flank_step:None,combat_position:None,rethink:0.0,attack_cd:0.0,repath:0.0,interrupt_cooldown:0.0}
    }
    fn species(&self)->usize {
        if self.warden {3} else if self.spitter {2} else if self.guard {1} else {0}
    }
    fn radius(&self)->f32 { if self.guard {0.30} else {0.24} }
    fn step_toward(&mut self,map:&Map,target:Point,dt:f32,core:bool,blocked:&impl Fn(Point,Point)->bool)->bool {
        let delta=point(target.x-self.pos.x,target.y-self.pos.y);
        let length=delta.x.hypot(delta.y);
        let speed=if self.guard {1.8} else {1.6};
        let fraction=(dt*speed/length.max(0.001)).min(1.0);
        let before=self.pos;
        walk_blocked(map,&mut self.pos,delta.x*fraction,delta.y*fraction,core,blocked);
        if distance(before,self.pos)<=0.001 { return false; }
        self.heading=(self.pos.y-before.y).atan2(self.pos.x-before.x);
        self.step+=dt*13.0;
        self.moving=true;
        true
    }

    fn move_to_combat_position(&mut self,map:&Map,target:Point,dt:f32,core:bool,slot:usize,obscured:bool,blocked:&impl Fn(Point,Point)->bool)->bool {
        if self.combat_position.is_none() && self.rethink==0.0 && (obscured || !self.spitter) {
            self.combat_position=foundry::combat_position(map,self.pos,target,core,self.spitter,slot);
            self.rethink=1.20;
            self.flank_step=None;
            self.repath=0.0;
        }
        let Some(destination)=self.combat_position else { return false; };
        if distance(self.pos,destination)<0.20 {
            self.combat_position=None;
            self.flank_step=None;
            self.rethink=1.35;
            return false;
        }
        if self.flank_step.is_none() && self.repath==0.0 {
            self.flank_step=route(map,self.pos,destination,core).first().copied();
            self.repath=0.20;
        }
        let waypoint=self.flank_step.unwrap_or(destination);
        let moving=self.step_toward(map,waypoint,dt,core,blocked);
        if distance(self.pos,waypoint)<0.04 || !moving {
            self.flank_step=None;
            if !moving && waypoint==destination {self.combat_position=None;}
        }
        moving
    }

}
#[derive(Clone,Copy,PartialEq)]
enum Tool { Tongue, Resonator, Riveter }
#[derive(Clone)]
struct Blood {
    pos:Point,
    z:f32,
    vx:f32,
    vy:f32,
    vz:f32,
    landed:bool,
    size:f32,
    fragment:u8,
    pattern:u8,
    species:usize,
}

#[derive(Clone)]
struct Acid {
    pos:Point, height:f32, velocity:Point, vertical_speed:f32, time:f32, splash:bool,
}
impl Acid {
    fn new(map:&Map,from:Point,to:Point)->Self {
        let travel=distance(from,to).max(0.35)/ACID_SPEED;
        Self{pos:from,height:map.floor(from)+0.62,velocity:point((to.x-from.x)/travel,(to.y-from.y)/travel),
            vertical_speed:(map.floor(to)+0.48-map.floor(from)-0.62)/travel,time:2.1,splash:false}
    }
    fn from_mouth(ant:&Ant,target:Point,map:&Map,core:bool)->Self {
        let (sin,cos)=ant.heading.sin_cos();
        let mouth=point(ant.pos.x+cos*MOUTH_FORWARD-sin*MOUTH_OFFSET,
            ant.pos.y+sin*MOUTH_FORWARD+cos*MOUTH_OFFSET);
        let height=map.floor(ant.pos)+MOUTH_HEIGHT;
        let mut acid=Self::new(map,mouth,target);
        acid.height=height;
        let travel=distance(mouth,target).max(0.35)/ACID_SPEED;
        acid.vertical_speed=(map.floor(target)+0.48-height)/travel;
        let reach=distance(ant.pos,mouth);
        let direction=point((mouth.x-ant.pos.x)/reach,(mouth.y-ant.pos.y)/reach);
        let wall=trace(map,ant.pos,direction.x,direction.y,core,|_,_,_|{});
        let (x,y)=(mouth.x.floor() as i32,mouth.y.floor() as i32);
        if wall.distance<=reach || height<=map.floor_at(x,y) || height>=map.ceiling_at(x,y) {
            let stop=(wall.distance-0.02).clamp(0.0,reach-0.02);
            acid.pos=point(ant.pos.x+direction.x*stop,ant.pos.y+direction.y*stop);
            acid.splash();
        }
        acid
    }
    fn splash(&mut self) {
        self.splash=true;
        self.time=0.24;
    }
}

#[derive(Clone)]
struct Game {
    pos:Point, angle:f32, core:bool, objective_at:Option<f32>, finished:bool, chapter:Chapter, episode_time:f32, results_age:f32, death_age:f32, hurt_side:f32, pickup_flash:Option<(u32,f32)>, spit_cd:f32, survey:automap::Survey,
    ants:Vec<Ant>, active_ants:Vec<bool>, hp:u8, armor:u8, blood:Vec<Blood>, acid:Vec<Acid>, tongue:f32, pulse:f32, pulse_cd:f32, hurt:f32,
    view_floor:f32, velocity:Point, gait:f32, stride:f32, lean:f32, sound:Option<Sound>, ant_sound:Option<Sound>, tool:Tool, next_tool:Option<Tool>, swap:f32, owned:bool, ammo:u8, riveter:bool, rivets:u8,  rivet_reload:f32, cache:bool, time:f32, door:f32,
    collected:Vec<bool>, secret_progress:Vec<(f32,bool)>, secret_notice:Option<(&'static str,f32)>, armory_door:f32, cache_door:f32, core_gate:f32, lift_gate:f32, lift_timer:f32,
    lift_ride:f32, lift_found:bool, armory_found:bool,
}
impl Game {
    fn new()->Self { Chapter::BURROW.begin(None) }
    fn at_entry(chapter:Chapter)->Self {
        let map=chapter.definition();
        Self{pos:map.entry,angle:map.angle,core:false,objective_at:None,finished:false,chapter,episode_time:0.0,results_age:0.0,death_age:0.0,hurt_side:0.0,pickup_flash:None,spit_cd:0.0,survey:[0;H],
             ants:map.spawns.iter().map(|spawn|spawn.create()).collect(),
             active_ants:map.spawns.iter().map(|spawn|matches!(spawn.when,Activation::Always)).collect(),
             hp:PLAYER_HP,armor:0,blood:Vec::new(),acid:Vec::new(),tongue:0.0,pulse:0.0,pulse_cd:0.0,hurt:0.0,
             view_floor:map.geometry.floor(map.entry),velocity:point(0.0,0.0),gait:0.0,stride:0.0,lean:0.0,sound:None,ant_sound:None,
             tool:Tool::Tongue,next_tool:None,swap:0.0,owned:false,ammo:0,riveter:false,rivets:0,rivet_reload:0.0,cache:false,time:0.0,door:0.0,
             collected:vec![false;map.pickups.len()],secret_progress:vec![(0.0,false);map.secrets.len()],secret_notice:None,armory_door:0.0,cache_door:0.0,core_gate:0.0,lift_gate:0.0,lift_timer:0.0,
             lift_ride:0.0,lift_found:false,armory_found:false}
    }
    fn enemy_active(&self,index:usize)->bool {
        self.active_ants.get(index).copied().unwrap_or(false)
    }
    fn activate_ants(&mut self) {
        let requirements=ActivationState::from_game(self);
        for (index,spawn) in self.chapter.definition().spawns.iter().enumerate() {
            if self.active_ants[index] || !requirements.met(spawn.when) {continue;}
            let ant=&self.ants[index];
            let has_room=distance(ant.pos,self.pos)>=ant.radius()+PLAYER_RADIUS
                && self.ants.iter().zip(&self.active_ants).all(|(other,active)| {
                    !active || other.hp==0 || distance(ant.pos,other.pos)>=ant.radius()+other.radius()
                });
            self.active_ants[index]=has_room;
        }
    }
    fn secrets(&self)->usize {
        [self.armory_found,self.cache,self.lift_found].into_iter().filter(|found|*found).count()
            + self.secret_progress.iter().filter(|(_,found)|*found).count()
    }
    fn objective(&mut self) {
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
        self.activate_ants();
        if self.door_open() && (map.exit.reached)(self.pos) { self.finished=true; }
    }
    fn armory_open(&self)->bool { self.armory_door>=OPEN_TIME }
    fn cache_open(&self)->bool { self.cache_door>=OPEN_TIME }
    fn door_open(&self)->bool { self.door>=OPEN_TIME }
    fn level(&self,map:&Map)->Map {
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
    fn lift_boarding(&self)->bool { self.lift_timer>0.0 && self.lift_ride==0.0 }
    fn on_lift(&self)->bool {
        self.chapter.definition().burrow_mechanisms
            && self.pos.x.floor() as usize==LIFT_ENTRY.0 && self.pos.y.floor() as usize==LIFT_ENTRY.1
    }
    fn door_motion(&self,material:u8)->Option<f32> {
        let phase=match material {
            b'D'|b'F'=>self.door,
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
    fn platform_height(&self)->f32 {
        if self.lift_ride==0.0 { return 0.22; }
        let t=(self.lift_ride/LIFT_ASCENT).clamp(0.0,1.0);
        0.22+0.22*t*t*(3.0-2.0*t)
    }
    fn use_control(&mut self,map:&Map)->bool {
        if self.use_exit(map) { return true; }
        let edge=trace(map,self.pos,self.angle.cos(),self.angle.sin(),self.core,|_,_,_|{});
        if edge.distance>1.40 { return false; }
        let tile=(edge.x as usize,edge.y as usize);
        if let Some(index)=self.chapter.definition().secrets.iter().position(|secret|secret.doors.contains(&tile)) {
            if self.secret_progress[index].0==0.0 {
                self.secret_progress[index].0=0.0001;
                self.sound=Some(Sound::Mechanism);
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
    fn facing_exit(&self,map:&Map)->bool {
        let exit=self.chapter.definition().exit;
        if exit.lever || self.door>0.0 { return false; }
        let edge=trace(map,self.pos,self.angle.cos(),self.angle.sin(),self.core,|_,_,_|{});
        edge.distance<=1.40 && (edge.x as usize,edge.y as usize)==exit.control
    }
    fn use_exit(&mut self,map:&Map)->bool {
        if !self.facing_exit(map) { return false; }
        if self.chapter.definition().exit.ready(self) {
            self.door=0.0001;
            self.sound=Some(Sound::Mechanism);
        } else {
            self.sound=Some(Sound::Click);
        }
        true
    }
    fn kills(&self)->usize { self.ants[..self.chapter.foes()].iter().filter(|ant|ant.hp==0).count() }
    fn items(&self)->usize { self.collected.iter().filter(|&&taken|taken).count() }
    fn complete_clear(&self)->bool {
        self.finished && self.hp>0 && self.kills()==self.ants.len()
            && self.items()==self.chapter.item_total() && self.secrets()==self.chapter.definition().secret_total
    }
    fn walk_player(&mut self,map:&Map,dx:f32,dy:f32) {
        let ants=&self.ants;
        walk_blocked(map,&mut self.pos,dx,dy,self.core,&|from,next|
            ants.iter().zip(&self.active_ants).any(|(ant,active)|*active && ant.hp>0
                && body_blocks(from,next,ant.pos,PLAYER_RADIUS+ant.radius())));
    }
    fn move_player(&mut self,map:&Map,forward:f32,side:f32,sprint:bool,dt:f32) {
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
    fn update_gait(&mut self,old:Point,dt:f32) {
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
    fn equip(&mut self,tool:Tool) {
        if self.swap>0.0 || self.tool==tool || (tool==Tool::Resonator && !self.owned)
            || (tool==Tool::Riveter && !self.riveter) { return; }
        self.next_tool=Some(tool);
        self.swap=SWAP_TIME;
    }
    fn cycled_tool(&self,steps:i32)->Option<Tool> {
        let options=[(Tool::Tongue,true),(Tool::Resonator,self.owned),(Tool::Riveter,self.riveter)];
        let available=options.iter().filter(|(_,unlocked)| *unlocked);
        let count=available.clone().count() as i32;
        let current=available.clone().position(|(tool,_)| *tool==self.tool).unwrap_or(0) as i32;
        let target=(current+steps.rem_euclid(count)).rem_euclid(count) as usize;
        available.into_iter().nth(target).map(|(tool,_)|*tool).filter(|tool|*tool!=self.tool)
    }

    fn tick_equip(&mut self,dt:f32) {
        self.swap=(self.swap-dt).max(0.0);
        if self.swap<=SWAP_IN {
            if let Some(tool)=self.next_tool.take() { self.tool=tool; }
        }
    }
    fn spray(&mut self,pos:Point,lethal:bool,shattered:bool,species:usize) {
        let amount=if shattered {36} else if lethal {15} else {8};
        let ground=self.chapter.definition().geometry.floor(pos);
        for n in 0..amount {
            let yaw=if shattered {n as f32*2.39996} else {self.angle+(n as f32*2.39996).sin()*1.7};
            let speed=(0.36+(n%6) as f32*0.21)*if shattered {2.35} else {1.0};
            let fragment=if shattered {match n%5 {0|3=>1,1=>2,2=>3,_=>0}} else {0};
            self.blood.push(Blood{
                pos,z:ground+0.29+(n%5) as f32*0.065,
                vx:yaw.cos()*speed,vy:yaw.sin()*speed,
                vz:0.80+(n%4) as f32*0.52,landed:false,
                size:(0.021+(n%7) as f32*0.010)*if fragment>0 {if n%6==0 {2.7} else {1.65}} else {1.0},fragment,pattern:n as u8,species,
            });
        }
        if lethal {
            self.blood.push(Blood{pos,z:ground+0.006,vx:0.0,vy:0.0,vz:0.0,landed:true,size:if shattered {0.32} else {0.25},fragment:if shattered {4} else {0},pattern:255,species});
        }
        if shattered {
            let size=match species {0=>0.18,1=>0.22,2=>0.20,_=>0.26};
            self.blood.push(Blood{pos,z:ground+size*0.26,vx:0.0,vy:0.0,vz:0.0,
                landed:true,size,fragment:1,pattern:254,species});
        }
        const LIMIT:usize=180;
        let ordinary=self.blood.iter().filter(|drop|drop.pattern!=254).count();
        let mut excess=ordinary.saturating_sub(LIMIT);
        if excess>0 {
            self.blood.retain(|drop| {
                if drop.pattern==254 || excess==0 { return true; }
                excess-=1;
                false
            });
        }
    }
    fn attack(&mut self,map:&Map) {
        if self.swap>0.0 || self.tongue>0.0 || self.pulse>0.0 || self.finished || self.hp==0 { return; }
        if self.tool==Tool::Riveter {
            if self.rivet_reload>0.0 || self.rivets==0 || !self.riveter { return; }
            self.rivet_reload=foundry::LOAD_TIME;
            self.rivets-=1;
            self.sound=Some(Sound::RivetShot);
            let mut damage=vec![0u8;self.ants.len()];
            for spread in foundry::SPREAD {
                if let Some(i)=self.target(map,self.angle+spread,6.2,0.28) {
                    let range=distance(self.pos,self.ants[i].pos);
                    damage[i]+=if range<=2.15 {foundry::PELLET_DAMAGE} else if range<=4.0 {7} else {4};
                }
            }
            for (i,damage) in damage.into_iter().enumerate().filter(|(_,damage)|*damage>0) {
                self.hit_ant(i,damage);
            }
            return;
        }
        let (reach,damage,tolerance)=match self.tool {
            Tool::Tongue => { self.tongue=weapon_animation::TONGUE_TIME; self.sound=Some(Sound::Lash); (2.65,TONGUE_DAMAGE,0.44) }
            Tool::Resonator if self.ammo>0 && self.owned && self.pulse_cd<=0.000_001 => {
                self.ammo-=1;
                self.pulse=weapon_animation::PULSE_TIME;
                self.pulse_cd=PULSE_COOLDOWN;
                self.sound=Some(Sound::Pulse);
                (9.0,PULSE_DAMAGE,0.40)
            }
            Tool::Resonator|Tool::Riveter => return,
        };
        if let Some(i)=self.target(map,self.angle,reach,tolerance) { self.hit_ant(i,damage); }
    }

    fn target(&self,map:&Map,angle:f32,reach:f32,tolerance:f32)->Option<usize> {
        let (sin,cos)=angle.sin_cos();
        let mut nearest=None;
        let mut best=reach;
        for (i,ant) in self.ants.iter().enumerate() {
            if ant.hp==0 || !self.enemy_active(i) { continue; }
            let dx=ant.pos.x-self.pos.x;
            let dy=ant.pos.y-self.pos.y;
            let range=dx.hypot(dy);
            if dx*cos+dy*sin>0.0 && (-dx*sin+dy*cos).abs()<tolerance
                && range<=best && visible(map,self.pos,ant.pos,self.core) {
                best=range;
                nearest=Some(i);
            }
        }
        nearest
    }

    fn hit_ant(&mut self,i:usize,damage:u8) {
            let heavy=self.tool==Tool::Riveter && damage>=40 && distance(self.pos,self.ants[i].pos)<=2.15;
            self.apply_ant_damage(i,damage,heavy);
    }

    fn apply_ant_damage(&mut self,i:usize,damage:u8,heavy:bool) {
            let ant=&mut self.ants[i];
            let toward=point(self.pos.x-ant.pos.x,self.pos.y-ant.pos.y);
            let frontal=toward.x*ant.heading.cos()+toward.y*ant.heading.sin()>distance(self.pos,ant.pos)*0.55;
            if ant.shell_braced() && frontal {
                ant.hp=ant.hp.saturating_sub((damage/3).max(1));
                ant.alerted=true;
                ant.last_seen=Some(self.pos);
                if ant.hp>0 {
                    self.ant_sound=Some(Sound::Ant(AntSound::Hurt,true));
                    return;
                }
            } else {
                ant.hp=ant.hp.saturating_sub(damage);
            }
            ant.flinch=ant_animation::FLINCH_TIME;
            ant.alerted=true;
            ant.last_seen=Some(self.pos);
            ant.flank_step=None;
            ant.repath=0.0;
            let attacking=ant.windup>0.0 || ant.charge>0.0;
            let interrupt=self.tool==Tool::Tongue && attacking && ant.interrupt_cooldown==0.0;
            if interrupt || ant.hp==0 {
                ant.windup=0.0;
                ant.charge=0.0;
                ant.spit_target=None;
                ant.recovery=0.20;
                ant.interrupt_cooldown=1.05;
            } else if !attacking {
                ant.recovery=ant.recovery.max(0.11);
            }
            let (pos,lethal)=(ant.pos,ant.hp==0);
            let cue=if lethal {AntSound::Death} else {AntSound::Hurt};
            self.ant_sound=Some(Sound::Ant(cue,ant.guard));
            ant.shattered=lethal && heavy;
            ant.death_slime=lethal && !heavy;
            let shattered=ant.shattered;
            let species=ant.species();
            self.spray(pos,lethal,shattered,species);
    }
    fn tick_ant(&mut self,map:&Map,dt:f32) {
        let hp_before=self.hp;
        automap::survey(map,&mut self.survey,self.pos,self.angle,self.core);
        if self.hp>0 && !self.finished { self.time+=dt; }
        self.tongue=(self.tongue-dt).max(0.0);
        self.pulse=(self.pulse-dt).max(0.0);
        self.pulse_cd=(self.pulse_cd-dt).max(0.0);
        let before_reload=self.rivet_reload;
        self.rivet_reload=(before_reload-dt).max(0.0);
        let rack_at=foundry::LOAD_TIME*(1.0-weapon_animation::RIVETER_REAR_STOP);
        if before_reload>rack_at && self.rivet_reload<=rack_at {
            self.sound.get_or_insert(Sound::RivetRack);
        }
        self.hurt=(self.hurt-dt).max(0.0);
        self.pickup_flash=self.pickup_flash.and_then(|(color,left)|(left>dt).then_some((color,left-dt)));
        self.tick_equip(dt);
        for phase in [&mut self.door,&mut self.armory_door,&mut self.cache_door] {
            if *phase>0.0 { *phase=(*phase+dt).min(OPEN_TIME); }
        }
        if self.core { self.core_gate=(self.core_gate+dt).min(OPEN_TIME); }
        let was_boarding=self.lift_boarding();
        self.lift_timer=(self.lift_timer-dt).max(0.0);
        if was_boarding && !self.lift_boarding() {
            self.sound.get_or_insert(Sound::Mechanism);
        }
        if self.lift_boarding() || self.lift_ride>0.0 {
            self.lift_gate=(self.lift_gate+dt).min(OPEN_TIME);
        } else {
            self.lift_gate=(self.lift_gate-dt).max(0.0);
        }
        if self.lift_ride>0.0 { self.lift_ride=(self.lift_ride+dt).min(LIFT_ASCENT); }
        let standing=if self.on_lift() {self.platform_height()} else {map.floor(self.pos)};
        self.view_floor+=(standing-self.view_floor)*(dt*12.0).min(1.0);
        for drop in self.blood.iter_mut().filter(|drop|!drop.landed) {
            let next=point(drop.pos.x+drop.vx*dt,drop.pos.y+drop.vy*dt);
            if !solid(map,next.x.floor() as i32,next.y.floor() as i32,self.core) {
                drop.pos=next;
            } else {
                drop.vx=0.0;
                drop.vy=0.0;
            }
            drop.z+=drop.vz*dt;
            drop.vz-=8.8*dt;
            let ground=map.floor(drop.pos)+if drop.fragment>0 && drop.pattern!=255 {drop.size*0.26} else {0.006};
            if drop.z<=ground {
                drop.z=ground;
                drop.landed=true;
            }
        }
        for acid in &mut self.acid {
            acid.time-=dt;
            if acid.splash || acid.time<=0.0 { continue; }
            let steps=(ACID_SPEED*dt/0.09).ceil().max(1.0) as usize;
            let step=dt/steps as f32;
            for _ in 0..steps {
                let next=point(acid.pos.x+acid.velocity.x*step,acid.pos.y+acid.velocity.y*step);
                let height=acid.height+acid.vertical_speed*step;
                let (x,y)=(next.x.floor() as i32,next.y.floor() as i32);
                if solid(map,x,y,self.core) || height<=map.floor_at(x,y) || height>=map.ceiling_at(x,y) {
                    acid.splash();
                    break;
                }
                acid.pos=next;
                acid.height=height;
                if distance(self.pos,next)<0.24 && (height-standing-0.42).abs()<0.34 {
                    let absorbed=self.armor.min(ACID_DAMAGE/2);
                    self.armor-=absorbed;
                    self.hp=self.hp.saturating_sub(ACID_DAMAGE-absorbed);
                    self.hurt=0.22;
                    self.hurt_side=(acid.velocity.x*self.angle.sin()-acid.velocity.y*self.angle.cos()).clamp(-1.0,1.0);
                    acid.splash();
                    break;
                }
            }
        }
        self.acid.retain(|acid|acid.time>0.0);
        for (motion,_) in &mut self.secret_progress {
            if *motion>0.0 { *motion=(*motion+dt).min(OPEN_TIME); }
        }
        self.spit_cd=(self.spit_cd-dt).max(0.0);
        self.activate_ants();
        let active_ants=&self.active_ants;
        for i in 0..self.ants.len() {
            let (before,tail)=self.ants.split_at_mut(i);
            let (ant,after)=tail.split_first_mut().expect("index is in bounds");
            if ant.hp==0 {
                let previous=ant.fall;
                ant.fall=(previous+dt).min(0.65);
                if ant.death_slime && previous<0.44 && ant.fall>=0.44 {
                    for (n,reach) in [-0.12,0.14,0.31,0.46].into_iter().enumerate() {
                        let out=point(ant.pos.x+ant.heading.cos()*reach,ant.pos.y+ant.heading.sin()*reach);
                        let pos=if clear(map,out,self.core) && map.legal_step(ant.pos,out) {out} else {ant.pos};
                        self.blood.push(Blood{pos,z:map.floor(pos)+0.006,vx:0.0,vy:0.0,vz:0.0,
                            landed:true,size:[0.22,0.18,0.12,0.08][n],fragment:4,pattern:255,species:ant.species()});
                    }
                }
                continue;
            }
            if !active_ants[i] { continue; }
            let radius=ant.radius();
            let player=self.pos;
            let block=|from,next| body_blocks(from,next,player,radius+PLAYER_RADIUS)
                || before.iter().zip(&active_ants[..i]).chain(after.iter().zip(&active_ants[i+1..]))
                    .any(|(other,active)|*active && other.hp>0
                        && body_blocks(from,next,other.pos,radius+other.radius()));
            ant.moving=false;
            ant.flinch=(ant.flinch-dt).max(0.0);
            ant.recovery=(ant.recovery-dt).max(0.0);
            ant.interrupt_cooldown=(ant.interrupt_cooldown-dt).max(0.0);
            let d=distance(self.pos,ant.pos);
            let sight=d<7.5 && visible(map,ant.pos,self.pos,self.core);
            if sight { ant.last_seen=Some(self.pos); }
            ant.repath=(ant.repath-dt).max(0.0);
            ant.rethink=(ant.rethink-dt).max(0.0);
            ant.attack_cd=(ant.attack_cd-dt).max(0.0);
            if sight && !ant.alerted {
                ant.alerted=true;
                self.ant_sound.get_or_insert(Sound::Ant(AntSound::Alert,ant.guard));
            }
            if ant.charge>0.0 {
                ant.charge-=dt;
                let travel=(dt*if ant.warden {7.3} else {5.7}).min((d-0.46).max(0.0));
                walk_blocked(map,&mut ant.pos,ant.heading.cos()*travel,ant.heading.sin()*travel,self.core,&block);
                let vx=self.pos.x-ant.pos.x;
                let vy=self.pos.y-ant.pos.y;
                let aligned=vx*ant.heading.cos()+vy*ant.heading.sin();
                if (0.0..0.83).contains(&aligned)
                    && (-vx*ant.heading.sin()+vy*ant.heading.cos()).abs()<0.45
                    && visible(map,ant.pos,self.pos,self.core) {
                    let damage=if ant.warden {30} else if ant.guard {GUARD_BITE} else {WORKER_BITE};
                    let absorbed=self.armor.min(damage/2);
                    self.armor-=absorbed;
                    self.hp=self.hp.saturating_sub(damage-absorbed);
                    self.hurt=0.22;
                    self.hurt_side=(vy*self.angle.cos()-vx*self.angle.sin()).clamp(-1.0,1.0);
                    self.ant_sound.get_or_insert(Sound::Ant(AntSound::Snap,ant.guard));
                    ant.charge=0.0;
                }
                if ant.charge<=0.0 {
                    ant.recovery=if ant.warden {1.55} else {0.83};
                    if !self.chapter.definition().burrow_mechanisms {ant.attack_cd=foundry::BITE_RECOVERY;}
                }
            } else if ant.windup>0.0 {
                ant.windup-=dt;
                if ant.windup<=0.0 {
                    if let Some(target)=ant.spit_target.take() {
                        self.acid.push(Acid::from_mouth(ant,target,map,self.core));
                        ant.recovery=1.30;
                        if !self.chapter.definition().burrow_mechanisms {ant.attack_cd=foundry::SPIT_RECOVERY;}
                        self.ant_sound.get_or_insert(Sound::Ant(AntSound::Spit,true));
                    } else {
                        ant.charge=if ant.warden {0.36} else {0.20};
                        self.ant_sound.get_or_insert(Sound::Ant(AntSound::Snap,ant.guard));
                    }
                }
            } else if ant.recovery<=0.0 {
                if ant.warden && sight && d<3.25 && ant.attack_cd==0.0 {
                    ant.heading=(self.pos.y-ant.pos.y).atan2(self.pos.x-ant.pos.x);
                    ant.windup=0.76;
                    self.ant_sound.get_or_insert(Sound::Ant(AntSound::Windup,true));
                    continue;
                }
                if !self.chapter.definition().burrow_mechanisms {
                    let Some(target)=ant.last_seen else { continue; };
                    let at_spit_range=ant.spitter && sight && (2.0..6.0).contains(&d);
                    if !sight || ant.combat_position.is_some() || (!ant.spitter && d>2.65) {
                        if ant.move_to_combat_position(map,target,dt,self.core,i,!sight,&block) { continue; }
                    }
                    if at_spit_range {
                        if ant.attack_cd==0.0 && self.spit_cd==0.0 {
                            ant.heading=(self.pos.y-ant.pos.y).atan2(self.pos.x-ant.pos.x);
                            ant.spit_target=Some(self.pos);
                            ant.windup=0.79;
                            self.spit_cd=foundry::SPIT_INTERVAL;
                            self.ant_sound=Some(Sound::Ant(AntSound::SpitWindup,true));
                        }
                        continue;
                    }
                    if sight && d<2.0 && ant.attack_cd>0.0 { continue; }
                }
                if sight && ant.spitter && (2.0..6.0).contains(&d) {
                    ant.heading=(self.pos.y-ant.pos.y).atan2(self.pos.x-ant.pos.x);
                    ant.spit_target=Some(self.pos);
                    ant.windup=0.79;
                    self.ant_sound=Some(Sound::Ant(AntSound::SpitWindup,true));
                } else if sight && d<2.0 && !ant.warden {
                    ant.heading=(self.pos.y-ant.pos.y).atan2(self.pos.x-ant.pos.x);
                    ant.windup=if ant.guard {0.62} else {0.46};
                    self.ant_sound.get_or_insert(Sound::Ant(AntSound::Windup,ant.guard));
                } else if let Some(target)=ant.last_seen {
                    if distance(ant.pos,target)<0.40 {
                        ant.last_seen=None;
                        ant.flank_step=None;
                        ant.alerted=false;
                    } else if sight && ant.step_toward(map,target,dt,self.core,&block) {
                        ant.flank_step=None;
                    } else {
                        if ant.flank_step.is_none() && ant.repath==0.0 {
                            ant.flank_step=route(map,ant.pos,target,self.core).first().copied();
                            ant.repath=0.20;
                        }
                        if let Some(next)=ant.flank_step {
                            if !ant.step_toward(map,next,dt,self.core,&block) || distance(ant.pos,next)<0.035 {
                                ant.flank_step=None;
                            }
                        }
                    }
                }
            }
        }
        if self.hp<hp_before {
            self.ant_sound=Some(Sound::Aardvark(self.hp==0));
        }
    }
}
fn rect_on(frame:&mut [u32],stride:usize,rows:usize,x:i32,y:i32,w:i32,h:i32,color:u32) {
    let start=x.max(0).min(stride as i32) as usize;
    let end=(x+w).max(0).min(stride as i32) as usize;
    if start>=end { return; }
    for row in y.max(0)..(y+h).min(rows as i32) {
        frame[row as usize*stride+start..row as usize*stride+end].fill(color);
    }
}
fn rgb(r:u32,g:u32,b:u32)->u32 { r<<16|g<<8|b }

fn draw_label_at(frame:&mut [u32],stride:usize,rows:usize,x:i32,y:i32,label:&str,scale:i32,color:u32) {
    let width=6*scale;
    let height=8*scale;
    for (offset,code) in label.bytes().enumerate() {
        if !(33..=126).contains(&code) { continue; }
        let glyph=(code as usize-32)*STATUS_GLYPH_W*STATUS_GLYPH_H;
        for row in 0..height {
            let py=y+row;
            if !(0..rows as i32).contains(&py) { continue; }
            for col in 0..width {
                let px=x+offset as i32*width+col;
                if !(0..stride as i32).contains(&px) { continue; }
                let sx=(col*STATUS_GLYPH_W as i32/width) as usize;
                let sy=(row*STATUS_GLYPH_H as i32/height) as usize;
                let opacity=u32::from(STATUS_FONT[glyph+sy*STATUS_GLYPH_W+sx]);
                if opacity==0 { continue; }
                let pixel=&mut frame[py as usize*stride+px as usize];
                let mix=|shift:u32| (((color>>shift)&255)*opacity+((*pixel>>shift)&255)*(255-opacity)+127)/255;
                *pixel=rgb(mix(16),mix(8),mix(0));
            }
        }
    }
}
mod aardvark_mono;
const STATUS_GLYPH_W:usize=6;
const STATUS_GLYPH_H:usize=8;
static STATUS_FONT:&[u8;95*STATUS_GLYPH_W*STATUS_GLYPH_H]=&aardvark_mono::atlas();

struct StatusSurface<'a> {
    frame:&'a mut [u32],
    factor:usize,
}
impl StatusSurface<'_> {
    fn x(&self,x:i32)->usize { x as usize*WIDTH*self.factor/1056 }
    fn y(&self,y:i32)->usize { HUD as usize*self.factor+(y-STATUS_Y) as usize*(HEIGHT-HUD as usize)*self.factor/88 }
    fn width(&self)->usize { WIDTH*self.factor }

    fn rect(&mut self,x:i32,y:i32,w:i32,h:i32,color:u32) {
        let start=self.x(x);
        let end=self.x(x+w);
        let stride=self.width();
        for row in self.y(y)..self.y(y+h) {
            self.frame[row*stride+start..row*stride+end].fill(color);
        }
    }

    fn label(&mut self,x:i32,y:i32,text:&str,scale:i32,color:u32) {
        let stride=self.width();
        let top=self.y(y);
        let height=self.y(y+8*scale)-top;
        for (i,code) in text.bytes().enumerate() {
            if !(33..=126).contains(&code) { continue; }
            let cell=x+i as i32*6*scale;
            let left=self.x(cell);
            let width=self.x(cell+6*scale)-left;
            let glyph=(code as usize-32)*STATUS_GLYPH_W*STATUS_GLYPH_H;
            for dy in 0..height {
                let source=glyph+(dy*STATUS_GLYPH_H/height)*STATUS_GLYPH_W;
                for dx in 0..width {
                    let alpha=u32::from(STATUS_FONT[source+dx*STATUS_GLYPH_W/width]);
                    let pixel=&mut self.frame[(top+dy)*stride+left+dx];
                    let mix=|shift:u32| (((color>>shift)&255)*alpha+((*pixel>>shift)&255)*(255-alpha)+127)/255;
                    *pixel=rgb(mix(16),mix(8),mix(0));
                }
            }
        }
    }

    fn center(&mut self,center:i32,y:i32,text:&str,scale:i32,color:u32) {
        let x=center-((text.len() as i32*6-1)*scale)/2;
        self.label(x+1,y+2,text,scale,0x201a1b);
        self.label(x,y,text,scale,color);
    }

    fn portrait(&mut self,g:&Game) {
        let dead=g.hp==0;
        let hurt=(g.hurt/0.22).clamp(0.0,1.0);
        let stage=match g.hp {76.. =>0,51..=75=>1,26..=50=>2,1..=25=>3,0=>4};
        self.rect(468,STATUS_Y,120,88,0x261815);
        self.rect(469,STATUS_Y+1,118,86,if dead || hurt>0.0 {0xa34b46} else {0x9a6346});
        self.rect(470,STATUS_Y+2,116,84,if dead {0x21151d} else {0x342322});
        let stride=self.width();
        let left=self.x(470);
        let top=self.y(STATUS_Y+2);
        let width=self.x(586)-left;
        let height=self.y(STATUS_Y+86)-top;
        let angle=if dead {-0.18} else {0.075*hurt*g.hurt_side};
        let (sin,cos)=angle.sin_cos();
        let shift_x=12.0*g.hurt_side*hurt;
        let shift_y=if dead {31.0} else {8.0*hurt};
        for dy in 0..height {
            for dx in 0..width {
                let x=dx as f32*PORTRAIT_W as f32/width as f32;
                let y=dy as f32*PORTRAIT_H as f32/height as f32;
                let x=x-212.0-shift_x;
                let y=y-154.0-shift_y;
                let sx=212.0+cos*x+sin*y;
                let mut sy=154.0-sin*x+cos*y;
                let centered=((sx-229.0).abs()/32.0).clamp(0.0,1.0);
                if (sy-170.0).abs()<27.0 {
                    let squeeze=if dead {2.9} else {hurt*1.35+stage as f32*0.10};
                    sy+=(sy-170.0)*squeeze*(1.0-centered)*(1.0-(sy-170.0).abs()/27.0);
                }
                if !(0.0..PORTRAIT_W as f32).contains(&sx) || !(0.0..PORTRAIT_H as f32).contains(&sy) { continue; }
                if dead && sx<40.5 && sy>239.0 { continue; }
                let source=(sy as usize*PORTRAIT_W+sx as usize)*4;
                let alpha=u32::from(PORTRAIT[source+3]);
                if alpha==0 { continue; }
                let pixel=&mut self.frame[(top+dy)*stride+left+dx];
                let tint=1.0-hurt*0.23;
                let mut fur=[
                    f32::from(PORTRAIT[source+2]),
                    f32::from(PORTRAIT[source+1])*tint,
                    f32::from(PORTRAIT[source])*tint,
                ];
                let bruise=(1.0-((sx-230.0)/29.0).powi(2)-((sy-175.0)/19.0).powi(2)).max(0.0);
                let graze=((sx-277.0)*0.63+sy-195.0).abs()<2.3 && (257.0..294.0).contains(&sx);
                let blood=((sx-200.0-(sy-217.0)*0.21).abs()<3.2 && (189.0..244.0).contains(&sy))
                    || ((sx-124.0+(sy-241.0)*0.30).abs()<5.0 && (230.0..255.0).contains(&sy));
                let closed=dead && (213.0..244.0).contains(&sx) && (sy-172.0-(sx-229.0)*0.12).abs()<2.4;
                if stage>=2 {
                    let strength=bruise*0.64;
                    for (channel,color) in fur.iter_mut().zip([58.0,28.0,48.0]) { *channel+= (color-*channel)*strength; }
                }
                if (stage>=1 && graze) || (stage>=3 && blood) { fur=[108.0,31.0,30.0]; }
                if dead {
                    let gray=(fur[0]+fur[1]+fur[2])/3.0;
                    fur=[fur[0]*0.52+gray*0.23,fur[1]*0.53+gray*0.23,fur[2]*0.59+gray*0.23];
                    if closed {fur=[39.0,20.0,27.0];}
                }
                let blend=|channel:usize,shift:u32| {
                    let base=(*pixel>>shift)&255;
                    (fur[channel] as u32*alpha+base*(255-alpha)+127)/255
                };
                *pixel=rgb(blend(0,16),blend(1,8),blend(2,0));
            }
        }
        if !dead {
            // The ember is part of the portrait bitmap. Project that same point into the HUD.
            let (x,y)=(26.0-212.0,252.0-154.0);
            let tip_x=(212.0+cos*x-sin*y+shift_x)*width as f32/PORTRAIT_W as f32;
            let tip_y=(154.0+sin*x+cos*y+shift_y)*height as f32/PORTRAIT_H as f32;
            self.cigar_smoke(left,top,width,height,tip_x,tip_y,g.time);
        }
    }

    fn cigar_smoke(&mut self,left:usize,top:usize,width:usize,height:usize,
                   tip_x:f32,tip_y:f32,time:f32) {
        let scale=self.factor as f32;
        let stride=self.width();
        for offset in [0.0,0.5] {
            let age=(time*0.68+0.22+offset).fract();
            let x=tip_x+scale*(-age*5.0-(age*4.6).sin()*1.3);
            let y=tip_y-scale*(1.0+age*15.0);
            let radius=scale*(0.8+age*1.65);
            let opacity=0.34*(1.0-age)*(age*7.0).min(1.0);
            for row in ((y-radius).floor() as i32).max(0)..((y+radius).ceil() as i32).min(height as i32) {
                for col in ((x-radius).floor() as i32).max(0)..((x+radius).ceil() as i32).min(width as i32) {
                    let distance=((col as f32+0.5-x)/radius).powi(2)
                        +((row as f32+0.5-y)/radius).powi(2);
                    let alpha=opacity*(1.0-distance).max(0.0);
                    let pixel=&mut self.frame[(top+row as usize)*stride+left+col as usize];
                    let mix=|shift:u32,gray:f32| {
                        let base=((*pixel>>shift)&255) as f32;
                        (base+(gray-base)*alpha).round() as u32
                    };
                    *pixel=rgb(mix(16,190.0),mix(8,181.0),mix(0,177.0));
                }
            }
        }
    }

    fn falling_cigar(&mut self,age:f32) {
        if age>=0.43 { return; }
        let x=479.0-age*13.0;
        let y=STATUS_Y as f32+68.0+89.0*age*age+age*12.0;
        let angle= -0.75+age*5.7;
        let (sin,cos)=angle.sin_cos();
        for n in 0..7 {
            let t=n as f32-2.0;
            let row=(y+sin*t) as i32;
            if row>=STATUS_Y+86 { continue; }
            self.rect((x+cos*t) as i32,row,2,2,match n {
                0=>0xd17348,1=>0x867169,2=>0x59423c,_=>0x806454,
            });
        }
    }

    fn plate(&mut self,x:i32,w:i32,dark:bool) {
        let stride=self.width();
        let left=self.x(x);
        let width=self.x(x+w)-left;
        let top=self.y(STATUS_Y);
        let height=self.y(STATUS_Y+88)-top;
        let factor=self.factor as i32;
        for y in 0..height as i32 {
            for column in 0..width as i32 {
                let px=left+column as usize;
                let hash=(px as u32).wrapping_mul(0x9e3779b1) ^ (y as u32).wrapping_mul(0x85ebca77);
                let grit=((hash^(hash>>15))&7) as i32-3;
                let strata=((px as f32/factor as f32*0.069).sin()*1.7+
                    ((y as f32*0.23+px as f32*0.037)/factor as f32).sin()*2.2) as i32;
                let edge=column.min(width as i32-1-column).min(y).min(height as i32-1-y)/factor;
                let bevel=match edge {
                    0=>-26,
                    1=>if y<4*factor || column<4*factor {18} else {-14},
                    2..=3=>7,
                    4=>-12,
                    _=>0,
                };
                let separator=if y==60*factor && column>=8*factor && column<width as i32-8*factor {-9} else {0};
                let pores=if hash%71==0 {-6} else {0};
                let variation=grit+strata+bevel+separator+pores+(height as i32/2-y)/(10*factor);
                let channel=|base:i32| (base+variation).max(0) as u32;
                self.frame[(top+y as usize)*stride+px]=
                    if dark {rgb(channel(73),channel(41),channel(29))} else {rgb(channel(95),channel(55),channel(39))};
            }
        }
    }
}

fn hud_center_at(frame:&mut [u32],stride:usize,rows:usize,center:i32,y:i32,text:&str,scale:i32,color:u32) {
    let x=center-((text.len() as i32*6-1)*scale)/2;
    let factor=(stride/WIDTH) as i32;
    draw_label_at(frame,stride,rows,x+factor,y+2*factor,text,scale,0x201a1b);
    draw_label_at(frame,stride,rows,x,y,text,scale,color);
}

fn render_status(frame:&mut [u32],g:&Game,dark:bool,factor:usize) {
    static PLATES:[std::sync::OnceLock<Vec<u32>>;4]=[const { std::sync::OnceLock::new() };4];
    let start=HUD as usize*WIDTH*factor*factor;
    let base=PLATES[usize::from(factor==3)*2+usize::from(dark)].get_or_init(|| {
        let mut pixels=vec![0;WIDTH*HEIGHT*factor*factor];
        let mut surface=StatusSurface { frame:&mut pixels, factor };
        for (x,w) in [(0,146),(146,159),(305,163),(468,120),(588,153),(741,165),(906,150)] {
            surface.plate(x,w,dark);
        }
        pixels.split_off(start)
    });
    frame[start..].copy_from_slice(base);
    let mut surface=StatusSurface { frame, factor };
    let count=if g.tool==Tool::Riveter {g.rivets} else {g.ammo}.to_string();
    let hp=format!("{}%",g.hp);
    surface.center(73,STATUS_Y+12,&count,6,0xffde69);
    surface.center(225,STATUS_Y+12,&hp,6,if g.hp<=25 {0x8dd16b} else {0xa8f28c});
    surface.center(73,STATUS_Y+65,if g.tool==Tool::Riveter {"Rivets"} else {"Cells"},2,0xe2d6c3);
    surface.center(225,STATUS_Y+65,"Health",2,0xe2d6c3);

    for (x,id,selected,unlocked) in [
        (if !g.chapter.definition().burrow_mechanisms {323} else {341},"1",g.tool==Tool::Tongue,true),
        (if !g.chapter.definition().burrow_mechanisms {368} else {397},"2",g.tool==Tool::Resonator,g.owned),
        (413,"3",g.tool==Tool::Riveter,g.riveter),
    ] {
        if id=="3" && g.chapter.definition().burrow_mechanisms { continue; }
        surface.rect(x,STATUS_Y+16,36,37,0x35211d);
        surface.rect(x+2,STATUS_Y+18,32,33,if selected {0xa16242} else {0x65402f});
        surface.center(x+18,STATUS_Y+24,id,3,if selected {0xffdf8b} else if unlocked {0xdad1c0} else {0x8c827b});
    }
    surface.center(386,STATUS_Y+65,"Gear",2,0xe2d6c3);

    surface.portrait(g);
    if g.hp==0 { surface.falling_cigar(g.death_age); }

    let active=match g.tool {Tool::Tongue=>"TONGUE",Tool::Resonator=>"RESONATOR",Tool::Riveter=>"RIVETER"};
    surface.center(823,STATUS_Y+36,active,2,0xffd797);
    surface.center(981,STATUS_Y+19,g.chapter.definition().exit.status,2,0xe6d6c4);
    let state=if !g.chapter.definition().burrow_mechanisms {if g.door_open() {"OPEN"} else {"SEALED"}} else if g.core {"SECURED"} else {"MISSING"};
    let signal=if g.core || (!g.chapter.definition().burrow_mechanisms && g.door_open()) {0x90dcb2} else {0xffc478};
    surface.rect(928,STATUS_Y+48,8,8,signal);
    surface.label(942,STATUS_Y+44,state,2,signal);
    let armor=format!("{}%",g.armor);
    surface.center(664,STATUS_Y+12,&armor,5,0x83bbff);
    surface.center(664,STATUS_Y+65,"Armor",2,0xe2d6c3);

}
const MINE_FINISH:&[u8;4*256*256*4]=include_bytes!("../assets/mine-finish-materials.bgra");
const MATERIALS:&[u8;4*256*256*4]=include_bytes!("../assets/nursery-materials.bgra");
const LIFT_BOARD_TIME:f32=3.10;
const LIFT_ASCENT:f32=0.95;
fn check_doors(map:&Map)->Result<(),String> {
    let mut g=Game::new();
    g.pos=point(7.5,13.5);
    g.angle=0.0;
    if !g.use_control(map) { return Err("Armory switch is unreachable".into()); }
    g.sound=None;
    if !g.use_control(map) || g.sound.is_some() {
        return Err("Repeated interaction interrupts the armory opening sound".into());
    }
    g.pos=point(18.5,5.5);
    g.angle=-FRAC_PI_2;
    if !g.use_control(map) { return Err("Cache door is unreachable".into()); }
    g.pos=AMBER;
    g.objective();
    g.pos=EXIT_APPROACH;
    g.angle=FRAC_PI_2;
    if !g.use_control(&g.level(map)) { return Err("Exit door is unreachable".into()); }
    let gates=[
        (b'A',ARMORY_DOOR),(b'C',CACHE_DOOR),(b'D',(DOOR_X,DOOR_Y)),(b'Q',(10,18)),
    ];
    let mut before=vec![0;WIDTH*HEIGHT];
    let mut during=vec![0;WIDTH*HEIGHT];
    let mut after=vec![0;WIDTH*HEIGHT];
    render(&g.level(map),&g,&mut before,false,true);
    g.tick_ant(map,OPEN_TIME/2.0);
    render(&g.level(map),&g,&mut during,false,true);
    for &(material,(x,y)) in &gates {
        if !g.door_motion(material).is_some_and(|open| (0.25..0.75).contains(&open))
            || !solid(&g.level(map),x as i32,y as i32,true) {
            return Err(format!("Door at {x},{y} fails to animate or opens collision too soon"));
        }
    }
    g.tick_ant(map,OPEN_TIME);
    render(&g.level(map),&g,&mut after,false,true);
    let center=HEIGHT/2*WIDTH+WIDTH/2;
    if before[center]==after[center] || during[center]==before[center] {
        return Err("The exit animation does not reveal the passage below the moving panel".into());
    }
    for &(material,(x,y)) in &gates {
        if g.door_motion(material)!=Some(1.0) || solid(&g.level(map),x as i32,y as i32,true) {
            return Err(format!("Door at {x},{y} fails to clear the passage"));
        }
    }
    println!("Verified continuous opening and collision for armory, cache, exit and core gates");
    Ok(())
}

fn check_lift(map:&Map)->Result<(),String> {
    let mut g=Game::new();
    g.pos=point(16.5,19.5);
    g.angle=FRAC_PI_2;
    let require=|good,message:&str| if good {Ok(())} else {Err(message.to_string())};
    g.use_control(map);
    require(!g.lift_boarding(),"The lift starts without the amber core")?;
    g.core=true;
    require(g.use_control(map) && g.lift_boarding(),"The lift lever fails to arm")?;
    require(solid(&g.level(map),21,20,true),"Closed gate permits boarding")?;
    g.tick_ant(map,OPEN_TIME/2.0);
    require(solid(&g.level(map),21,20,true),"A half-open gate permits boarding")?;
    g.tick_ant(map,OPEN_TIME/2.0);
    require(!solid(&g.level(map),21,20,true) && solid(&g.level(map),21,21,true),
        "The boarding gate and upper landing are not interlocked")?;
    g.tick_ant(map,LIFT_BOARD_TIME+0.01);
    require(!g.lift_boarding() && solid(&g.level(map),21,20,true),"An empty lift fails to reset")?;
    require(g.use_control(map) && g.lift_boarding(),"The lift cannot be retried")?;
    g.tick_ant(map,OPEN_TIME);
    g.pos=point(21.5,20.5);
    g.objective();
    g.tick_ant(map,LIFT_ASCENT/2.0);
    require(g.platform_height()>0.22 && g.platform_height()<0.44 && solid(&g.level(map),21,21,true),
        "The landing opens while the platform is rising")?;
    g.tick_ant(map,LIFT_ASCENT);
    require(!solid(&g.level(map),21,21,true) && g.platform_height()==0.44,
        "The platform fails to reach the landing")?;
    println!("Verified lift power, timeout, retry, ascent and landing interlock");
    Ok(())
}

fn check_feedback()->Result<(),String> {
    let map=map();
    let mut g=Game::new();
    g.pos=point(4.5,17.5);
    g.view_floor=map.floor(g.pos);
    g.angle=0.0;
    for ant in &mut g.ants { ant.hp=0; }
    for spawn in [
        Ant::new(point(5.5,17.5),false),
        Ant::new(point(5.5,17.5),true),
        Ant::spitter(point(5.5,17.5)),
        Ant::warden(point(5.5,17.5)),
    ] {
        let species=spawn.species();
        g.ants[0]=spawn;
        g.ants[0].hp=30;
        g.ants[0].recovery=1.0;
        g.tool=Tool::Riveter;
        g.riveter=true;
        g.rivets=1;
        g.rivet_reload=0.0;
        g.blood.clear();
        g.attack(&map);
        if !g.ants[0].shattered || g.ants[0].hp!=0
            || !(1..=3).all(|kind|g.blood.iter().any(|drop|drop.fragment==kind)) {
            return Err("A close lethal Riveter blast fails to shatter a species".into());
        }
        let count=g.blood.len();
        for _ in 0..160 { g.tick_ant(&map,1.0/60.0); }
        if g.blood.len()!=count || g.blood.iter().any(|drop|!drop.landed || drop.species!=species) {
            return Err("Species-specific remains do not persist on the floor".into());
        }
    }
    let stride=128*128*4*4;
    for (i,species) in ant_models::DEBRIS.chunks_exact(stride).enumerate() {
        if ant_models::DEBRIS[..i*stride].chunks_exact(stride).any(|other|other==species)
            || species.chunks_exact(stride/4).any(|piece|!piece.iter().skip(3).step_by(4).any(|&a|a>=110)) {
            return Err("Debris atlas contains an empty or shared species".into());
        }
    }
    g.hp=50;
    g.armor=0;
    for (pickup,expected) in [(PickupKind::Aid(25),0x35a04f),(PickupKind::Armor(25),0x3c7fce)] {
        if !pickup.collect(&mut g) || g.pickup_flash!=Some((expected,0.28)) {
            return Err("A health or armor pickup fails to trigger its screen tint".into());
        }
    }
    g.ants[0]=Ant::warden(point(5.5,17.5));
    g.ants[0].hp=9;
    g.ants[0].recovery=1.0;
    g.tool=Tool::Resonator;
    g.hit_ant(0,PULSE_DAMAGE);
    if g.ants[0].shattered || g.ants[0].hp>0 {
        return Err("A standard pistol kill fails to leave a normal corpse".into());
    }
    let slime_before=g.blood.iter().filter(|drop|drop.fragment==4).count();
    for _ in 0..45 { g.tick_ant(&map,1.0/60.0); }
    if g.blood.iter().filter(|drop|drop.fragment==4).count()!=slime_before+4 {
        return Err("A normal death fails to leave a slime trail".into());
    }
    let mut silhouettes=Vec::new();
    for ant in [Ant::new(g.pos,false),Ant::new(g.pos,true),Ant::spitter(g.pos),Ant::warden(g.pos)] {
        let pose=ant_animation::SpritePose::new(&ant,0,0.0);
        let silhouette=(0..264).flat_map(|y|(0..288).map(move |x|(x,y)))
            .map(|(x,y)|pose.pixels[pose.sample(x,y)+3]>=pose.cutoff).collect::<Vec<_>>();
        if silhouettes.contains(&silhouette) { return Err("Two ant species have the same silhouette".into()); }
        silhouettes.push(silhouette);
    }
    let mut frame=vec![0;WIDTH*HEIGHT];
    let mut portraits=Vec::new();
    for (hp,hurt) in [(100,0.0),(100,0.22),(65,0.0),(40,0.0),(15,0.0),(0,0.0)] {
        g.hp=hp;
        g.hurt=hurt;
        render_status(&mut frame,&g,true,1);
        let portrait=frame.chunks_exact(WIDTH).skip(STATUS_Y as usize+2)
            .flat_map(|row|row[470..586].iter().copied()).collect::<Vec<_>>();
        if portraits.contains(&portrait) { return Err("Two portrait states render identically".into()); }
        portraits.push(portrait);
    }
    g.death_age=0.0;
    render(&map,&g,&mut frame,false,true);
    let at_death=frame[..HUD as usize*WIDTH].to_vec();
    g.death_age=0.45;
    render(&map,&g,&mut frame,false,true);
    if at_death==frame[..HUD as usize*WIDTH] {
        return Err("The death camera never descends".into());
    }
    println!("Four silhouettes, shattering for all species, six portrait states and the death camera verified.");
    Ok(())
}

fn check_cover()->Result<(),String> {
    for (chapter,from,to) in [
        (Chapter::BURROW,point(2.5,16.5),point(4.5,16.5)),
        (Chapter::FOUNDRY,point(19.5,9.5),point(19.5,11.5)),
        (Chapter::ROOTS,point(14.5,19.5),point(16.5,19.5)),
        (Chapter::RELAY,point(13.5,16.5),point(13.5,18.5)),
    ] {
        let map=chapter.layout();
        let mut g=chapter.begin(None);
        g.pos=from;
        for ant in &mut g.ants { ant.hp=0; }
        g.ants[0]=Ant::new(to,false);
        let delta=point(to.x-from.x,to.y-from.y);
        let angle=delta.y.atan2(delta.x);
        for _ in 0..40 { walk(&map,&mut g.pos,delta.x/40.0,delta.y/40.0,false); }
        if !clear(&map,from,false) || !clear(&map,to,false) || distance(g.pos,from)>=0.5
            || visible(&map,from,to,false) || g.target(&map,angle,9.0,0.4).is_some() {
            return Err(format!("{} cover admits movement or a shot",chapter.title()));
        }
        g.ants[0].hp=0;
        g.pos=to;
        g.acid.push(Acid::new(&map,from,to));
        let hp=g.hp;
        for _ in 0..22 {
            g.tick_ant(&map,0.02);
            if g.acid.iter().any(|drop|drop.splash) { break; }
        }
        if !g.acid.iter().any(|drop|drop.splash && distance(drop.pos,to)>0.5) || g.hp!=hp {
            return Err(format!("{} cover fails to block acid",chapter.title()));
        }
        let fresh=chapter.begin(None);
        for ant in &fresh.ants[..chapter.foes()] {
            if !clear(&map,ant.pos,false) {
                return Err(format!("{} enemy starts inside terrain at {:?}",chapter.title(),ant.pos));
            }
        }
        for (i,supply) in chapter.definition().pickups.iter().enumerate() {
            let footprint=0.29;
            for dx in [-footprint,footprint] {
                for dy in [-footprint,footprint] {
                    let p=point(supply.pos.x+dx,supply.pos.y+dy);
                    if solid(&map,p.x.floor() as i32,p.y.floor() as i32,false) || map.floor(p)!=map.floor(supply.pos) {
                        return Err(format!("{} pickup intersects terrain at {:?}",chapter.title(),supply.pos));
                    }
                }
            }
            let mut pickup=chapter.begin(None);
            pickup.hp=50;
            pickup.armor=0;
            pickup.pos=supply.pos;
            let items=pickup.items();
            if !matches!(supply.when,Activation::Always) {
                pickup.objective();
                if pickup.collected[i] {
                    return Err(format!("{} grants a locked pickup at {:?}",chapter.title(),supply.pos));
                }
                match supply.when {
                    Activation::CacheOpen => pickup.cache_door=OPEN_TIME,
                    _ => return Err(format!("{} pickup check needs a trigger at {:?}",chapter.title(),supply.pos)),
                }
            }
            pickup.objective();
            pickup.objective();
            if !pickup.collected[i] || pickup.items()!=items+1 {
                return Err(format!("{} pickup does not count once at {:?}",chapter.title(),supply.pos));
            }
        }
    }
    println!("All four maps: cover blocks walking, hitscan and acid. Enemy and new pickup placements verified.");
    Ok(())
}

fn check_layout(map:&Map)->Result<(),String> {
    let entries=burrow::PICKUPS.iter().map(|pickup| (pickup.pos,pickup.size*0.5,pickup.size))
        .collect::<Vec<_>>();
    for (index,&(pos,radius,height)) in entries.iter().enumerate() {
        let ground=map.floor(pos);
        for y in (pos.y-radius).floor() as i32..=(pos.y+radius).floor() as i32 {
            for x in (pos.x-radius).floor() as i32..=(pos.x+radius).floor() as i32 {
                let nearest=point(pos.x.clamp(x as f32,x as f32+1.0),pos.y.clamp(y as f32,y as f32+1.0));
                if distance(pos,nearest)>=radius { continue; }
                if solid(map,x,y,false) || (map.floor_at(x,y)-ground).abs()>0.001
                    || ground+height>map.ceiling_at(x,y) {
                    return Err(format!("Asset at {:.2},{:.2} intersects terrain at {x},{y}",pos.x,pos.y));
                }
            }
        }
        for &(other,other_radius,other_height) in &entries[..index] {
            let other_ground=map.floor(other);
            if ground<other_ground+other_height && other_ground<ground+height
                && distance(pos,other)<radius+other_radius+0.03 {
                return Err(format!("Assets at {:.2},{:.2} and {:.2},{:.2} overlap",pos.x,pos.y,other.x,other.y));
            }
        }
    }
    for boundary in -4..=4 {
        let u=boundary as f32;
        if mirrored_texel(u-0.0001)!=mirrored_texel(u+0.0001) {
            return Err(format!("Unequal repeating texture edges at {boundary}"));
        }
    }
    println!("Verified {} pickups against terrain and each other",burrow::PICKUPS.len());
    Ok(())
}

fn is_nursery(x:f32,y:f32)->bool {
    (8.95..20.85).contains(&x) && (6.70..15.20).contains(&y)
}

fn light_pool(x:f32,y:f32,center:Point,radius:f32)->f32 {
    let dx=f64::from(x-center.x);
    let dy=f64::from(y-center.y);
    let squared=dx*dx+dy*dy;
    if squared>=f64::from(radius)*f64::from(radius) {return 0.0;}
    let strength=(1.0-squared.sqrt() as f32/radius).max(0.0);
    strength*strength
}

fn mirrored_texel(value:f32)->usize {
    let period=value-(value*0.5).floor()*2.0;
    ((period.min(2.0-period)*256.0) as usize).min(255)
}

fn mine_material(tile:usize,u:f32,v:f32,light:f32)->u32 {
    let panel_texel=|value:f32| ((value.clamp(0.0,1.0)*256.0) as usize).min(255);
    let x=if tile==3 {panel_texel(u)} else {mirrored_texel(u)};
    let y=if tile==3 {panel_texel(v)} else {mirrored_texel(v)};
    let i=(tile*256*256+y*256+x)*4;
    let channel=|base:u8| (base as f32*light).clamp(0.0,255.0) as u32;
    rgb(channel(MINE_FINISH[i+2]),channel(MINE_FINISH[i+1]),channel(MINE_FINISH[i]))
}
fn painted_surface(tile:usize,u:f32,v:f32,world:Point,depth:f32,light:f32)->u32 {
    let x=mirrored_texel(u);
    let y=mirrored_texel(v);
    let i=(tile*256*256+y*256+x)*4;
    let warm=light_pool(world.x,world.y,point(10.65,14.58),4.6);
    let green=light_pool(world.x,world.y,point(9.42,11.44),2.6)
        +0.65*light_pool(world.x,world.y,point(12.32,12.42),2.0);
    let falloff=light/(1.0+depth*0.09);
    let r=(MATERIALS[i+2] as f32*(falloff+warm*0.32)+warm*32.0).min(255.0);
    let g=(MATERIALS[i+1] as f32*(falloff+warm*0.18)+green*41.0+warm*11.0).min(255.0);
    let b=(MATERIALS[i] as f32*falloff+green*31.0).min(255.0);
    rgb(r as u32,g as u32,b as u32)
}
fn dark_grade(color:u32,pos:Point,depth:f32,roof:bool)->u32 {
    let (r,g,b)=(((color>>16)&255) as f32,((color>>8)&255) as f32,(color&255) as f32);
    let lamp=if is_nursery(pos.x,pos.y) {point(11.2,14.66)}
        else if pos.x>23.0 && pos.y<12.0 {point(27.5,5.1)}
        else if pos.y>=17.0 && pos.x>9.0 {point(17.65,17.1)}
        else {point(6.6,15.2)};
    let warm=light_pool(pos.x,pos.y,lamp,if roof {5.0} else {5.8});
    let cold=light_pool(pos.x,pos.y,point(9.4,11.35),3.7)
        +light_pool(pos.x,pos.y,point(12.4,12.4),2.6)*0.45;
    let shade=((if roof {0.52} else {0.69})/(1.0+depth*0.058)).max(0.27);
    let luminance=r*0.33+g*0.50+b*0.17;
    let cap=|v:f32|v.clamp(0.0,255.0) as u32;
    rgb(cap(r*(shade+warm*0.38)+warm*35.0-cold*5.0),
        cap(g*(shade+warm*0.32)+warm*15.0+cold*(18.0+luminance*0.18)),
        cap(b*(shade+0.07+warm*0.13)+warm*3.0+cold*(23.0+luminance*0.17)))
}
fn plane_color(wx:f32,wy:f32,t:f32,roof:bool,cozy:bool)->u32 {
    if !roof && wy>=11.95 && wy<14.0 && wx>=3.5 && wx<8.0 {
        let wire=(if (3.5..=7.28).contains(&wx) {(wy-12.25).abs()} else {1.0})
            .min(if (12.25..=13.55).contains(&wy) {(wx-7.28).abs()} else {1.0})
            .min(if wx>=7.28 {(wy-13.55).abs()} else {1.0})
            .min(if wy<=12.25 {(wx-3.5).abs()} else {1.0});
        if wire<0.042 {
            return if wire<0.019 {0x956148} else {0x453031};
        }
    }
    let spent_cell=((wx-18.42).abs()<0.075 && (wy-5.22).abs()<0.14)
        || ((wx-18.49).abs()<0.045 && (wy-5.13).abs()<0.046);
    if !roof && spent_cell {
        return if wy<5.17 {0x82a59a} else {0x565956};
    }
    let world=point(wx,wy);
    let border=(wx-8.95).min(20.85-wx).min(wy-6.70).min(15.20-wy);
    let nursery_mix=if cozy { (border/0.55).clamp(0.0,1.0) } else {0.0};
    let nursery_surface=|| painted_surface(
        if roof {3} else {1},wx*0.71,wy*0.70,world,t,if roof {0.72} else {1.25});
    if nursery_mix==1.0 { return nursery_surface(); }
    let blend_nursery=|base:u32| {
        if nursery_mix==0.0 { return base; }
        let painted=nursery_surface();
        let weight=nursery_mix*nursery_mix*(3.0-2.0*nursery_mix);
        let channel=|shift:u32| {
            let from=((base>>shift)&255) as f32;
            let to=((painted>>shift)&255) as f32;
            (from+(to-from)*weight).round() as u32
        };
        rgb(channel(16),channel(8),channel(0))
    };
    let fx=wx-wx.floor();
    let fy=wy-wy.floor();
    let grit=((wx*8.0).floor() as i32*17+(wy*8.0).floor() as i32*31).rem_euclid(12) as f32;
    let rail=wx>=9.0 && wx<26.0 && (17.0..20.0).contains(&wy);
    let workshop=wx<8.0 && wy>=12.0;
    let vault=wx>=23.0 && wy<10.0;
    let nursery=!workshop && !vault && !rail;
    let stripe=(wy-17.8).abs().min((wy-19.0).abs());
    let moss=nursery && wx>9.0 && (wx*1.1).sin()+(wy*1.75).cos()+grit*0.027>1.16;
    let lamp=roof && (workshop || vault) && ((wx.floor() as i32 + wy.floor() as i32*3).rem_euclid(5)==0)
                && (fx-0.5).abs()<0.17 && (fy-0.5).abs()<0.27;
    // Keep explicit track geometry and light fixtures above the painted base.
    let track_surface=rail && (stripe<0.064 ||
        ((17.62..19.18).contains(&wy) && (0.38..0.61).contains(&fx)));
    if !lamp && !track_surface {
        if roof {
            return blend_nursery(painted_surface(3,wx*0.71,wy*0.70,world,t,0.64));
        }
        let light=(1.12/(1.0+t*0.09)).max(0.42);
        let mut ground=mine_material(2,wx*0.68,wy*0.68,light);
        if workshop && (fx<0.028 || fy<0.028) { ground=(ground&0x00fefefe)>>1; }
        return blend_nursery(ground);
    }
    let color=if roof {
        if lamp {(238.0,160.0,80.0)} else if nursery && (fx-0.47-0.21*(wy*2.7).sin()).abs()<0.072 {
            (95.0,57.0,43.0)
        } else {(56.0,43.0,44.0)}
    } else if rail && stripe<0.064 {(151.0,158.0,147.0)}
    else if rail && (17.62..19.18).contains(&wy) && (0.38..0.61).contains(&fx) {(98.0,56.0,37.0)}
    else if (workshop||vault) && (fx<0.037 || fy<0.037) {(32.0,27.0,29.0)}
    else if workshop {(105.0,80.0,66.0)}
    else if moss {(68.0,91.0,63.0)}
    else if cozy {(94.0,60.0,44.0)}
    else {(61.0,40.0,36.0)};
    let lamp_pool=if !roof && nursery {
        let d=(wx-CELL.x).hypot(wy-CELL.y);
        (1.0-d/4.0).max(0.0)*0.41
    } else {0.0};
    let light=(1.0/(0.85+t*0.16)).clamp(0.14,0.95)+lamp_pool;
    let shade=|v:f32| ((v+grit)*light).min(255.0) as u32;
    rgb(shade(color.0),shade(color.1),shade(color.2))
}

const CONTROL_RES:usize=112;
const CONTROL_POSES:usize=13;

#[derive(Clone,Copy)]
enum LeverLamp { Locked, Closed, Open }

#[derive(Clone,Copy)]
struct LeverState { travel:f32, lamp:LeverLamp }

impl LeverState {
    fn new(opening:f32,powered:bool)->Self {
        let lamp=if opening>=OPEN_TIME {LeverLamp::Open}
            else if powered {LeverLamp::Closed} else {LeverLamp::Locked};
        Self {travel:(opening/0.28).clamp(0.0,1.0),lamp}
    }
}

fn control_atlas()->&'static [u32] {
    static ATLAS:std::sync::OnceLock<Vec<u32>>=std::sync::OnceLock::new();
    ATLAS.get_or_init(|| {
        let mut pixels=Vec::with_capacity(CONTROL_RES*CONTROL_RES*CONTROL_POSES*3);
        for lamp in [LeverLamp::Locked,LeverLamp::Closed,LeverLamp::Open] {
            for frame in 0..CONTROL_POSES {
                let progress=frame as f32/(CONTROL_POSES-1) as f32;
                for y in 0..CONTROL_RES {
                    for x in 0..CONTROL_RES {
                        pixels.push(paint_control(x,y,progress,lamp));
                    }
                }
            }
        }
        pixels
    })
}

fn control_surface(u:f32,v:f32,state:LeverState)->u32 {
    let coordinate=|value:f32| ((value*CONTROL_RES as f32) as usize).min(CONTROL_RES-1);
    let frame=(state.travel*(CONTROL_POSES-1) as f32).round() as usize;
    let pose=state.lamp as usize*CONTROL_POSES+frame;
    control_atlas()[(pose*CONTROL_RES+coordinate(v))*CONTROL_RES+coordinate(u)]
}

fn paint_control(x:usize,y:usize,progress:f32,state:LeverLamp)->u32 {
    let u=(x as f32+0.5)/CONTROL_RES as f32;
    let v=(y as f32+0.5)/CONTROL_RES as f32;
    let patina=((x*29+y*17+x*y*3)%17) as i32-8;
    let shade=|color:u32,light:i32| {
        let component=|shift:u32| (((color>>shift)&255) as i32+light+patina/2).clamp(0,255) as u32;
        rgb(component(16),component(8),component(0))
    };
    let bevel=0.35-(u-0.5).abs().max((v-0.53).abs()*1.04);
    let chamfer=0.61-((u-0.5).abs()+(v-0.53).abs());
    let edge=bevel.min(chamfer);
    if edge<0.0 { return mine_material(0,u,v,1.02); }
    if edge<0.018 { return shade(0x342825,0); }
    if edge<0.037 {
        return shade(0x946749,if v<0.53 && u<0.71 {22} else {-21});
    }
    for (bx,by) in [(0.23,0.26),(0.77,0.26),(0.23,0.79),(0.77,0.79)] {
        let (dx,dy)=(u-bx,v-by);
        let radius=dx*dx+dy*dy;
        if radius<0.033_f32.powi(2) {
            if radius>0.025_f32.powi(2) { return 0x302725; }
            if (dx+dy*0.65).abs()<0.006 { return 0x543b2e; }
            return shade(0xb88a59,if dx+dy<0.0 {20} else {-18});
        }
    }
    let lamp=((u-0.5)/0.101).powi(2)+((v-0.30)/0.038).powi(2);
    if lamp<1.27 {
        if lamp>0.95 { return shade(0x845d43,9); }
        let color=match state {
            LeverLamp::Locked=>0x782c2c,
            LeverLamp::Closed=>0xde3a35,
            LeverLamp::Open=>0x52ca53,
        };
        return shade(color,if v<0.301 {23} else {-5});
    }
    let tip_x=0.36+progress*0.28;
    let tip_y=0.437-progress*(1.0-progress)*0.12;
    let pivot=point(0.5,0.676);
    let vx=tip_x-pivot.x;
    let vy=tip_y-pivot.y;
    let length=(vx*vx+vy*vy).sqrt();
    let local=|offset_x:f32,offset_y:f32| {
        let dx=u-pivot.x-offset_x;
        let dy=v-pivot.y-offset_y;
        ((dx*vx+dy*vy)/(length*length),(dx*vy-dy*vx)/length)
    };
    let (along,cross)=local(0.0,0.0);
    if (0.74..=1.11).contains(&along) && cross.abs()<0.061 {
        let groove=((along-0.74)*37.0).fract()<0.31;
        let highlight=if cross< -0.035 {24} else if cross>0.030 {-22} else {0};
        return shade(0x8e5737,highlight-if groove {19} else {0});
    }
    if (0.10..=0.86).contains(&along) && cross.abs()<0.030 {
        let highlight=if cross< -0.012 {41} else if cross>0.014 {-21} else {12};
        return shade(0x94735a,highlight);
    }
    let hub=(u-pivot.x).powi(2)+(v-pivot.y).powi(2);
    if hub<0.074_f32.powi(2) {
        let inner=hub<0.047_f32.powi(2);
        return shade(if inner {0xb98962} else {0x41332d},if u+v<pivot.x+pivot.y {16} else {-13});
    }
    let (shadow_along,shadow_cross)=local(0.027,0.025);
    if (0.05..=1.14).contains(&shadow_along) && shadow_cross.abs()<0.059 {
        return shade(0x262524,0);
    }
    if (u-0.5).abs()<0.225 && (0.37..0.75).contains(&v) {
        return shade(0x453e37,((y/2+x/5)%5) as i32);
    }
    shade(0x514139,0)
}

fn wall_color(map:&Map,hit:Hit,v:f32,cozy:bool,full:bool,inside:Point)->u32 {
    if cozy && (is_nursery(inside.x,inside.y) || is_nursery(hit.x as f32+0.5,hit.y as f32+0.5)) {
        let pillar=(13..=16).contains(&hit.x) && (8..=10).contains(&hit.y);
        let x=if hit.side {hit.x as f32} else {hit.along};
        let y=if hit.side {hit.along} else {hit.y as f32};
        return painted_surface(if pillar {2} else if full {0} else {1},
            hit.along*0.63,v*0.94,point(x,y),hit.distance,if hit.side {1.27} else {1.03});
    }
    let a=hit.along.rem_euclid(1.0);
    let light=(1.0/(0.69+hit.distance*0.19)).clamp(0.2,1.05)*if hit.side {1.0} else {0.83};
    let strata=(v*41.0+(hit.along*4.0).sin()*1.5).sin()*9.0;
    let grit=((a*103.0) as i32*29+(v*89.0) as i32*43+hit.x*41+hit.y*37).rem_euclid(17);
    let nursery=(9..=20).contains(&hit.x) && (7..=15).contains(&hit.y);
    let workshop=hit.y>=12 && hit.x<9;
    let vault=hit.x>23 && hit.y<10;
    let gate=tile(map,hit.x,hit.y)==b'G';
    let rail=hit.x>9 && hit.y>=16;
    if full && !gate {
        if workshop || rail {
            return mine_material(0,a,v,light*1.1);
        }
        if vault {
            return mine_material(1,hit.along*0.72,v,light*1.24);
        }
        let terrain=if inside.y>22.0 {1} else {0};
        return painted_surface(terrain,hit.along*0.63,v*0.94,inside,hit.distance,light*1.26);
    }
    let id=(hit.x*13+hit.y*19).rem_euclid(13);
    let trim=a<0.08 || a>0.92 || !(0.07..=0.93).contains(&v);
    let root=(a-0.5-0.18*(v*6.0+id as f32).sin()).abs();
    let pillar=(13..=16).contains(&hit.x) && (8..=10).contains(&hit.y);
    let cap=((a-0.44)/0.17).powi(2)+((v-0.72)/0.07).powi(2)<1.0;
    let stalk=(a-0.44).abs()<0.025 && (0.74..0.93).contains(&v);
    let vein=((a-0.52)*1.6+(v-0.47)*0.43).abs()+((v-0.47)-(a-0.52)*0.28).abs()<0.19;
    let mat=if !full {if v<0.22 {(160,113,74)} else {(86,67,53)}}
        else if workshop || gate || rail {
            if id%3==0 && (0.34..0.66).contains(&a) && (0.18..0.32).contains(&v) {(245,173,85)}
            else if trim {(67,48,42)}
            else if id%2==0 && (0.2..0.8).contains(&a) && (0.27..0.61).contains(&v) && (v*22.0).fract()<0.42 {(47,52,49)}
            else if gate {(73,104,88)}
            else {(108,81,65)}
        } else if vault && id%2==0 && vein {(224,132,67)}
        else if nursery && id%3==0 && (cap||stalk) {if cap {(148,203,111)} else {(79,120,75)}}
        else if pillar {if root<0.075 {(153,98,60)} else if (a*14.0+v*1.5).fract()<0.22 {(65,40,32)} else {(108,63,45)}}
        else if nursery && root<0.06 {(99,57,41)}
        else if vault {(155,81,51)}
        else if cozy {(132,91,67)}
        else {(104,68,60)};
    let shade=|base:i32| ((base as f32+strata+grit as f32)*light).clamp(0.0,255.0) as u32;
    rgb(shade(mat.0),shade(mat.1),shade(mat.2))
}
fn right_paw(frame:&mut [u32],left:i32,top:i32,tilt:f32,shot:f32,continuation:f32,factor:usize)->(i32,i32) {
    const WIDTH_ON_SCREEN:i32=139;
    const HEIGHT_ON_SCREEN:i32=139;
    const PIVOT:(f32,f32)=(69.0,116.0);
    let stride=WIDTH*factor;
    let scale=factor as i32;
    let (sin,cos)=tilt.sin_cos();
    const CUFF_START:f32=95.0;
    let cuff_scale=(HEIGHT_ON_SCREEN as f32-CUFF_START)
        /(HEIGHT_ON_SCREEN as f32-CUFF_START+continuation);

    for y in (top-20*scale).max(0)..(top+(HEIGHT_ON_SCREEN+12+continuation.ceil() as i32)*scale).min(HUD*scale) {
        for x in (left-27*scale).max(0)..(left+(WIDTH_ON_SCREEN+32)*scale).min(stride as i32) {
            let u=(x-left) as f32/factor as f32-PIVOT.0;
            let v=(y-top) as f32/factor as f32-PIVOT.1;
            let sx=u*cos+v*sin+PIVOT.0;
            let raw_y=-u*sin+v*cos+PIVOT.1;
            // Keep the cuff anchored below the viewport even when recoil lifts the hand.
            let sy=if raw_y>CUFF_START {CUFF_START+(raw_y-CUFF_START)*cuff_scale} else {raw_y};
            if sx<0.0 || sx>=WIDTH_ON_SCREEN as f32 || sy<0.0 || sy>=HEIGHT_ON_SCREEN as f32 { continue; }
            let fx=(sx+0.5)*116.0/WIDTH_ON_SCREEN as f32-0.5;
            let fy=(sy+0.5)*116.0/HEIGHT_ON_SCREEN as f32-0.5;
            let tx=fx.floor() as i32;
            let ty=fy.floor() as i32;
            let dx=fx-tx as f32;
            let dy=fy-ty as f32;
            let at=|x:i32,y:i32|->Option<usize> {
                if (0..116).contains(&x) && (0..116).contains(&y) {
                    Some((y as usize*116+x as usize)*4)
                } else {None}
            };
            let samples=[
                (at(tx,ty),(1.0-dx)*(1.0-dy)),(at(tx+1,ty),dx*(1.0-dy)),
                (at(tx,ty+1),(1.0-dx)*dy),(at(tx+1,ty+1),dx*dy),
            ];
            let mut opacity=0.0;
            let mut channels=[0.0f32;3];
            for (p,weight) in samples {
                let Some(i)=p else {continue};
                let alpha=((RESONATOR[i+3] as f32-167.0)/76.0).clamp(0.0,1.0)*weight;
                opacity+=alpha;
                for c in 0..3 { channels[c]+=RESONATOR[i+c] as f32*alpha; }
            }
            if opacity<0.015 { continue; }
            if opacity>0.995 {
                if let Some(i)=at(fx.round() as i32,fy.round() as i32) {
                    channels=[RESONATOR[i] as f32,RESONATOR[i+1] as f32,RESONATOR[i+2] as f32];
                    opacity=1.0;
                }
            }
            let highlight=if shot<0.18 && sy<44.0 { (1.0-shot/0.18)*26.0 } else {0.0};
            channels[0]+=highlight*0.5*opacity;
            channels[1]+=highlight*opacity;
            let out=&mut frame[y as usize*stride+x as usize];
            let mix=|index:usize| {
                let background=((*out>>(index*8))&255) as f32;
                (channels[index]+background*(1.0-opacity)).clamp(0.0,255.0) as u32
            };
            *out=rgb(mix(2),mix(1),mix(0));
        }
    }
    let (sx,sy)=(36.0-PIVOT.0,3.0-PIVOT.1);
    (left+((PIVOT.0+sx*cos-sy*sin)*factor as f32) as i32,top+((PIVOT.1+sx*sin+sy*cos)*factor as f32) as i32)
}
fn clay_door(edge:Hit,v:f32)->u32 {
    let u=edge.along.rem_euclid(1.0);
    let jamb=!(0.11..0.89).contains(&u) || v<0.07;
    let h=v;
    let trim=u<0.18 || u>0.82 || (h*4.0).fract()<0.055;
    let seal=(u-0.5).abs()*0.8+(h-0.32).abs()<0.075;
    let knob=((u-0.72)*1.5).powi(2)+(h-0.61).powi(2)<0.003;
    let shade=((u*113.0) as i32*17+(h*125.0) as i32*29).rem_euclid(13) as u32;
    if jamb {rgb(104+shade,63+shade,46+shade)}
    else if knob || seal {0xe5a65f}
    else if trim {rgb(102+shade,56+shade,40+shade)}
    else {mine_material(3,u,h,1.10)}
}
const RIVETER_PICKUP:&[u8;192*192*4]=include_bytes!("../assets/riveter-matching-pickup.bgra");
const RIVETER_VIEW:&[u8;920*800*4]=include_bytes!("../assets/riveter-aim-hd.bgra");

const RIVETER_CYCLE_W:usize=680;
const RIVETER_CYCLE_H:usize=732;
const RIVETER_LIFT:&[u8;RIVETER_CYCLE_W*RIVETER_CYCLE_H*4]=include_bytes!("../assets/riveter-lift-hd.bgra");
const RIVETER_PUMP_FORWARD:&[u8;RIVETER_CYCLE_W*RIVETER_CYCLE_H*4]=include_bytes!("../assets/riveter-forward-hd.bgra");
const RIVETER_PUMP_BACK:&[u8;RIVETER_CYCLE_W*RIVETER_CYCLE_H*4]=include_bytes!("../assets/riveter-back-hd.bgra");

fn render_riveter(frame:&mut [u32],g:&Game,factor:usize,phase:f32) {
    use weapon_animation::RiveterFrame::*;
    let (pose,flash)=weapon_animation::riveter(g.rivet_reload);
    let (sprite,source_w,source_h,tip_u,tip_v,shape):(&[u8],_,_,_,_,_)=match pose {
        Aim=>(RIVETER_VIEW,920,800,0.489,0.089,213.0/270.0),
        Lift=>(RIVETER_LIFT,RIVETER_CYCLE_W,RIVETER_CYCLE_H,0.379,0.242,506.0/470.0),
        SlideForward=>(RIVETER_PUMP_FORWARD,RIVETER_CYCLE_W,RIVETER_CYCLE_H,0.408,0.094,586.0/544.0),
        SlideBack=>(RIVETER_PUMP_BACK,RIVETER_CYCLE_W,RIVETER_CYCLE_H,0.408,0.094,586.0/544.0),
    };
    let [tip_x,tip_y,size]=weapon_animation::riveter_motion(g.rivet_reload);
    let stride=WIDTH*factor;
    let rows=HUD as usize*factor;
    let cx=(stride/2) as i32;
    let unit=stride as f32/1056.0;
    let px=|value:f32| (value*unit).round() as i32;
    let width=(size*unit).round() as i32;
    let height=(size*shape*unit).round() as i32;
    let x_offset=(tip_x*unit-tip_u*width as f32).round() as i32;
    let y_offset=(tip_y*unit-tip_v*height as f32).round() as i32;
    let swap=if g.swap>SWAP_IN {(SWAP_TIME-g.swap)/SWAP_OUT} else {g.swap/SWAP_IN};
    let left=cx+x_offset+px(g.lean*10.0+phase.sin()*g.gait*7.0+swap*55.0);
    let top=rows as i32+y_offset+px(swap*170.0+(phase*2.0).cos()*g.gait*4.0);
    for y in 0..height {
        let row=top+y;
        if !(0..rows as i32).contains(&row) { continue; }
        let source_y=y as usize*source_h/height as usize;
        for x in 0..width {
            let column=left+x;
            if !(0..stride as i32).contains(&column) { continue; }
            let source_x=x as usize*source_w/width as usize;
            let start=(source_y*source_w+source_x)*4;
            let alpha=u32::from(sprite[start+3]);
            if alpha<100 { continue; }
            let index=row as usize*stride+column as usize;
            let old=frame[index];
            let blend=|channel:usize,shift:u32| (u32::from(sprite[start+channel])*alpha
                +((old>>shift)&255)*(255-alpha)+127)/255;
            frame[index]=rgb(blend(2,16),blend(1,8),blend(0,0));
        }
    }
    if flash!=0 {
        let muzzle=left+px(132.0);
        let length=px(if flash==1 {29.0} else {17.0});
        let spread=px(if flash==1 {12.0} else {7.0});
        for y in 0..length {
            let half=((length-y)*spread/length).max(1);
            let center=muzzle-y/9;
            rect_on(frame,stride,rows,center-half,top+px(19.0)-y,half*2+1,1,if y<12 {0xfff3be} else {0xec9e39});
        }
        if flash==1 { rect_on(frame,stride,rows,muzzle-px(24.0),top-px(5.0),px(3.0),px(3.0),0xffcb70); }
        else { rect_on(frame,stride,rows,muzzle-px(30.0),top-px(15.0),px(2.0),px(2.0),0xea9d48); }
    }
}

fn ui_rect(frame:&mut [u32],factor:usize,x:i32,y:i32,w:i32,h:i32,color:u32) {
    let scale=factor as i32;
    rect_on(frame,WIDTH*factor,HEIGHT*factor,x*scale,y*scale,w*scale,h*scale,color);
}
fn ui_label(frame:&mut [u32],factor:usize,x:i32,y:i32,text:&str,scale:i32,color:u32) {
    let unit=factor as i32;
    draw_label_at(frame,WIDTH*factor,HEIGHT*factor,x*unit,y*unit,text,scale*unit,color);
}
fn ui_center(frame:&mut [u32],factor:usize,x:i32,y:i32,text:&str,scale:i32,color:u32) {
    let unit=factor as i32;
    hud_center_at(frame,WIDTH*factor,HEIGHT*factor,x*unit,y*unit,text,scale*unit,color);
}

fn render(map:&Map,g:&Game,frame:&mut [u32],show_map:bool,dark:bool) {
    if show_map && !g.finished && g.hp>0 {
        automap::render(map,g,frame,1);
        return;
    }
    let (cy,center_wall)=scene::render(map,g,frame,dark);
    let flash=if g.hurt>0.0 {Some((0xab241e,g.hurt/0.22,0.22))}
        else {g.pickup_flash.map(|(color,left)|(color,left/0.28,0.15))};
    if let Some((color,phase,peak))=flash {
        let opacity=(phase.clamp(0.0,1.0)*peak*256.0) as u32;
        let tint=|shift:u32| ((color>>shift)&255)*opacity;
        let (r,g,b)=(tint(16),tint(8),tint(0));
        let retain=256-opacity;
        for pixel in &mut frame[..HUD as usize*WIDTH] {
            let blend=|shift:u32,tint:u32| (((*pixel>>shift)&255)*retain+tint)>>8;
            *pixel=rgb(blend(16,r),blend(8,g),blend(0,b));
        }
    }
    render_foreground(map,g,frame,dark,1,cy,center_wall);
}

fn render_foreground(map:&Map,g:&Game,frame:&mut [u32],dark:bool,factor:usize,cy:i32,center_wall:f32) {
    let stride=WIDTH*factor;
    let rows=HEIGHT*factor;
    let scale=factor as i32;
    let phase=g.stride*std::f32::consts::TAU/1.52;
    let cx=(WIDTH/2) as i32;
    if g.hp>0 && g.tool==Tool::Resonator {
        let (kick,flash)=weapon_animation::pistol(g.pulse);
        let shot=if flash {0.0} else {1.0};
        let lower=if g.swap>SWAP_IN {(SWAP_TIME-g.swap)/SWAP_OUT} else {g.swap/SWAP_IN};
        let lower=lower.clamp(0.0,1.0);
        let lowered=lower*lower*(3.0-2.0*lower);
        let sway=phase.sin()*g.gait*7.0+g.lean*9.0;
        let rise=(phase*2.0).cos()*g.gait*5.4;
        let left=cx-36+(sway+lowered*89.0) as i32;
        let top=HUD-131+(rise+lowered*171.0-kick) as i32;
        let tilt=lowered*0.20+g.lean*0.035+(kick*0.004);
        let (mx,my)=right_paw(frame,left*scale,top*scale,tilt,shot,(kick-rise).max(0.0)+11.0,factor);
        if flash {
            for y in 0..11i32 {
                let half=(5-y/2).max(1);
                rect_on(frame,stride,rows,mx-half*scale,my-y*scale,(half*2+1)*scale,scale,if y<6 {0xdcf8ff} else {0x75c7e9});
            }
        }
    }
    if g.hp>0 && g.tool==Tool::Riveter { render_riveter(frame,g,factor,phase); }
    if g.hp>0 && g.tongue>0.0 {
        let length=weapon_animation::tongue(g.tongue);
        let base=HUD;
        let stop=cy+((2.65-center_wall).max(0.0)*25.0) as i32;
        for y in (base-((base-stop) as f32*length) as i32)..base {
            let width=(2+(y-cy)/40).max(2);
            ui_rect(frame,factor,cx-width,y,width*2,1,0xed8d9d);
        }
    }
    render_status(frame,g,dark,factor);
    if let Some(lever)=g.chapter.lever().filter(|_|!g.finished && g.door==0.0) {
        let control=trace(map,g.pos,g.angle.cos(),g.angle.sin(),g.core,|_,_,_|{});
        if control.distance<=1.40 && (control.x as usize,control.y as usize)==lever {
            ui_rect(frame,factor,cx-131,cy+18,262,24,0x38241e);
            let label=if !g.chapter.definition().exit.ready(g) {g.chapter.definition().exit.required_label} else {"SPACE TO RELEASE"};
            ui_center(frame,factor,cx,cy+22,label,2,0xffd3a4);
        }
    }
    if !g.finished && g.hp>0 && g.facing_exit(map) {
        let label=if g.chapter.definition().exit.ready(g) {"SPACE TO OPEN"} else {g.chapter.definition().exit.required_label};
        ui_rect(frame,factor,cx-131,cy+18,262,24,0x38241e);
        ui_center(frame,factor,cx,cy+22,label,2,0xffd3a4);
    }
    if !g.finished && g.hp>0 {
        if let Some((speaker,message))=g.chapter.definition().radio.and_then(|radio|radio(g)) {
            ui_rect(frame,factor,cx-324,HUD-64,648,49,0x211c23);
            ui_center(frame,factor,cx,HUD-59,speaker,2,0xecc88d);
            ui_center(frame,factor,cx,HUD-39,message,2,0xe0ded2);
        }
    }
    if let Some((name,_))=g.secret_notice.filter(|(_,until)|g.time<*until) {
        ui_rect(frame,factor,cx-151,52,302,47,0x38241e);
        ui_center(frame,factor,cx,59,"SECRET FOUND",2,0xffd3a4);
        ui_center(frame,factor,cx,78,name,2,0xe2d6c3);
    }
    if g.finished {
        render_results(frame,g,factor);
    } else if g.hp==0 && g.death_age>=0.68 {
        ui_rect(frame,factor,cx-177,cy-50,354,100,0x18131a);
        ui_label(frame,factor,cx-90,cy-27,"THE COLONY WINS",2,0xf7ba7b);
        ui_label(frame,factor,cx-72,cy+10,"R TO RESTART",2,0xf3ddc1);
    }

}

fn render_results(frame:&mut [u32],g:&Game,factor:usize) {
    for pixel in frame.iter_mut().take(HUD as usize*WIDTH*factor*factor) {
        *pixel=(*pixel & 0x00fcfcfc)>>2;
    }
    let cx=WIDTH as i32/2;
    let cy=HUD/2;
    let x=cx-231;
    let top=cy-165;
    ui_rect(frame,factor,x,top,462,330,0x603c2b);
    ui_rect(frame,factor,x+3,top+3,456,324,0x251a19);
    ui_center(frame,factor,cx,top+26,g.chapter.title(),4,0xffca87);
    let status=if g.complete_clear() {"100% CLEAR"}
        else {g.chapter.definition().exit.results};
    ui_center(frame,factor,cx,top+68,status,3,0x9fe0bb);
    let progress=(g.results_age/0.85).clamp(0.0,1.0);
    let counted=|n:usize| (n as f32*progress).floor() as usize;
    for (i,(caption,found,total)) in [
        ("KILLS",g.kills(),g.chapter.foes()),("ITEMS",g.items(),g.chapter.item_total()),
        ("SECRET",g.secrets(),g.chapter.definition().secret_total),
    ].into_iter().enumerate() {
        if total==0 {continue;}
        let y=top+108+i as i32*36;
        let found=counted(found);
        ui_rect(frame,factor,x+30,y-4,402,30,0x382722);
        ui_label(frame,factor,x+49,y,caption,3,0xf1cfa9);
        ui_center(frame,factor,cx+20,y,&format!("{found} / {total}"),3,0xfbc58e);
        ui_center(frame,factor,cx+131,y,&format!("{}%",found*100/total),3,0xfbc58e);
    }
    for (i,(label,seconds)) in [
        ("TIME",g.time as u32),("PAR",g.chapter.par()),("TOTAL",(g.episode_time+g.time) as u32),
    ].into_iter().enumerate() {
        let middle=x+97+i as i32*134;
        let elapsed=counted(seconds as usize);
        ui_center(frame,factor,middle,top+222,label,2,0xdfbb98);
        ui_center(frame,factor,middle,top+242,&format!("{:02}:{:02}",elapsed/60,elapsed%60),3,0xffd5a5);
    }
    let footer=if g.chapter.next().is_some() {"ENTER  CONTINUE    ESC  PAUSE"} else {"ENTER  MAP MENU    ESC  PAUSE"};
    ui_center(frame,factor,cx,top+294,footer,2,0xc3a88d);

}
fn route(map:&Map,start:Point,end:Point,core:bool)->Vec<Point> {
    let id=|p:Point| p.y as usize*W+p.x as usize;
    let (first,last)=(id(start),id(end));
    let mut previous=[usize::MAX;W*H];
    previous[first]=first;
    let mut queue=VecDeque::from([first]);
    while let Some(cell)=queue.pop_front() {
        if cell==last {
            let mut cells=Vec::new();
            let mut current=last;
            while current!=first {
                cells.push(point((current%W) as f32+0.5,(current/W) as f32+0.5));
                current=previous[current];
            }
            cells.reverse();
            return cells;
        }
        let (x,y)=((cell%W) as i32,(cell/W) as i32);
        for (a,b) in [(x+1,y),(x-1,y),(x,y+1),(x,y-1)] {
            if solid(map,a,b,core) || (map.floor_at(x,y)-map.floor_at(a,b)).abs()>0.235 { continue; }
            let n=b as usize*W+a as usize;
            if previous[n]==usize::MAX { previous[n]=cell; queue.push_back(n); }
        }
    }
    Vec::new()
}
fn check_run(map:&Map)->bool {
    let mut g=Game::new();
    g.pos=EXIT_APPROACH;
    g.angle=FRAC_PI_2;
    if !g.use_exit(map) || g.door>0.0 { return false; }
    g=Game::new();
    for goal in [PISTOL,CELL,AMBER,EXIT_APPROACH] {
        for next in route(map,g.pos,goal,g.core) {
            let dx=(next.x-g.pos.x)/10.0;
            let dy=(next.y-g.pos.y)/10.0;
            for _ in 0..10 { walk(map,&mut g.pos,dx,dy,g.core); }
            if distance(g.pos,next)>0.01 { return false; }
        }
        g.objective();
    }
    if g.finished || !g.core || !g.owned || !g.collected[1] || g.ammo!=START_AMMO+CELL_AMMO { return false; }
    g.angle=FRAC_PI_2;
    if !g.use_exit(map) || g.door_open() || clear(map,point(4.5,22.5),true) { return false; }
    g.tick_ant(map,OPEN_TIME);
    let level=g.level(map);
    if !clear(&level,point(4.5,22.5),true) { return false; }
    for _ in 0..28 { walk(&level,&mut g.pos,0.0,0.08,g.core); }
    g.objective();
    g.finished
}
fn check_motion(map:&Map)->bool {
    let mut g=Game::new();
    g.angle=0.0;
    g.move_player(map,1.0,0.0,false,0.02);
    if !(0.1..1.0).contains(&g.velocity.x) || g.pos.x<=START.x { return false; }
    for _ in 0..24 { g.move_player(map,1.0,0.0,false,0.02); }
    if g.velocity.x<3.6 || g.gait<0.5 { return false; }
    for _ in 0..30 { g.move_player(map,0.0,0.0,false,0.02); }
    if g.velocity.x.abs()>0.001 || g.gait>0.02 { return false; }
    for _ in 0..160 { g.move_player(map,-1.0,0.0,true,0.02); }
    if g.pos.x<2.18 || g.pos.x>2.32 || !clear(map,g.pos,false) || g.velocity.x!=0.0 {
        return false;
    }

    g.pos=PISTOL;
    g.objective();
    g.attack(map);
    if g.tool!=Tool::Tongue || g.tongue!=0.0 || g.ammo!=START_AMMO { return false; }
    g.tick_equip(SWAP_OUT+0.02);
    g.attack(map);
    if g.tool!=Tool::Resonator || g.pulse!=0.0 || g.ammo!=START_AMMO { return false; }
    g.tick_equip(SWAP_TIME);
    g.attack(map);
    if g.pulse<=0.0 || g.ammo!=START_AMMO-1 { return false; }
    g.equip(Tool::Tongue);
    g.tick_equip(SWAP_TIME);
    g.tool==Tool::Tongue
}
fn check_supplies(map:&Map)->bool {
    let mut g=Game::new();
    for ant in &mut g.ants[1..] { ant.hp=0; }
    g.pos=VEST;
    g.objective();
    g.objective();
    if g.armor!=50 || !g.collected[4] { return false; }

    g.pos=point(12.5,9.5);
    g.ants[0]=Ant::new(point(12.5,10.2),false);
    for _ in 0..34 { g.tick_ant(map,0.02); }
    if g.armor!=43 || g.hp!=92 { return false; }

    g.pos=MEDKIT;
    g.objective();
    g.objective();
    if g.hp!=100 || !g.collected[5] || g.items()!=2 { return false; }

    g.pos=point(12.5,9.5);
    g.angle=FRAC_PI_2;
    g.ants[0]=Ant::new(point(12.5,10.2),false);
    g.attack(map);
    if g.blood.is_empty() || g.blood.iter().any(|drop|drop.landed) { return false; }
    g.tongue=0.0;
    g.attack(map);
    g.tongue=0.0;
    g.attack(map);
    g.tongue=0.0;
    g.attack(map);
    if g.ants[0].hp!=0 || !g.blood.iter().any(|drop|drop.landed) { return false; }
    for _ in 0..50 { g.tick_ant(map,0.02); }
    g.blood.iter().all(|drop|drop.landed) && g.ants[0].fall>=0.60
}
fn nursery_trial(map:&Map)->Result<Game,String> {
    let trial=|player:Point| {
        let mut g=Game::new();
        for ant in &mut g.ants { ant.hp=0; }
        g.ants[6]=Ant::spitter(point(17.5,9.5));
        g.pos=player;
        g.view_floor=map.floor(player);
        g
    };
    let mut preview=None;
    for position in [point(17.5,12.5),point(19.5,9.5)] {
        let mut g=trial(position);
        g.tick_ant(map,0.02);
        if g.ants[6].spit_target!=Some(position) || g.ant_sound!=Some(Sound::Ant(AntSound::SpitWindup,true))
            || !g.acid.is_empty() || g.hp!=PLAYER_HP {
            return Err("The spitter fails to warn before firing".into());
        }
        let mut dodged=g.clone();
        dodged.pos=if position.y>10.0 {point(18.5,12.5)} else {point(19.5,10.5)};
        for _ in 0..91 { g.tick_ant(map,0.02); dodged.tick_ant(map,0.02); }
        if g.hp!=PLAYER_HP-ACID_DAMAGE || dodged.hp!=PLAYER_HP {
            return Err(format!("The acid attack fails hit or dodge verification from {position:?}"));
        }
        let mut visible_shot=trial(position);
        let target=visible_shot.ants[6].pos;
        visible_shot.angle=(target.y-position.y).atan2(target.x-position.x);
        for _ in 0..50 {
            visible_shot.tick_ant(map,0.02);
            if !visible_shot.acid.is_empty() { break; }
        }
        let release=visible_shot.acid.first().ok_or("Projectile never enters the view")?;
        let (sin,cos)=visible_shot.ants[6].heading.sin_cos();
        let expected=point(target.x+cos*MOUTH_FORWARD-sin*MOUTH_OFFSET,
            target.y+sin*MOUTH_FORWARD+cos*MOUTH_OFFSET);
        if distance(release.pos,expected)>0.001 || (release.height-map.floor(target)-MOUTH_HEIGHT).abs()>0.001 {
            return Err("Projectile does not start between the mandibles".into());
        }
        preview=Some(visible_shot);
    }
    let mut blocked=trial(point(12.5,9.5));
    blocked.acid.push(Acid::new(map,point(17.5,9.5),blocked.pos));
    for _ in 0..15 { blocked.tick_ant(map,0.02); }
    if !blocked.acid.iter().any(|drop|drop.splash && drop.pos.x>=17.0) || blocked.hp!=PLAYER_HP {
        return Err("The nursery pillar fails to block an acid projectile".into());
    }
    let mut guard=trial(point(17.5,11.8));
    guard.angle=-FRAC_PI_2;
    guard.tick_ant(map,0.02);
    guard.owned=true;
    guard.ammo=1;
    guard.tool=Tool::Resonator;
    guard.attack(map);
    if guard.ants[6].hp!=GUARD_HP-PULSE_DAMAGE || guard.ants[6].spit_target.is_none() {
        return Err("A normal pulse incorrectly interrupts a guard's attack".into());
    }
    guard.tick_ant(map,0.26);
    guard.tool=Tool::Tongue;
    guard.attack(map);
    if guard.ants[6].hp!=GUARD_HP-PULSE_DAMAGE-TONGUE_DAMAGE || guard.ants[6].spit_target.is_some() {
        return Err("The tongue fails to cancel a guard's attack".into());
    }
    let mut flank=trial(point(17.5,9.5));
    flank.ants[6].hp=0;
    flank.ants[5]=Ant::new(point(12.5,9.5),false);
    flank.ants[5].alerted=true;
    flank.ants[5].last_seen=Some(flank.pos);
    for _ in 0..340 { flank.tick_ant(map,0.02); }
    if flank.ants[5].pos.x<16.0 || !clear(map,flank.ants[5].pos,false) {
        return Err(format!("The nursery worker fails to navigate around the pillar: {:?}",flank.ants[5].pos));
    }
    println!("Verified spitter cues, projectile impacts, dodges from both approaches, pillar cover, tongue cancellation and worker flanking");
    preview.ok_or_else(||"Missing nursery preview".to_string())
}

fn check_combat(map:&Map)->bool {
    let mut g=Game::new();
    for ant in &mut g.ants[1..] { ant.hp=0; }
    g.ants[0].pos=point(12.5,10.2);
    g.pos=point(12.5,7.9);
    g.angle=-FRAC_PI_2;
    g.attack(map);
    if g.ants[0].hp!=WORKER_HP { return false; }
    g.tongue=0.0;
    g.angle=FRAC_PI_2;
    g.attack(map);
    if g.ants[0].hp!=WORKER_HP-TONGUE_DAMAGE { return false; }
    g.tongue=0.0;
    g.attack(map);
    if g.ants[0].hp!=WORKER_HP-2*TONGUE_DAMAGE { return false; }
    g.tongue=0.0;
    g.attack(map);
    if g.ants[0].hp!=WORKER_HP-3*TONGUE_DAMAGE { return false; }
    g.tongue=0.0;
    g.attack(map);
    if g.ants[0].hp!=0 { return false; }
    for _ in 0..44 { g.tick_ant(map,0.02); }
    if g.ants[0].fall<0.60 { return false; }
    g.ants[0]=Ant::new(point(12.5,10.2),false);
    g.pos=point(13.5,9.5);
    g.ants[0].pos=point(16.0,9.5);
    g.angle=0.0;
    g.tongue=0.0;
    g.attack(map);
    if g.ants[0].hp!=WORKER_HP { return false; }
    g.pos=point(12.5,9.5);
    g.ants[0].pos=point(12.5,10.2);
    g.ants[0].recovery=0.0;
    g.tick_ant(map,0.01);
    if g.ants[0].windup<=0.0 { return false; }
    for _ in 0..34 { g.tick_ant(map,0.02); }
    if g.hp!=PLAYER_HP-WORKER_BITE { return false; }
    let mut pressure=Game::new();
    for ant in &mut pressure.ants[1..] { ant.hp=0; }
    pressure.pos=point(12.5,9.5);
    pressure.angle=FRAC_PI_2;
    pressure.ants[0]=Ant::new(point(12.5,10.2),false);
    pressure.owned=true;
    pressure.ammo=3;
    pressure.tool=Tool::Resonator;
    pressure.tick_ant(map,0.01);
    pressure.attack(map);
    for _ in 0..37 { pressure.tick_ant(map,0.02); }
    pressure.attack(map);
    if pressure.ammo!=2 || pressure.ants[0].hp!=WORKER_HP-PULSE_DAMAGE { return false; }
    pressure.tick_ant(map,0.01);
    pressure.attack(map);
    if pressure.ants[0].hp!=WORKER_HP-2*PULSE_DAMAGE || pressure.hp!=PLAYER_HP-WORKER_BITE {
        return false;
    }
    let mut dodge=Game::new();
    for ant in &mut dodge.ants[1..] { ant.hp=0; }
    dodge.pos=point(12.0,12.0);
    dodge.ants[0]=Ant::new(point(12.0,13.4),false);
    dodge.tick_ant(map,0.01);
    dodge.pos=point(11.0,12.0);
    for _ in 0..34 { dodge.tick_ant(map,0.02); }
    if dodge.hp!=PLAYER_HP || dodge.ants[0].recovery<=0.0 { return false; }
    g.pos=PISTOL;
    g.objective();
    if !g.owned || g.tool!=Tool::Tongue || g.ammo!=START_AMMO || g.swap<=0.0 { return false; }
    g.tick_equip(SWAP_TIME+0.01);
    if g.tool!=Tool::Resonator { return false; }
    g.pos=point(12.5,7.9);
    g.ants[0]=Ant::new(point(12.5,10.2),false);
    g.angle=FRAC_PI_2;
    g.attack(map);
    if g.ammo!=START_AMMO-1 || g.ants[0].hp!=WORKER_HP-PULSE_DAMAGE
        || g.ant_sound!=Some(Sound::Ant(AntSound::Hurt,false)) { return false; }
    g.pulse=0.0;
    g.pulse_cd=0.0;
    g.attack(map);
    if g.ammo!=START_AMMO-2 || g.ants[0].hp!=WORKER_HP-2*PULSE_DAMAGE { return false; }
    g.pulse=0.0;
    g.pulse_cd=0.0;
    g.attack(map);
    if g.ammo!=START_AMMO-3 || g.ants[0].hp!=0
        || g.ant_sound!=Some(Sound::Ant(AntSound::Death,false)) { return false; }
    g.pos=CELL;
    g.objective();
    g.objective();
    if g.ammo!=START_AMMO-3+CELL_AMMO { return false; }
    g.pos=point(12.5,9.5);
    g.ants[0]=Ant::new(point(12.5,10.2),true);
    for shot in 1..=GUARD_HP.div_ceil(PULSE_DAMAGE) {
        let expected=GUARD_HP.saturating_sub(shot*PULSE_DAMAGE);
        g.pulse=0.0;
        g.pulse_cd=0.0;
        g.attack(map);
        if g.ants[0].hp!=expected { return false; }
    }
    g.ants[0]=Ant::new(point(12.5,10.2),true);
    g.hp=PLAYER_HP;
    for _ in 0..44 { g.tick_ant(map,0.02); }
    g.hp==PLAYER_HP-GUARD_BITE
}
fn check_riveter_grip_poses(buffer:&mut [u32])->Result<(),String> {
    let mut g=Game::new();
    let mut top=[HUD;4];
    let mut tips=[0i32;4];
    for (i,sample) in [0.0,0.22,0.35,0.48].into_iter().enumerate() {
        buffer.fill(0);
        g.rivet_reload=foundry::LOAD_TIME*(1.0-sample);
        render_riveter(buffer,&g,1,0.0);
        let last=buffer[(HUD as usize-1)*WIDTH..HUD as usize*WIDTH]
            .iter().filter(|pixel| **pixel!=0).count();
        if last<44 { return Err(format!("Riveter loses its cuffs in pose {}",i+1)); }
        for y in 32..HUD {
            let row=&buffer[y as usize*WIDTH..(y as usize+1)*WIDTH];
            if row.iter().any(|pixel| *pixel!=0) {
                top[i]=y;
                let visible=&buffer[(y+6) as usize*WIDTH..(y+7) as usize*WIDTH];
                let first=visible.iter().position(|pixel|*pixel!=0).unwrap_or(0);
                let last=visible.iter().rposition(|pixel|*pixel!=0).unwrap_or(0);
                tips[i]=((first+last)/2) as i32;
                break;
            }
        }
    }
    if top[0]-top[1]<35 || top[1]-top[2]<25 || (top[3]-top[2]).abs()>25
        || tips[0]-tips[1]<65 || tips[1]-tips[2]<65 || (tips[3]-tips[2]).abs()>45
        || RIVETER_PUMP_FORWARD==RIVETER_PUMP_BACK {
        return Err(format!("Riveter must rise into the near-left view before pumping: {top:?}, {tips:?}"));
    }
    println!("Verified the near-left lift and pump positions with continuous cuff coverage: {top:?}, {tips:?}");
    Ok(())
}

fn check_pistol_cuff()->Result<(),String> {
    let mut buffer=vec![0;WIDTH*HEIGHT];
    for (kick,rise,lean) in [(0.0,0.0,0.0),(24.0,-5.4,-1.0),(24.0,5.4,1.0),(14.0,3.0,0.0)] {
        buffer.fill(0);
        let y=HUD-131+(rise-kick) as i32;
        right_paw(&mut buffer,WIDTH as i32/2-36,y,lean*0.035+kick*0.004,
            if kick>0.0 {0.0} else {1.0},(kick-rise).max(0.0)+11.0,1);
        let last=buffer[(HUD as usize-1)*WIDTH..HUD as usize*WIDTH]
            .iter().filter(|pixel| **pixel!=0).count();
        if last<14 { return Err(format!("Resonator cuff loses coverage at recoil {kick}: {last} pixels")); }
    }
    check_riveter_grip_poses(&mut buffer)?;
    println!("Resonator sleeve touches the HUD during idle and peak recoil");
    Ok(())
}

fn preview(map:&Map,cozy:bool,equipped:bool,file:&str,position:Point,angle:f32)->std::io::Result<()> {
    let mut g=Game::new();
    if equipped {
        g.pos=PISTOL;
        g.objective();
        g.tick_equip(SWAP_TIME+0.01);
    }
    g.pos=position;
    g.view_floor=map.floor(position);
    g.angle=angle;
    g.ants[0].heading=-1.05;
    let mut frame=vec![0;WIDTH*HEIGHT];
    render(map,&g,&mut frame,false,cozy);
    write_preview(file,frame)
}
fn write_preview(file:&str,frame:Vec<u32>)->std::io::Result<()> {
    use std::io::Write;
    let mut out=std::io::BufWriter::new(std::fs::File::create(file)?);
    let bytes=(WIDTH*HEIGHT*4) as u32;
    out.write_all(b"BM")?;
    for n in [54+bytes,0,54,40,WIDTH as u32,(-(HEIGHT as i32)) as u32,0x0020_0001,0,bytes,0,0,0,0] {
        out.write_all(&n.to_le_bytes())?;
    }
    for pixel in frame { out.write_all(&pixel.to_le_bytes())?; }
    out.flush()
}
fn record(map:&Map)->std::io::Result<()> {
    use std::io::{BufWriter,Error,Write};
    use std::process::{Command,Stdio};
    const FRAMES:usize=318;
    let nonce=std::process::id();
    let video=std::env::temp_dir().join(format!("aardvark-arena-{nonce}.mp4"));
    let wav=std::env::temp_dir().join(format!("aardvark-arena-{nonce}.wav"));
    let result=(||->std::io::Result<()> {
        let mut ffmpeg=Command::new("ffmpeg").args([
            "-hide_banner","-loglevel","error","-y","-f","rawvideo","-pixel_format","bgr0",
            "-video_size",&format!("{WIDTH}x{HEIGHT}"),"-framerate","30","-i","pipe:0",
            "-c:v","libx264","-preset","fast","-crf","20","-pix_fmt","yuv420p"
        ]).arg(&video).stdin(Stdio::piped()).spawn()?;
        let mut writer=BufWriter::new(ffmpeg.stdin.take().ok_or_else(|| Error::other("Missing video input"))?);
        let mut g=Game::new();
        g.owned=true;
        g.ammo=START_AMMO;
        g.pos=point(12.4,7.05);
        g.view_floor=map.floor(g.pos);
        g.angle=FRAC_PI_2-0.18;
        let mut frame=vec![0;WIDTH*HEIGHT];
        let mut bytes=vec![0;WIDTH*HEIGHT*4];
        let mut track=vec![0i16;FRAMES*audio::RATE/30];
        let mut backed_off=false;
        let mut saw_windup=false;
        let mut saw_lunge=false;
        let mut fired=0;
        let mut last_pos=g.pos;
        let simulation=(||->std::io::Result<()> {
            for i in 0..FRAMES {
                if i<25 { g.angle+=0.18/25.0; }
                if (27..61).contains(&i) { walk(map,&mut g.pos,0.0,0.056,g.core); }
                if (32..170).contains(&i) && g.ants[0].hp>0 {
                    let p=g.ants[0].pos;
                    let desired=(p.y-g.pos.y).atan2(p.x-g.pos.x);
                    let difference=(desired-g.angle+std::f32::consts::PI)
                        .rem_euclid(std::f32::consts::TAU)-std::f32::consts::PI;
                    g.angle+=difference.clamp(-0.09,0.09);
                }
                if i>=61 && !backed_off && (g.ants[0].windup>0.0 || g.ants[0].charge>0.0) {
                    let p=g.ants[0].pos;
                    if distance(p,g.pos)<2.78 {
                        let a=(g.pos.y-p.y).atan2(g.pos.x-p.x);
                        walk(map,&mut g.pos,a.cos()*0.095,a.sin()*0.095,g.core);
                    }
                    if g.ants[0].charge>0.0 { backed_off=true; }
                }
                if i==112 { g.equip(Tool::Resonator); }
                if i>=133 && fired<usize::from(WORKER_HP.div_ceil(PULSE_DAMAGE)) && g.swap<=0.0 {
                    let target=g.ants[0].pos;
                    g.angle=(target.y-g.pos.y).atan2(target.x-g.pos.x);
                    let before=g.ammo;
                    g.attack(map);
                    if g.ammo<before { fired+=1; }
                }
                if i>=211 && g.ants[0].hp==0 { g.equip(Tool::Tongue); }
                if (207..281).contains(&i) {
                    if i<242 { walk(map,&mut g.pos,0.0,0.049,g.core); }
                    g.angle-=0.011;
                }
                g.update_gait(last_pos,1.0/30.0);
                last_pos=g.pos;
                g.tick_ant(map,1.0/30.0);
                saw_windup|=g.ants[0].windup>0.0;
                saw_lunge|=g.ants[0].charge>0.0;
                let start=i*audio::RATE/30;
                audio::mix(&mut track[start..],g.sound.take().into_iter().chain(g.ant_sound.take()));
                render(map,&g,&mut frame,false,true);
                for (dst,pixel) in bytes.chunks_exact_mut(4).zip(&frame) {
                    dst.copy_from_slice(&pixel.to_le_bytes());
                }
                writer.write_all(&bytes)?;
            }
            writer.flush()
        })();
        drop(writer);
        let status=ffmpeg.wait()?;
        simulation?;
        if !status.success() || !saw_windup || !saw_lunge || fired<usize::from(WORKER_HP.div_ceil(PULSE_DAMAGE)) || g.ants[0].hp!=0 || g.hp==0 {
            return Err(Error::other(format!("Arena capture incomplete. windup={saw_windup} lunge={saw_lunge} fired={fired} ant={} hp={}",g.ants[0].hp,g.hp)));
        }
        audio::mix_music(&mut track,music::Track::Burrow);
        std::fs::write(&wav,audio::wave(&track))?;
        let status=Command::new("ffmpeg").args(["-hide_banner","-loglevel","error","-y","-i"]).arg(&video)
            .arg("-i").arg(&wav).args(["-c:v","copy","-c:a","aac","-b:a","96k","-movflags","+faststart",
                "AmberRun-Painted-Gameplay.mp4"]).status()?;
        if !status.success() { return Err(Error::other("Could not export arena video")); }
        Ok(())
    })();
    let _=std::fs::remove_file(video);
    let _=std::fs::remove_file(wav);
    result
}
fn play(start:Option<Chapter>)->Result<(),String> {
    use checkpoint::Checkpoint;
    use menu::{Pause,Start};
    use settings::{Action,Settings};
    use simulation::{InputFrame,SimClock};
    let path=Checkpoint::path();
    let _profile=match path.as_ref().map_err(|error| std::io::Error::other(error.to_string()))
        .and_then(|file| profile_store::lock(file)) {
        Ok(lock)=>lock,
        Err(failure)=>{
            desktop_error::show_error(&failure);
            return Err(failure.to_string());
        }
    };
    win32::detach_console();
    update_notes::show_pending();
    let mut win=win32::Window::new()?;
    let mut frame=vec![0;WIDTH*HEIGHT];
    let mut direct=start.map(Start::Practice);
    let maps=Chapter::all().map(Chapter::layout).collect::<Vec<_>>();
    audio::select_music(music::Track::Burrow);
    audio::play(None,None);
    control_atlas();
    let config_path=Settings::path();
    let mut config=Settings::load(config_path.as_deref());
    audio::set_volumes(config.master,config.music);

    'menu: loop {
        let Some(start)=direct.take().or_else(||menu::main(&mut win,&mut frame,path.as_deref().ok(),&mut config,config_path.as_deref()))
            else {return Ok(());};
        let (mut g,campaign,mut save_error)=match start {
            Start::Continue(saved)=>(saved.resume(),true,false),
            Start::Campaign=>{
                let entry=Chapter::BURROW.begin(None);
                let failed=save_checkpoint(&path,&entry);
                (entry,true,failed)
            }
            Start::Practice(chapter)=>(chapter.begin(None),false,false),
        };
        let mut entry=g.clone();
        let mut next_entry=None;
        audio::select_music(g.chapter.score());
        let mut automap_open=false;
        let mut block_primary=true;
        let mut queued_wheel=0i32;
        let mut clock=SimClock::default();
        let mut pending=InputFrame::default();
        let mut last=Instant::now();
        let mut pacer=win32::FramePacer::new();
        while win.poll() {
            let now=Instant::now();
            let elapsed=now-last;
            let dt=elapsed.as_secs_f32().min(0.1);
            last=now;
            let restart=if win.pressed(27) {
                block_primary=true;
                queued_wheel=0;
                match menu::pause(&mut win,&mut frame,g.chapter,&mut config,config_path.as_deref()) {
                    Pause::Resume=>{
                        clock=SimClock::default();
                        pending=InputFrame::default();
                        last=Instant::now();
                        continue;
                    },
                    Pause::Restart=>true,
                    Pause::MainMenu=>continue 'menu,
                    Pause::Quit=>return Ok(()),
                }
            } else {win.pressed(config.key(Action::Restart))};
            if restart {
                g=entry.clone();
                queued_wheel=0;
                clock=SimClock::default();
                pending=InputFrame::default();
                next_entry=None;
                automap_open=false;
            }
            if g.finished {
                g.results_age=(g.results_age+dt).min(1.0);
                if win.pressed(13) {
                    if g.results_age<0.85 {
                        g.results_age=1.0;
                    } else if let Some(next)=next_entry.take() {
                        g=next;
                        entry=g.clone();
                        audio::select_music(g.chapter.score());
                        automap_open=false;
                    } else {
                        continue 'menu;
                    }
                }
            }
            let map=&maps[g.chapter.index()];
            if win.pressed(config.key(Action::Map)) { automap_open=!automap_open; }
            if win.pressed(config.key(Action::Music)) { audio::toggle_music(); }
            let primary=win.held(1);
            let fire_pressed=!block_primary && win.primary_click_in_frame().is_some();
            let fire_held=!block_primary && primary;
            if !primary { block_primary=false; }
            let active=!g.finished && g.hp>0 && win.focused();
            let mouse=win.aim(active);
            if active {
                let axis=|a,b| i32::from(win.held(config.key(a))) as f32-i32::from(win.held(config.key(b))) as f32;
                pending.forward=axis(Action::Forward,Action::Backward);
                pending.strafe=axis(Action::Right,Action::Left);
                pending.turn=axis(Action::TurnRight,Action::TurnLeft);
                pending.sprint=win.held(config.key(Action::Sprint));
                pending.mouse_turn+=mouse as f32*0.0024;
                pending.fire_press|=fire_pressed;
                pending.fire_hold=fire_held;
                pending.interact|=win.pressed(config.key(Action::Interact));
                queued_wheel=(queued_wheel-win.wheel_steps()).clamp(-12,12);
                let direct_tool=[Tool::Tongue,Tool::Resonator,Tool::Riveter].into_iter()
                    .zip([Action::Tongue,Action::Resonator,Action::Riveter]).find(|(_,action)|win.pressed(config.key(*action)));
                if let Some((tool,_))=direct_tool {
                    queued_wheel=0;
                    pending.equip=Some(tool);
                }
                for _ in 0..clock.advance(elapsed) {
                    if pending.equip.is_none() && g.swap<=0.0 && queued_wheel!=0 {
                        pending.equip=g.cycled_tool(std::mem::take(&mut queued_wheel));
                    }
                    g.step_player(map,pending.take_tick());
                    audio::play(g.sound.take(),g.ant_sound.take());
                    if g.finished {
                        next_entry=g.chapter.next().map(|chapter|chapter.begin(Some(&g)));
                        if campaign {
                            if let Some(next)=&next_entry {save_error=save_checkpoint(&path,next);}
                        }
                        break;
                    }
                    if g.hp==0 {break;}
                }
            } else {
                clock=SimClock::default();
                pending=InputFrame::default();
                if !win.focused() {queued_wheel=0;}
            }
            if g.hp==0 { g.death_age=(g.death_age+dt).min(1.0); }
            render(&g.level(map),&g,&mut frame,automap_open,true);
            if save_error && (g.finished || g.time<4.0) {
                ui_rect(&mut frame,1,332,26,392,30,0x42241b);
                ui_center(&mut frame,1,WIDTH as i32/2,36,"CHECKPOINT COULD NOT BE SAVED",2,0xffad81);
            } else if campaign && g.finished && next_entry.is_some() {
                ui_rect(&mut frame,1,332,26,392,30,0x263630);
                ui_center(&mut frame,1,WIDTH as i32/2,36,"NEXT MAP CHECKPOINT SAVED",2,0xabe1bf);
            }
            win.present(&frame,WIDTH,HEIGHT);
            pacer.wait();
        }
        return Ok(());
    }
}
fn save_checkpoint(path:&std::io::Result<std::path::PathBuf>,entry:&Game)->bool {
    let saved=match path {
        Ok(path)=>checkpoint::Checkpoint::from_entry(entry).write(path),
        Err(error)=>Err(std::io::Error::other(error.to_string())),
    };
    if let Err(error)=saved {
        eprintln!("Checkpoint: {error}");
        return true;
    }
    false
}
fn main()->Result<(),String> {
    let map=map();
    match std::env::args().nth(1).as_deref() {
        Some("--check-save") => {
            if std::env::var_os("AARDVARKLAND_SAVE_DIR").is_none() {
                return Err("Set AARDVARKLAND_SAVE_DIR to an isolated test directory".into());
            }
            checkpoint::check()?;
            full_run::check_campaign_saves()?;
        }
        Some("--preview-sounds") => menu::preview_sounds()?,
        Some("--preview-keybinds") => menu::preview_keybinds()?,
        Some("--preview-menu") => menu::preview(checkpoint::Checkpoint::path().as_deref().ok())?,
        Some("--probe-checkpoint") => {
            let path=checkpoint::Checkpoint::path().map_err(|error|error.to_string())?;
            let saved=checkpoint::Checkpoint::load(&path).map_err(|e|e.to_string())?.ok_or("No checkpoint")?;
            println!("{:?}",checkpoint::Checkpoint::from_entry(&saved.resume()));
        }
        Some("--check") => {
            let out=route(&map,START,AMBER,false).len();
            let back=route(&map,AMBER,START,true).len();
            println!("Outbound: {out} tiles; shortcut: {back} tiles");
            if out<=back || back==0 || clear(&map,point(10.5,18.5),false) || !clear(&map,point(10.5,18.5),true) {
                return Err("Route or gate check failed".into());
            }
            if !check_motion(&map) { return Err("Motion or weapon switch failed".into()); }
            println!("Acceleration, braking, wall stopping and weapon swap verified");
        }
        Some("--check-secrets") => { check_doors(&map)?; check_lift(&map)?; full_run::check_main_route(&map)?; }
        Some("--check-feedback") => check_feedback()?,
        Some("--check-audio") => {
            audio::check_device().map_err(|error| error.to_string())?;
            println!("The default Windows audio device returned a submitted buffer.");
        }
        Some("--check-window") => {
            let g=Game::new();
            let mut frame=vec![0;WIDTH*HEIGHT];
            render(&map,&g,&mut frame,false,true);
            win32::check_window(&frame)?;
            println!("A hidden Windows window presented the 1056 × 594 frame without grabbing input.");
        }
        Some("--check-cover") => check_cover()?,
        Some("--check-assets") => check_layout(&map)?,
        Some("--check-run") => {
            if !check_run(&map) { return Err("Core run failed".into()); }
            println!("Core collected; returned through shortcut");
        }
        Some("--check-combat") => {
            if !check_supplies(&map) { return Err("Armor, medkit or blood check failed".into()); }
            if !check_combat(&map) { return Err("Combat check failed".into()); }
            println!("Combat, armor damage, medkit, blood particles and persistent corpses verified");
        }
        Some("--preview") => preview(&map,false,false,"AmberRun-Rust.bmp",point(12.5,7.7),FRAC_PI_2).map_err(|e|e.to_string())?,
        Some("--check-nursery") => { nursery_trial(&map)?; }
        Some("--preview-nursery") => {
            let g=nursery_trial(&map)?;
            let mut frame=vec![0;WIDTH*HEIGHT];
            render(&map,&g,&mut frame,false,true);
            write_preview("AmberRun-Spitter.bmp",frame).map_err(|e|e.to_string())?;
        }
        Some("--preview-tab") => {
            let history=full_run::playthrough(&map)?;
            let g=&history[62*30];
            let mut frame=vec![0;WIDTH*HEIGHT];
            render(&g.level(&map),g,&mut frame,true,true);
            write_preview("AmberRun-Automap.bmp",frame).map_err(|e|e.to_string())?;
        }
        Some("--preview-cozy") => preview(&map,true,false,"AmberRun-Cozy.bmp",point(12.5,7.7),FRAC_PI_2).map_err(|e|e.to_string())?,
        Some("--preview-dark") => preview(&map,true,true,"AmberRun-Dark.bmp",point(12.5,8.48),1.90).map_err(|e|e.to_string())?,
        Some("--preview-enemy") => preview(&map,true,true,"AmberRun-Dark-Enemies.bmp",point(11.9,8.82),2.02).map_err(|e|e.to_string())?,
        Some("--preview-light") => preview(&map,false,true,"AmberRun-Light.bmp",point(12.5,8.48),1.90).map_err(|e|e.to_string())?,
        Some("--preview-map") => preview(&map,true,true,"AmberRun-Painted.bmp",point(12.5,7.7),FRAC_PI_2).map_err(|e|e.to_string())?,
        Some("--preview-armor") => preview(&map,true,false,"AmberRun-Breastplate.bmp",START,-2.05).map_err(|e|e.to_string())?,
        Some("--preview-workshop") => preview(&map,true,false,"AmberRun-Workshop.bmp",START,-1.08).map_err(|e|e.to_string())?,
        Some("--preview-vault") => preview(&map,true,true,"AmberRun-Vault.bmp",point(24.4,8.0),-0.65).map_err(|e|e.to_string())?,
        Some("--record-weapons") => full_run::record_weapons()?,
        Some("--check-fps") => full_run::check_fps()?,
        Some("--record-arena") => record(&map).map_err(|e|e.to_string())?,
        Some("--check-clear") => { full_run::playthrough(&map)?; }
        Some("--record") => full_run::record(&map,false)?,
        Some("--record-discord") => full_run::record(&map,true)?,
        Some("--record-clear-60") => full_run::record_clear_60(&map)?,
        Some("--preview-music") => std::fs::write("AmberRun-Burrow-Breakbeat.wav",audio::wave(music::samples(music::Track::Burrow)))
            .map_err(|error| error.to_string())?,
        Some("--check-foundry") => { weapon_animation::check()?; check_pistol_cuff()?; foundry::check()?; }
        Some("--check-foundry-arena") => full_run::check_foundry_arena()?,
        Some("--record-foundry-arena") => full_run::record_foundry_arena()?,
        Some("--check-descent") => full_run::check_descent()?,
        Some("--check-bodies") => full_run::check_bodies()?,
        Some("--check-roots") => full_run::check_roots()?,
        Some("--check-relay") => full_run::check_relay()?,
        Some("--record-relay-remains") => full_run::record_relay_remains()?,
        Some("--capture-store") => full_run::capture_store()?,
        Some("--record-relay") => full_run::record_relay()?,
        Some("--record-roots") => full_run::record_roots()?,
        Some("--record-descent") => full_run::record_descent()?,
        Some("--preview-weapon-poses") => {
            let (level,pistol,riveter,_)=foundry::check()?;
            for (name,mut g,duration,samples) in [
                ("Resonator",pistol,weapon_animation::PULSE_TIME,&[0.0,0.23,0.50][..]),
                ("Riveter",riveter,foundry::LOAD_TIME,&[0.0,0.22,0.35,0.48][..]),
            ] {
                for (i,&sample) in samples.iter().enumerate() {
                    let remaining=duration*(1.0-sample);
                    if g.tool==Tool::Riveter { g.rivet_reload=remaining; } else { g.pulse=remaining; }
                    let mut frame=vec![0;WIDTH*HEIGHT];
                    render(&level,&g,&mut frame,false,true);
                    write_preview(&format!("{name}-Pose-{}.bmp",i+1),frame).map_err(|e|e.to_string())?;
                }
            }
        }
        Some("--preview-foundry") => {
            let (level,pistol,riveter,reload)=foundry::check()?;
            let mut pickup=foundry::begin(None);
            pickup.pos=point(8.5,15.5);
            pickup.angle=-FRAC_PI_2;
            pickup.view_floor=level.floor(pickup.pos);
            let mut ground=vec![0;WIDTH*HEIGHT];
            render(&level,&pickup,&mut ground,false,true);
            write_preview("AmberRun-Foundry-Pickup.bmp",ground).map_err(|e|e.to_string())?;

            for (file,g) in [("AmberRun-Foundry-Pistol.bmp",pistol),
                ("AmberRun-Foundry-Riveter.bmp",riveter),("AmberRun-Foundry-Reload.bmp",reload)] {
                let mut frame=vec![0;WIDTH*HEIGHT];
                render(&level,&g,&mut frame,false,true);
                write_preview(file,frame).map_err(|e|e.to_string())?;
            }
            let mut lever=foundry::begin(None);
            lever.pos=point(24.72,17.5);
            lever.view_floor=level.floor(lever.pos);
            for (file,door) in [("AmberRun-Lever-Idle.bmp",0.0),("AmberRun-Lever-Open.bmp",OPEN_TIME)] {
                lever.door=door;
                let mut frame=vec![0;WIDTH*HEIGHT];
                render(&lever.level(&level),&lever,&mut frame,false,true);
                write_preview(file,frame).map_err(|e|e.to_string())?;
            }
        }
        Some("--foundry") => play(Some(Chapter::FOUNDRY))?,
        Some("--roots") => play(Some(Chapter::ROOTS))?,
        Some("--relay") => play(Some(Chapter::RELAY))?,
        _ => play(None)?,
    }
    Ok(())
}

#[cfg(test)]
mod tool_wheel_tests {
    use super::*;

    #[test]
    fn wheel_wraps_both_directions_and_skips_locked_gear() {
        let mut game=Game::new();
        assert!(game.cycled_tool(1).is_none());
        game.riveter=true;
        assert!(game.cycled_tool(1)==Some(Tool::Riveter));
        game.tool=Tool::Riveter;
        game.owned=true;
        assert!(game.cycled_tool(-1)==Some(Tool::Resonator));
        game.tool=Tool::Resonator;
        assert!(game.cycled_tool(2)==Some(Tool::Tongue));
    }
}
