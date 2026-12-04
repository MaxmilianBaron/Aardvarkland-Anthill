use super::{automap, audio::Sound, combat::Tool, world::Map, Game, LIFT_ASCENT, OPEN_TIME};
use std::time::Duration;

pub(super) const TICK:Duration=Duration::from_nanos(16_666_667);
pub(super) const STEP:f32=1.0/60.0;

// A backlog is bounded on long stalls so rendering can resume promptly.
#[derive(Default)]
pub(super) struct SimClock {
    debt:Duration,
}

impl SimClock {
    pub fn advance(&mut self,elapsed:Duration)->usize {
        self.debt=(self.debt+elapsed.min(TICK*8)).min(TICK*8);
        let count=(self.debt.as_nanos()/TICK.as_nanos()) as u32;
        self.debt-=TICK*count;
        count as usize
    }
}

#[derive(Default)]
pub(super) struct InputFrame {
    pub forward:f32,
    pub strafe:f32,
    pub turn:f32,
    pub mouse_turn:f32,
    pub sprint:bool,
    pub equip:Option<Tool>,
    pub interact:bool,
    pub fire_press:bool,
    pub fire_hold:bool,
}

impl InputFrame {
    pub fn take_tick(&mut self)->Self {
        Self {
            forward:self.forward,strafe:self.strafe,turn:self.turn,sprint:self.sprint,fire_hold:self.fire_hold,
            mouse_turn:std::mem::take(&mut self.mouse_turn),equip:self.equip.take(),
            interact:std::mem::take(&mut self.interact),fire_press:std::mem::take(&mut self.fire_press),
        }
    }
}

impl Game {
    pub(super) fn step_player(&mut self,base:&Map,input:InputFrame) {
        if self.finished || self.hp==0 {return;}
        let level=self.level(base);
        self.angle=(self.angle+input.mouse_turn+input.turn*STEP*2.0)
            .rem_euclid(std::f32::consts::TAU);
        self.move_player(&level,input.forward,input.strafe,input.sprint,STEP);
        if let Some(tool)=input.equip {self.equip(tool);}
        if input.interact {self.use_control(&level);}
        if input.fire_press || input.fire_hold {self.attack(&level);}
        self.finish_step(&level,STEP);
    }

    pub(super) fn finish_step(&mut self,level:&Map,dt:f32) {
        self.tick_world(level,dt);
        if self.hp>0 {self.objective();}
    }

    pub(super) fn tick_world(&mut self,map:&Map,dt:f32) {
        let hp_before=self.hp;
        automap::survey(map,&mut self.survey,self.pos,self.angle,self.core);
        if self.hp>0 && !self.finished { self.time+=dt; }
        self.tick_combat_timers(dt);
        let standing=self.tick_movers(map,dt);
        // Move existing projectiles before enemies can launch new ones.
        self.tick_combat_effects(map,dt,standing);
        for (motion,_) in &mut self.secret_progress {
            if *motion>0.0 { *motion=(*motion+dt).min(OPEN_TIME); }
        }
        self.tick_enemies(map,dt);
        if self.hp<hp_before {
            self.ant_sound=Some(Sound::Aardvark(self.hp==0));
        }
    }

    fn tick_movers(&mut self,map:&Map,dt:f32)->f32 {
        for phase in [&mut self.door,&mut self.armory_door,&mut self.cache_door] {
            if *phase>0.0 { *phase=(*phase+dt).min(OPEN_TIME); }
        }
        for phase in &mut self.spillway_gate {
            if *phase>0.0 { *phase=(*phase+dt).min(OPEN_TIME); }
        }
        if self.survey_markers==3 { self.survey_gate=(self.survey_gate+dt).min(OPEN_TIME); }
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
        standing
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::maps::Chapter;
    #[test]
    fn twenty_hz_and_sixty_hz_drive_the_same_simulation() {
        let map=Chapter::BURROW.layout();
        let simulate=|frames,elapsed| {
            let mut clock=SimClock::default();
            let mut game=Game::new();
            for _ in 0..frames {
                for _ in 0..clock.advance(elapsed) {
                    game.step_player(&map,InputFrame{forward:1.0,..InputFrame::default()});
                }
            }
            game
        };
        let slow=simulate(20,TICK*3);
        let fast=simulate(60,TICK);
        assert_eq!(slow.pos,fast.pos);
        assert_eq!(slow.time,fast.time);
        assert_eq!(slow.hp,fast.hp);
        assert_eq!(SimClock::default().advance(Duration::from_secs(2)),8);
    }

    #[test]
    fn edge_actions_only_apply_on_the_first_catch_up_tick() {
        let mut input=InputFrame{mouse_turn:0.4,equip:Some(Tool::Resonator),interact:true,
            fire_press:true,fire_hold:true,..InputFrame::default()};
        let first=input.take_tick();
        assert!(first.interact && first.fire_press && first.fire_hold && first.equip.is_some());
        assert_eq!(first.mouse_turn,0.4);
        let next=input.take_tick();
        assert!(!next.interact && !next.fire_press && next.fire_hold && next.equip.is_none());
        assert_eq!(next.mouse_turn,0.0);
    }
}
