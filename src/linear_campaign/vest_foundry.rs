use super::{center, mission, Cell, Chapter, Facade, Feature, Game, Hit, Point, Sound};

pub(crate) const DURATION: f32 = 4.0;
const COOLING: f32 = 3.0;
const ARMOR: u8 = 50;
pub(crate) const REACH: f32 = 3.2;

pub(crate) fn furnace() -> Facade {
    *mission(Chapter::Foundry)
        .facades
        .iter()
        .find(|f| matches!(f.kind, Feature::Kiln))
        .expect("Foundry needs a casting furnace")
}

pub(crate) fn panel() -> Cell {
    furnace().wall
}

pub(crate) fn approach() -> Point {
    let (x, y) = panel();
    center((x + 3, y))
}

pub(crate) fn rack() -> Point {
    let (x, y) = panel();
    center((x + 1, y))
}

pub(crate) fn facing(game: &Game, hit: Hit) -> bool {
    game.chapter == Chapter::Foundry
        && !super::reference_fixtures()
        && hit.distance <= REACH
        && furnace()
            .coordinate(hit, game.angle.cos(), game.angle.sin())
            .is_some()
}

#[derive(Clone, Copy, Default, PartialEq)]
pub(crate) enum Job {
    #[default]
    AwaitingLiner,
    Loaded(f32),
    Heating(f32),
    Cooling(f32),
    OnRack {
        bonus: bool,
        since: f32,
    },
    Worn {
        bonus: bool,
        since: f32,
    },
}

impl Job {
    pub fn unpack(&mut self, now: f32) -> bool {
        if *self != Self::AwaitingLiner {
            return false;
        }
        *self = Self::Loaded(now);
        true
    }

    pub fn gauge(self, now: f32) -> Option<f32> {
        match self {
            Self::Heating(start) => Some(((now - start) / DURATION).clamp(0.0, 1.0)),
            Self::Cooling(start) => Some((1.0 - (now - start) / COOLING).clamp(0.0, 1.0)),
            _ => None,
        }
    }

    pub fn band(self) -> (f32, f32) {
        if matches!(self, Self::Cooling(_)) {
            (0.25, 0.43)
        } else {
            (0.52, 0.70)
        }
    }

    pub fn retry(&mut self, now: f32) -> bool {
        if matches!(*self, Self::OnRack{bonus:false,since} if now-since>=0.5) {
            *self = Self::Heating(now);
            return true;
        }
        false
    }

    pub fn tick(&mut self, now: f32) {
        if matches!(
            (*self, self.gauge(now)),
            (Self::Heating(_), Some(1.0)) | (Self::Cooling(_), Some(0.0))
        ) {
            *self = Self::OnRack {
                bonus: false,
                since: now,
            };
        }
    }

    pub fn hint(self, facing: bool, now: f32) -> Option<(&'static str, &'static str)> {
        use Job::*;
        match self {
            Loaded(at) if !facing && now - at < 3.0 => {
                Some(("PADDED LINER COLLECTED", "TAKE IT TO THE CASTING FURNACE"))
            }
            Worn { bonus: true, since } if now - since < 3.5 => {
                Some(("CAST VEST EQUIPPED", "BONUS REPAIR PLATE STOWED"))
            }
            Worn { since, .. } if now - since < 3.5 => Some(("CAST VEST EQUIPPED", "ARMOR FITTED")),
            _ if !facing => None,
            AwaitingLiner => Some(("CASTING FURNACE", "PICK UP THE LINER AT MOULD INTAKE")),
            Loaded(_) => Some(("CASTING FURNACE", "SPACE - CAST VEST INTO MOULD")),
            Heating(_) => Some(("HEAT TO THE MARK", "SPACE - RELEASE COOLANT")),
            Cooling(_) => Some(("COOL TO THE MARK", "SPACE - STOP COOLANT")),
            OnRack { bonus: true, .. } => {
                Some(("TEMPERED VEST + REPAIR PLATE", "SPACE - TAKE FROM RACK"))
            }
            OnRack { .. } => Some(("CAST VEST READY", "SPACE - TAKE FROM RACK")),
            Worn { .. } => Some(("CASTING FURNACE", "WORK ORDER COMPLETE")),
        }
    }
}

impl Game {
    pub(crate) fn work_at_furnace(&mut self) {
        use Job::*;
        let job = &mut self.map_progress.vest_job;
        match *job {
            Loaded(_) => {
                *job = Heating(self.time);
                self.sound = Some(Sound::Mechanism);
            }
            Heating(_) | Cooling(_) => {
                let (lo, hi) = job.band();
                let hit = (lo..=hi).contains(&job.gauge(self.time).unwrap());
                *job = if hit && matches!(*job, Heating(_)) {
                    Cooling(self.time)
                } else {
                    OnRack {
                        bonus: hit,
                        since: self.time,
                    }
                };
                self.sound = Some(Sound::Quench);
            }
            OnRack { bonus, since } if self.time - since >= 0.5 => {
                self.loadout.armor = self.loadout.armor.max(ARMOR);
                self.loadout.repair_plate |= bonus;
                *job = Worn {
                    bonus,
                    since: self.time,
                };
                self.pickup_flash = Some((0x3c7fce, 0.28));
                self.sound = Some(Sound::RivetRack);
            }
            _ => {}
        }
    }
}

