use super::{automap, audio::Sound, burrow, combat::Tool, world::Map, Chapter, Game, OPEN_TIME};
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
        if self.finished || self.loadout.hp==0 {return;}
        if self.is_resting() {
            self.step_rest(input.interact);
            return;
        }
        let level=self.level(base);
        self.angle=(self.angle+input.mouse_turn+input.turn*STEP*2.0)
            .rem_euclid(std::f32::consts::TAU);
        self.move_player(&level,input.forward,input.strafe,input.sprint,STEP);
        self.dismiss_survey_exit_if_out_of_range(&level);
        if input.interact && self.sit_by_hearth(&level) {return;}
        if let Some(tool)=input.equip {self.equip(tool);}
        if input.interact {
            self.use_control(&level);
            if self.finished { return; }
        }
        if input.fire_press || input.fire_hold {self.attack(&level);}
        self.finish_step(&level,STEP);
        self.equip_loaded_weapon();
    }

    pub(super) fn finish_step(&mut self,level:&Map,dt:f32) {
        if self.finished { return; }
        self.tick_world(level,dt);
        if self.loadout.hp>0 {self.objective();}
    }

    pub(super) fn tick_world(&mut self,map:&Map,dt:f32) {
        let hp_before=self.loadout.hp;
        automap::survey(map,&mut self.survey,self.pos,self.angle,self.core);
        if self.loadout.hp>0 && !self.finished { self.time+=dt; }
        self.tick_combat_timers(dt);
        let standing=self.tick_movers(map,dt);
        // Move existing projectiles before enemies can launch new ones.
        self.tick_combat_effects(map,dt,standing);
        for (index,(motion,_)) in self.secret_progress.iter_mut().enumerate() {
            if *motion>0.0 {
                let step=if self.chapter==Chapter::BURROW && index==burrow::HEARTH_SECRET {
                    dt*OPEN_TIME/burrow::hearth::door::DURATION
                } else { dt };
                *motion=(*motion+step).min(OPEN_TIME);
            }
        }
        self.tick_enemies(map,dt);
        if self.loadout.hp<hp_before {
            self.player_sound=Some(Sound::Aardvark(self.loadout.hp==0));
        }
    }

    fn tick_movers(&mut self,map:&Map,dt:f32)->f32 {
        for phase in [&mut self.door,&mut self.armory_door,&mut self.cache_door] {
            if *phase>0.0 { *phase=(*phase+dt).min(OPEN_TIME); }
        }
        for phase in &mut self.spillway_gate {
            if *phase>0.0 { *phase=(*phase+dt).min(OPEN_TIME); }
        }
        for phase in &mut self.sector_gates {
            if *phase>0.0 { *phase=(*phase+dt).min(OPEN_TIME); }
        }
        if self.survey_markers==3 { self.survey_gate=(self.survey_gate+dt).min(OPEN_TIME); }
        if self.core { self.core_gate=(self.core_gate+dt).min(OPEN_TIME); }
        let aboard=self.on_lift();
        let centered=self.centered_on_lift();
        let occupied=self.occupies_lift();
        if self.lift.tick(dt,occupied,centered) { self.sound.get_or_insert(Sound::Mechanism); }
        let standing=if aboard {self.platform_height()} else {map.floor(self.pos)};
        self.view_floor+=(standing-self.view_floor)*(dt*12.0).min(1.0);
        standing
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{checkpoint::Checkpoint, combat::Acid, point, sectors};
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
        assert_eq!(slow.loadout.hp,fast.loadout.hp);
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

    #[test]
    fn accepting_the_exit_precedes_a_lethal_projectile_and_keeps_the_checkpoint_loadable() -> std::io::Result<()> {
        let chapter = Chapter::BURROW;
        let map = chapter.layout();
        let mut game = chapter.begin(None);
        game.pos = sectors::plan(chapter).exit.stand;
        game.angle = std::f32::consts::FRAC_PI_2;
        game.core = true;
        game.core_gate = OPEN_TIME;
        game.door = OPEN_TIME;
        game.sector_gates = [OPEN_TIME; 3];
        game.loadout.hp = 1;
        for ant in &mut game.ants { ant.hp = 0; }
        let from = point(game.pos.x - 0.1, game.pos.y);
        game.acid.push(Acid::new(&map, from, game.pos));

        let mut waiting = game.clone();
        waiting.step_player(&map, InputFrame::default());
        assert_eq!(waiting.loadout.hp, 0);

        game.step_player(&map, InputFrame { interact: true, fire_press: true, ..InputFrame::default() });
        assert!(game.finished);
        assert_eq!(game.loadout.hp, 1);
        assert_eq!(game.tongue, 0.0);
        assert!(!game.acid[0].splash);

        let next = game.next_chapter().unwrap().begin(Some(&game));
        let checkpoint = Checkpoint::after_exit(&game, Some(&next));
        let dir = std::env::temp_dir().join(format!("anthill-exit-{}", crate::file_store::nonce()));
        std::fs::create_dir(&dir)?;
        let path = dir.join("campaign-v1.txt");
        checkpoint.write(&path)?;
        let restored = Checkpoint::load(&path)?.and_then(Checkpoint::resume).unwrap();
        assert_eq!(restored.chapter, Chapter::FOUNDRY);
        assert_eq!(restored.loadout.hp, 1);
        std::fs::remove_dir_all(dir)
    }
}
