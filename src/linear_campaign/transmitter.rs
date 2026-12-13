use crate::{audio::Sound, Game};

pub(crate) const MATERIAL: u8 = b'~';

#[derive(Clone, Copy, PartialEq, Default)]
pub(crate) enum Band {
    #[default]
    Carrier,
    Phase,
    Locked,
}

#[derive(Clone, Copy, Default)]
pub(crate) struct Tuner {
    pub band: Band,
    pub dial: f32,
    engaged: bool,
    pub stable: f32,
    pub first_return: bool,
}

impl Tuner {
    pub fn active(self) -> bool {
        self.engaged
    }
    pub fn open(&mut self) {
        self.engaged = self.band != Band::Locked;
    }
    pub fn close(&mut self) {
        self.engaged = false;
        self.stable = 0.0;
    }
    pub fn target(self) -> f32 {
        match self.band {
            Band::Carrier => 0.70,
            Band::Phase => 0.30,
            Band::Locked => 0.0,
        }
    }
    pub fn tolerance(self) -> f32 {
        if self.band == Band::Carrier {
            0.045
        } else {
            0.025
        }
    }
    pub fn matched(self) -> bool {
        (self.dial - self.target()).abs() <= self.tolerance()
    }
    pub fn advance(&mut self, dt: f32) {
        if self.active() {
            self.stable = if self.matched() {
                self.stable + dt
            } else {
                0.0
            };
        }
    }
    pub fn beat(self) -> f32 {
        (self.stable / 1.6).fract()
    }
    pub fn window(self) -> (f32, f32) {
        if self.first_return {
            (0.63, 0.88)
        } else {
            (0.24, 0.53)
        }
    }
    pub fn ready(self) -> bool {
        let (lo, hi) = self.window();
        self.matched()
            && self.stable >= 0.35
            && (self.band == Band::Carrier || (lo..=hi).contains(&self.beat()))
    }
    pub fn turn(&mut self, amount: f32) {
        self.dial = (self.dial + amount).clamp(0.0, 1.0);
        if !self.matched() {
            self.stable = 0.0;
        }
    }
}

impl Game {
    pub(crate) fn lock_transmitter(&mut self) {
        let tuner = &mut self.map_progress.tuner;
        if !tuner.active() {
            return;
        }
        if !tuner.ready() {
            self.sound = Some(Sound::Click);
            return;
        }
        match tuner.band {
            Band::Carrier => {
                tuner.band = Band::Phase;
                tuner.stable = 0.0;
                self.sound = Some(Sound::SurveyTone(0));
            }
            Band::Phase if !tuner.first_return => {
                tuner.first_return = true;
                tuner.stable = 0.0;
                self.sound = Some(Sound::SurveyTone(1));
            }
            Band::Phase => {
                tuner.band = Band::Locked;
                tuner.close();
                self.map_progress.workshop.unpack(self.time);
                self.sound = Some(Sound::SurveyTone(2));
            }
            Band::Locked => {}
        }
    }
}