pub(crate) fn check() -> Result<(), String> {
    use crate::{
        maps::PickupKind,
        simulation::{InputFrame, STEP},
    };
    for chapter in [Chapter::Burrow, Chapter::Foundry] {
        if chapter
            .definition()
            .pickups
            .iter()
            .any(|p| matches!(p.kind, PickupKind::Armor(_) | PickupKind::Vest(_)))
        {
            return Err(format!(
                "{} issues armor outside the foundry work order",
                chapter.title()
            ));
        }
    }
    let chapter = Chapter::Foundry;
    let map = chapter.layout();
    let liner = chapter
        .definition()
        .pickups
        .iter()
        .find(|p| matches!(p.kind, PickupKind::VestLiner))
        .ok_or("Missing liner at mould intake")?;
    let tick = |g: &mut Game, interact| {
        g.step_player(
            &map,
            InputFrame {
                interact,
                ..InputFrame::default()
            },
        )
    };
    let wait = |g: &mut Game, duration: f32| {
        for _ in 0..(duration / STEP).round() as u32 {
            tick(g, false);
        }
    };
    for (delay, should_quench, bonus, initial_armor) in [
        (0.25, true, false, 0),
        (2.4, true, true, 0),
        (3.4, true, false, 0),
        (4.4, false, false, 0),
        (2.4, true, true, 75),
    ] {
        let mut game = chapter.begin(None);
        game.loadout.armor = initial_armor;
        game.pos = approach();
        game.angle = std::f32::consts::PI;
        tick(&mut game, true);
        if game.map_progress.vest_job != Job::AwaitingLiner {
            return Err("The furnace ran without a liner".into());
        }
        game.pos = liner.pos;
        tick(&mut game, false);
        game.pos = approach();
        game.angle = 0.0;
        tick(&mut game, true);
        if !matches!(game.map_progress.vest_job, Job::Loaded(_)) {
            return Err("Work order started away from the furnace".into());
        }
        game.angle = std::f32::consts::PI;
        tick(&mut game, true);
        if !matches!(game.map_progress.vest_job, Job::Heating(_)) {
            return Err("Couldn't start a casting".into());
        }
        wait(&mut game, delay);
        if should_quench {
            tick(&mut game, true);
        }
        if bonus {
            if !matches!(game.map_progress.vest_job, Job::Cooling(_)) {
                return Err("The furnace skipped the coolant valve".into());
            }
            for delay in [0.2, 2.8, 3.5] {
                let mut failed = game.clone();
                wait(&mut failed, delay);
                if delay < COOLING {
                    tick(&mut failed, true);
                }
                if !matches!(
                    failed.map_progress.vest_job,
                    Job::OnRack { bonus: false, .. }
                ) {
                    return Err("An incomplete quench awarded a plate".into());
                }
            }
            wait(&mut game, 1.95);
            tick(&mut game, true);
        }
        if !matches!(game.map_progress.vest_job, Job::OnRack{bonus:received,..} if received == bonus)
            || game.loadout.armor != initial_armor
            || game.loadout.repair_plate
        {
            return Err(format!("Wrong rack or inventory state at {delay}s"));
        }
        wait(&mut game, 0.6);
        if !bonus {
            let mut retry = game.clone();
            retry.step_player(
                &map,
                InputFrame {
                    interact: true,
                    sprint: true,
                    ..Default::default()
                },
            );
            wait(&mut retry, 2.4);
            tick(&mut retry, true);
            wait(&mut retry, 1.95);
            tick(&mut retry, true);
            wait(&mut retry, 0.6);
            tick(&mut retry, true);
            if !retry.loadout.repair_plate {
                return Err("Reheating did not award a clean quench".into());
            }
        }
        tick(&mut game, true);
        if game.loadout.armor != initial_armor.max(ARMOR) || game.loadout.repair_plate != bonus {
            return Err("Incorrect armor or plate on collection".into());
        }
        game.loadout.armor = 21;
        game.loadout.absorb_hit(2);
        if game.loadout.armor != if bonus { 40 } else { 20 } || game.loadout.repair_plate {
            return Err("Repair plate did not apply exactly once at 20 armor".into());
        }
        game.loadout.armor = 21;
        tick(&mut game, true);
        game.loadout.absorb_hit(2);
        if game.loadout.armor != 20 || game.loadout.repair_plate {
            return Err("Spent armor or plate was duplicated".into());
        }
    }
    println!("Foundry casting verified through player input: liner, timing, timeout, armor, single-use plate and stronger carried armor.");
    Ok(())
}
