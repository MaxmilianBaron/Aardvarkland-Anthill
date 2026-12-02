use super::*;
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
        self.tick_ant(level,dt);
        if self.hp>0 {self.objective();}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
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
