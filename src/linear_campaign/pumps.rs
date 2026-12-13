use super::{center, Cell, Chapter, Game, Hit, Point, PUMP_CENTERS};
use crate::audio::Sound;

#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Bank {
    Intake,
    Meter,
}

impl Bank {
    fn center(self) -> Cell {
        PUMP_CENTERS[if self == Self::Intake { 0 } else { 1 }]
    }
    pub fn face(self) -> Cell {
        let (x, y) = self.center();
        (x, y - 3)
    }
    pub fn stand(self) -> Point {
        let (x, y) = self.face();
        center((x, y - 3))
    }
}

pub(crate) fn facing(game: &Game, hit: Hit) -> Option<Bank> {
    if game.chapter != Chapter::Vault
        || super::reference_fixtures()
        || hit.distance > 3.3
        || hit.side
    {
        return None;
    }
    [Bank::Intake, Bank::Meter].into_iter().find(|bank| {
        let (x, y) = bank.face();
        hit.y == y as i32 && (hit.x - x as i32).abs() <= 1
    })
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Circuit {
    pub primed: bool,
    pub online: bool,
    pub active: bool,
    pub main: u8,
    pub drain: u8,
    pub valve: usize,
    selector: super::Selector,
    pub strokes: u16,
    pub fills_used: u8,
    previous: Option<(u8, u8, u8)>,
}

impl Circuit {
    pub const FILLS: u8 = 2;
    pub const LABELS: [&'static str; 5] = ["FILL MAIN", "TRANSFER", "DRAIN", "UNDO", "RESET"];
    pub fn close(&mut self) {
        self.active = false;
        self.selector = super::Selector::default();
    }
    pub fn select(&mut self, axis: f32, mouse: f32) {
        self.valve = (self.valve as i32 + self.selector.poll(axis, mouse))
            .rem_euclid(Self::LABELS.len() as i32) as usize;
    }
    pub fn preview(mut self) -> (u8, u8) {
        self.stroke();
        (self.main, self.drain)
    }
    fn stroke(&mut self) -> bool {
        let before = (self.main, self.drain, self.fills_used);
        match self.valve {
            0 => {
                if self.main == 5 || self.fills_used == Self::FILLS {
                    return false;
                }
                self.main = 5;
                self.fills_used += 1;
            }
            1 => {
                let flow = self.main.min(3 - self.drain);
                self.main -= flow;
                self.drain += flow;
            }
            2 => self.drain = 0,
            4 => {
                if self.fills_used == 0 {
                    return false;
                }
                self.main = 0;
                self.drain = 0;
                self.fills_used = 0;
                self.previous = None;
                self.strokes = 0;
                self.valve = 0;
                return true;
            }
            _ => {
                let Some(last) = self.previous.take() else {
                    return false;
                };
                (self.main, self.drain, self.fills_used) = last;
                self.strokes = self.strokes.saturating_sub(1);
                return true;
            }
        }
        if before == (self.main, self.drain, self.fills_used) {
            return false;
        }
        self.previous = Some(before);
        self.strokes = self.strokes.saturating_add(1);
        true
    }
}

impl Game {
    pub(crate) fn operate_pump(&mut self, bank: Bank) {
        let circuit = &mut self.map_progress.pumps;
        self.sound = Some(match bank {
            Bank::Intake if !circuit.primed => {
                circuit.primed = true;
                Sound::Mechanism
            }
            Bank::Meter if circuit.primed && !circuit.online => {
                if !circuit.active {
                    circuit.active = true;
                    Sound::Mechanism
                } else if !circuit.stroke() {
                    Sound::Click
                } else if circuit.main == 4 {
                    circuit.online = true;
                    circuit.close();
                    self.map_progress.workshop.unpack(self.time);
                    Sound::Quench
                } else {
                    Sound::Mechanism
                }
            }
            _ => Sound::Click,
        });
    }
}

pub(crate) fn check() -> Result<(), String> {
    use super::{
        mission,
        workshop::{try_station, Station},
    };
    use crate::{combat::Tool, simulation::InputFrame, weapons::PlayerLoadout};
    let chapter = Chapter::Vault;
    let base = chapter.layout();
    let bench = mission(chapter).workshop.ok_or("Missing hydraulic press")?;
    let mut game = chapter.begin(None);
    let press = || InputFrame {
        interact: true,
        ..Default::default()
    };
    let use_bank = |g: &mut Game, bank: Bank| {
        g.pos = bank.stand();
        g.angle = std::f32::consts::FRAC_PI_2;
        g.step_player(&base, press());
    };
    use_bank(&mut game, Bank::Meter);
    try_station(&mut game, &base, bench, Station::Vise, true);
    if game.map_progress.pumps.active || game.map_progress.workshop.completed(Station::Vise) {
        return Err("Idle intake supplied the press".into());
    }
    use_bank(&mut game, Bank::Intake);
    use_bank(&mut game, Bank::Meter);
    if !game.map_progress.pumps.active {
        return Err("Metering panel unreachable".into());
    }
    game.step_player(&base, press());
    game.step_player(
        &base,
        InputFrame {
            forward: -1.0,
            ..Default::default()
        },
    );
    if game.map_progress.pumps.active || game.map_progress.pumps.main != 5 {
        return Err("Meter lost its contents on leaving".into());
    }
    use_bank(&mut game, Bank::Meter);
    let mut undo = game.map_progress.pumps;
    undo.valve = 3;
    if undo.preview() != (0, 0) || !undo.stroke() || undo.strokes != 0 || undo.stroke() {
        return Err("Valve undo should restore exactly the last stroke".into());
    }
    let mut budget = game.map_progress.pumps;
    for (valve, ok, used) in [
        (0, false, 1),
        (1, true, 1),
        (0, true, 2),
        (2, true, 2),
        (1, true, 2),
        (0, false, 2),
        (3, true, 2),
        (4, true, 0),
        (0, true, 1),
        (3, true, 0),
    ] {
        budget.valve = valve;
        if budget.stroke() != ok || budget.fills_used != used || !budget.active || !budget.primed {
            return Err("Refill limit, undo or restart lost pump state".into());
        }
    }
    // Drain the first overflow, retain the two-litre remainder and top up until exactly four remain.
    for (valve, main, drain) in [
        (1, 2, 3),
        (1, 2, 3),
        (2, 2, 0),
        (1, 0, 2),
        (0, 5, 2),
        (1, 4, 3),
    ] {
        for _ in 0..Circuit::LABELS.len() {
            if game.map_progress.pumps.valve == valve {
                break;
            }
            game.step_player(
                &base,
                InputFrame {
                    strafe: 1.0,
                    ..Default::default()
                },
            );
            game.step_player(&base, InputFrame::default());
        }
        if game.map_progress.pumps.valve != valve {
            return Err("Valve selector did not respond".into());
        }
        if game.map_progress.pumps.preview() != (main, drain) {
            return Err("Wrong valve preview".into());
        }
        game.step_player(&base, press());
        let c = game.map_progress.pumps;
        if (c.main, c.drain) != (main, drain) || c.online != (main == 4) {
            return Err("Meter issued the wrong volume".into());
        }
    }
    let mut bare = game.clone();
    bare.loadout = PlayerLoadout::new();
    for station in Station::ALL {
        try_station(&mut bare, &base, bench, station, true);
    }
    if bare.owns_tool(Tool::Riveter) || bare.loadout.guided_riveter {
        return Err("Hydraulic press issued a free weapon".into());
    }
    game.loadout.grant(Tool::Riveter); // Previous workshop completed.
    try_station(&mut game, &base, bench, Station::Press, true);
    if game.loadout.guided_riveter {
        return Err("A loose guide counted as installed".into());
    }
    for station in Station::ALL {
        try_station(&mut game, &base, bench, station, true);
    }
    let installed = game.loadout;
    try_station(&mut game, &base, bench, Station::Press, true);
    if !installed.guided_riveter || game.loadout != installed {
        return Err("Invalid or repeated guide installation".into());
    }
    let mut damage = Vec::new();
    for guided in [false, true] {
        let mut trial = chapter.begin(None);
        trial.loadout.grant(Tool::Riveter);
        trial.loadout.guided_riveter = guided;
        trial.loadout.tool = Tool::Riveter;
        let ammo = trial.loadout.rivets;
        for ant in &mut trial.ants {
            ant.hp = 0;
        }
        trial.angle = 0.0;
        trial.ants[0] = crate::Ant::new(
            crate::point(trial.pos.x + 5.0, trial.pos.y),
            crate::AntKind::Worker,
        );
        trial.active_ants[0] = true;
        let hp = trial.ants[0].hp;
        trial.step_player(
            &base,
            InputFrame {
                fire_press: true,
                ..Default::default()
            },
        );
        if trial.loadout.rivets + 1 != ammo {
            return Err("Guided shot changed the ammo cost".into());
        }
        damage.push(hp - trial.ants[0].hp);
    }
    if damage[0] == 0 || damage[0] >= damage[1] {
        return Err(format!(
            "Guide did not tighten the midrange group: {damage:?}"
        ));
    }
    println!("Pump controls verified, four litres delivered. Riveter at five tiles with one round: {} vs {} damage.",damage[0],damage[1]);
    check_running_alarm()
}

fn check_running_alarm() -> Result<(), String> {
    use crate::{
        maps::{MissionItem, PickupKind},
        simulation::InputFrame,
        world::distance,
    };
    let chapter = Chapter::Vault;
    let base = chapter.layout();
    let def = chapter.definition();
    let first = def.spawns.len();
    let mut game = chapter.begin(None);
    for ant in &mut game.ants[..first] {
        ant.hp = 0;
    }
    let core = def
        .pickups
        .iter()
        .find(|p| matches!(p.kind, PickupKind::ObjectiveItem(MissionItem::SignalCore)))
        .ok_or("Missing signal core")?
        .pos;
    game.pos = def.waves[0].stand;
    for _ in 0..90 {
        game.step_player(&base, InputFrame::default());
    }
    if game.core || game.pressure_warning.is_some() || game.active_ants[first..].iter().any(|a| *a)
    {
        return Err("Vault alarm started before collecting the core".into());
    }
    game.pos = core;
    game.step_player(&base, InputFrame::default());
    game.pos = def.waves[0].stand;
    for _ in 0..60 {
        game.step_player(&base, InputFrame::default());
        if game.pressure_warning.is_some() {
            break;
        }
    }
    let (index, _) = game
        .pressure_warning
        .ok_or("Core did not arm a visible vent")?;
    let origin = game.ants[index].pos;
    let mut blocked = game.clone();
    blocked.pos = origin;
    for _ in 0..65 {
        blocked.step_player(&base, InputFrame::default());
    }
    if blocked.enemy_active(index) {
        return Err("Reinforcement emerged under the player".into());
    }
    let start = game.pos;
    game.angle = (start.y - origin.y).atan2(start.x - origin.x);
    for _ in 0..62 {
        game.step_player(
            &base,
            InputFrame {
                forward: 1.0,
                sprint: true,
                ..Default::default()
            },
        );
    }
    if distance(game.pos, start) < 2.0
        || !game.enemy_active(index)
        || game.ants[index].emergence <= 0.0
    {
        return Err("Running away cancelled a safe, announced burrow".into());
    }
    println!("Core alarm verified while sprinting and with the announced vent occupied.");
    Ok(())
}
