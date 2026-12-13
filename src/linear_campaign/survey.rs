use super::{center, mission, Chapter, Game, Point, Sound};

pub(crate) const LOCK_COS: f32 = 0.985; // About ten degrees either side of peak reception.
pub(crate) const NAMES: [&str; 3] = ["CAMP DATUM", "PLUMB LINE", "HYDROPHONE"];

#[derive(Clone, Copy)]
pub(crate) struct Reading {
    pub(crate) index: usize,
    pub origin: Point,
    pub sample: f32,
    pulse: f32,
}

impl Reading {
    pub(crate) fn new(index: usize, origin: Point) -> Self {
        Self {
            index,
            origin,
            sample: 0.0,
            pulse: 0.0,
        }
    }

    pub(crate) fn signal_origin() -> Point {
        let bench = mission(Chapter::Survey)
            .workshop
            .expect("Survey instrument workshop");
        center(bench.panel(super::workshop::Station::Press))
    }

    pub(crate) fn strength(self, heading: f32) -> f32 {
        let beacon = Self::signal_origin();
        let bearing = (beacon.y - self.origin.y).atan2(beacon.x - self.origin.x);
        (heading - bearing).cos()
    }

    pub fn aligned(self, heading: f32) -> bool {
        self.strength(heading) >= [LOCK_COS, 0.991, 0.996][self.index]
    }
    // The later chambers return a second, displaced, peak. Only the direct
    // path holds a stable sample. No hearing or precise audio sync is required.
    pub fn echo(self, heading: f32) -> Option<f32> {
        let shift = match self.index {
            1 => 1.4,
            2 => -1.65,
            _ => return None,
        };
        let strength = self.strength(heading - shift);
        (strength > 0.94).then_some((strength - 0.94) / 0.06)
    }
    pub fn pulse(self) -> f32 {
        (self.pulse / 1.8).fract()
    }
    pub fn window(self) -> (f32, f32) {
        if self.index == 1 {
            (0.25, 0.66)
        } else {
            (0.48, 0.81)
        }
    }
    pub fn ready(self, heading: f32) -> bool {
        let (a, b) = self.window();
        self.aligned(heading)
            && self.sample >= 1.0
            && (self.index == 0 || (a..=b).contains(&self.pulse()))
    }

    pub fn listen(&mut self, heading: f32, dt: f32) {
        self.pulse = if self.sample >= 1.0 && self.aligned(heading) {
            self.pulse + dt
        } else {
            0.0
        };
        self.sample =
            (self.sample + dt * if self.aligned(heading) { 2.0 } else { -3.0 }).clamp(0.0, 1.0);
    }
    pub(crate) fn in_range(self, position: Point) -> bool {
        crate::distance(self.origin, position) < 1.65
    }
}

impl Game {
    pub(crate) fn log_bearing(&mut self, reading: Reading) {
        if !reading.ready(self.angle) {
            self.sound = Some(Sound::Click);
            return;
        }
        self.map_progress.reading = None;
        self.map_progress.bearing_logged_at = Some(self.time);
        self.map_progress.survey_markers += 1;
        self.sound = Some(Sound::SurveyTone(reading.index as u8));
        if self.map_progress.survey_markers == 3 {
            self.map_progress.archive_opened_at = Some(self.time);
            self.map_progress.workshop.unpack(self.time);
        }
    }
}

pub(crate) fn check() -> Result<(), String> {
    use super::{
        workshop::{try_station, Station},
        Tool,
    };
    use crate::simulation::InputFrame;

    let chapter = Chapter::Survey;
    let mission = mission(chapter);
    let base = chapter.layout();
    let bench = mission.workshop.ok_or("Missing instrument bench")?;
    let mut game = chapter.begin(None);
    let mut stations = mission.receiver_stands.iter().zip(&mission.markers)
        .map(|(&stand, &tile)| (center(stand), center(tile)));
    try_station(&mut game, &base, bench, Station::Vise, true);
    if game.map_progress.workshop.completed(Station::Vise) {
        return Err("Missing bearings accepted".into());
    }
    let use_key = || InputFrame {
        interact: true,
        ..Default::default()
    };
    for index in 0..3 {
        let (stand, panel) = stations.next().ok_or("Missing field station")?;
        let aim = |p: Point| (p.y - stand.y).atan2(p.x - stand.x);
        game.pos = stand;
        game.angle = aim(panel);
        game.step_player(&base, use_key());
        if game.map_progress.reading.is_none() {
            return Err("Could not unfold the receiver".into());
        }
        let bearing = aim(Reading::signal_origin());
        game.angle = bearing + std::f32::consts::PI;
        game.step_player(&base, use_key());
        if game.map_progress.survey_markers != index {
            return Err("A false bearing was logged".into());
        }
        game.pos = mission.definition.entry;
        game.step_player(&base, InputFrame::default());
        if game.map_progress.reading.is_some() {
            return Err("Left station with receiver open".into());
        }
        game.pos = stand;
        game.angle = aim(panel);
        game.step_player(&base, use_key());
        if index != 0 {
            game.angle = bearing + if index == 1 { 1.4 } else { -1.65 };
            for _ in 0..50 {
                game.step_player(&base, InputFrame::default());
            }
            game.step_player(&base, use_key());
            if !game
                .map_progress
                .reading
                .is_some_and(|r| r.echo(game.angle).is_some() && r.sample == 0.0)
            {
                return Err("A reflected signal provided a sample".into());
            }
        }
        game.angle = bearing;
        game.step_player(&base, use_key());
        if game.map_progress.reading.is_none() {
            return Err("Bearing logged without a sample".into());
        }
        for _ in 0..(0.55 / crate::simulation::STEP) as usize {
            game.step_player(&base, InputFrame::default());
        }
        if index != 0 {
            game.step_player(&base, use_key());
            if game.map_progress.reading.is_none() {
                return Err("Reading accepted between pulses".into());
            }
            for _ in 0..180 {
                if game
                    .map_progress
                    .reading
                    .is_some_and(|r| r.ready(game.angle))
                {
                    break;
                }
                game.step_player(&base, InputFrame::default());
            }
        }
        game.step_player(&base, use_key());
        game.angle = aim(panel);
        game.step_player(&base, use_key());
        if game.map_progress.survey_markers != index + 1 || game.map_progress.reading.is_some() {
            return Err("Failed or duplicate bearing".into());
        }
    }
    let mut unarmed = game.clone();
    unarmed.loadout = crate::weapons::PlayerLoadout::new();
    for station in Station::ALL {
        try_station(&mut unarmed, &base, bench, station, true);
    }
    if unarmed.owns_tool(Tool::Repeater) || unarmed.loadout.tuned_repeater {
        return Err("Calibration issued a weapon to an unarmed player".into());
    }
    game.loadout.grant(Tool::Repeater); // Previous workshop completed.
    try_station(&mut game, &base, bench, Station::Press, true);
    if game.loadout.tuned_repeater {
        return Err("Installed coil without matching the field readings".into());
    }
    try_station(&mut game, &base, bench, Station::Vise, true);
    try_station(&mut game, &base, bench, Station::Press, true);
    let upgraded = game.loadout;
    try_station(&mut game, &base, bench, Station::Press, true);
    if !upgraded.tuned_repeater || upgraded != game.loadout {
        return Err("Invalid upgraded loadout or repeated issue".into());
    }
    println!(
        "Three bearings, rejected false readings, walk-away, single coil installation verified."
    );
    Ok(())
}