pub(crate) fn check() -> Result<(), String> {
    use super::{
        center, mission,
        workshop::{try_station, Station},
        Chapter, Tool,
    };
    use crate::{
        map_progress::OPEN_TIME,
        maps::PickupKind,
        simulation::{InputFrame, STEP},
    };
    let chapter = Chapter::Relay;
    let mission = mission(chapter);
    let base = chapter.layout();
    let mut game = chapter.begin(None);
    let bench = mission.workshop.ok_or("Missing optics bench")?;
    let stand = center(*mission.receiver_stands.first().ok_or("Missing tuning position")?);
    let panel = center(mission.transmitter_panel.ok_or("Missing transmitter")?);
    let use_key = || InputFrame {
        interact: true,
        ..Default::default()
    };
    try_station(&mut game, &base, bench, Station::Vise, true);
    if game.map_progress.workshop.completed(Station::Vise) {
        return Err("Idle transmitter supplied the vise".into());
    }
    game.pos = stand;
    game.angle = (panel.y - stand.y).atan2(panel.x - stand.x);
    game.step_player(&base, use_key());
    game.step_player(&base, use_key());
    if !game.map_progress.tuner.active() || game.map_progress.tuner.band != Band::Carrier {
        return Err("An unmatched carrier locked".into());
    }
    game.step_player(
        &base,
        InputFrame {
            forward: -1.0,
            ..Default::default()
        },
    );
    if game.map_progress.tuner.active() {
        return Err("Receiver stayed engaged after backing away".into());
    }
    game.pos = stand;
    game.step_player(&base, use_key());
    for direction in [1.0, -1.0] {
        for _ in 0..180 {
            if game.map_progress.tuner.matched() {
                break;
            }
            game.step_player(
                &base,
                InputFrame {
                    strafe: direction,
                    ..Default::default()
                },
            );
        }
        game.step_player(&base, use_key());
        if !game.map_progress.tuner.active() {
            return Err("Phase locked before the return beat".into());
        }
        for _ in 0..180 {
            if game.map_progress.tuner.ready() {
                break;
            }
            game.step_player(&base, InputFrame::default());
        }
        game.step_player(&base, use_key());
    }
    game.step_player(&base, use_key());
    if !game.map_progress.tuner.first_return || game.map_progress.workshop.stocked() {
        return Err("One phase pulse completed both returns".into());
    }
    for _ in 0..180 {
        if game.map_progress.tuner.ready() {
            break;
        }
        game.step_player(&base, InputFrame::default());
    }
    game.step_player(&base, use_key());
    if game.map_progress.tuner.band != Band::Locked || game.map_progress.tuner.active() {
        return Err("Carrier or phase would not lock through player input".into());
    }
    for station in [Station::Press, Station::Vise, Station::Press] {
        try_station(&mut game, &base, bench, station, true);
        if station == Station::Vise && game.loadout.focused_resonator {
            return Err("Unpressed lens issued".into());
        }
    }
    if !game.loadout.focused_resonator {
        return Err("Lens missing from Resonator".into());
    }
    let upgraded = game.loadout;
    try_station(&mut game, &base, bench, Station::Press, true);
    if game.loadout != upgraded {
        return Err("Lens work order duplicated supplies".into());
    }

    // Test the actual pulse, including ammo consumption and the end of its useful range.
    let entry = mission.definition.entry;
    for (focused, distance, hits) in [
        (false, 13.0, false),
        (true, 13.0, true),
        (true, 17.0, false),
    ] {
        let mut trial = chapter.begin(None);
        trial.pos = entry;
        trial.angle = 0.0;
        trial.loadout.focused_resonator = focused;
        trial.loadout.tool = Tool::Resonator;
        for ant in &mut trial.ants {
            ant.hp = 0;
        }
        trial.ants[0] = crate::Ant::new(
            crate::point(entry.x + distance, entry.y),
            crate::AntKind::Worker,
        );
        trial.active_ants[0] = true;
        let hp = trial.ants[0].hp;
        let ammo = trial.loadout.ammo;
        trial.step_player(
            &base,
            InputFrame {
                fire_press: true,
                ..Default::default()
            },
        );
        if (trial.ants[0].hp < hp) != hits || trial.loadout.ammo + 1 != ammo {
            return Err(format!(
                "Wrong pulse at {distance} tiles, focused={focused}"
            ));
        }
    }
    let ((x, y), _) = mission.drawbridge.ok_or("Missing crystal bridge")?;
    let start = center((x - 2, y));
    let end = center((x + 2, y));
    let closed = crate::route(&game.level(&base), start, end, false).len();
    game.pos = mission
        .definition
        .pickups
        .iter()
        .find(|p| matches!(p.kind, PickupKind::RelayCrystal))
        .ok_or("Missing bridge crystal")?
        .pos;
    game.step_player(&base, InputFrame::default());
    if game.core
        || game.map_progress.relay_crystal_at.is_none()
        || game.map_progress.core_gate >= OPEN_TIME
    {
        return Err("Crystal and ledger were not independent, or bridge skipped its travel".into());
    }
    for _ in 0..=(OPEN_TIME / STEP).ceil() as usize {
        game.step_player(&base, InputFrame::default());
    }
    let open = crate::route(&game.level(&base), start, end, false).len();
    if open != 4 || closed <= open {
        return Err("Crystal did not shorten the crossing".into());
    }
    println!("Carrier and phase controls, workshop and pulse range verified. Crystal crossing: {closed} steps before, {open} after.");
    Ok(())
}
