use crate::game::OPEN_TIME;

pub(crate) const BOTTOM: f32 = 0.22;
pub(crate) const TOP: f32 = 1.10;
pub(crate) const TRAVEL_TIME: f32 = 0.95;
pub(crate) const BOARD_TIME: f32 = 3.10;

#[derive(Clone, Copy, Default)]
enum Phase {
    #[default]
    Idle,
    Boarding(f32),
    Rising,
    Upper { disembarked: bool },
    Lowering,
    Unloading,
}

#[derive(Clone, Copy, Default)]
pub(crate) struct Lift {
    phase: Phase,
    travel: f32,
    lower_gate: f32,
}

impl Lift {
    pub fn call(&mut self) -> bool {
        if !self.idle() { return false; }
        self.phase = Phase::Boarding(BOARD_TIME);
        true
    }

    pub fn idle(&self) -> bool { matches!(self.phase, Phase::Idle) }
    pub fn at_upper_landing(&self) -> bool { matches!(self.phase, Phase::Upper { .. }) }
    pub fn returning_complete(&self) -> bool { matches!(self.phase, Phase::Unloading) }
    pub fn moving(&self) -> bool { matches!(self.phase, Phase::Rising | Phase::Lowering) }
    pub fn platform_accessible(&self) -> bool { !self.idle() && self.lower_gate >= OPEN_TIME }
    pub fn lower_opening(&self) -> f32 { self.lower_gate }
    pub fn upper_opening(&self) -> f32 {
        ((self.travel - 0.18) / (TRAVEL_TIME - 0.18)).clamp(0.0, 1.0) * OPEN_TIME
    }

    pub fn height(&self) -> f32 {
        let progress = self.travel / TRAVEL_TIME;
        BOTTOM + (TOP - BOTTOM) * progress * progress * (3.0 - 2.0 * progress)
    }

    // The upper return starts only after the passenger has left and stepped back onto the platform.
    pub fn tick(&mut self, dt: f32, occupied: bool, centered: bool) -> bool {
        let mut cue = false;
        self.phase = match self.phase {
            Phase::Boarding(time_left) if time_left <= dt && !occupied => {
                cue = true;
                Phase::Idle
            }
            Phase::Boarding(time_left) => Phase::Boarding((time_left - dt).max(0.0)),
            Phase::Rising => {
                self.travel = (self.travel + dt).min(TRAVEL_TIME);
                if self.travel >= TRAVEL_TIME { Phase::Upper { disembarked: false } } else { Phase::Rising }
            }
            Phase::Upper { disembarked: true } if centered => {
                cue = true;
                Phase::Lowering
            }
            Phase::Upper { .. } if !occupied => Phase::Upper { disembarked: true },
            Phase::Lowering => {
                self.travel = (self.travel - dt).max(0.0);
                if self.travel == 0.0 { Phase::Unloading } else { Phase::Lowering }
            }
            Phase::Unloading if !occupied => Phase::Idle,
            phase => phase,
        };
        if self.idle() {
            self.lower_gate = (self.lower_gate - dt).max(0.0);
        } else {
            self.lower_gate = (self.lower_gate + dt).min(OPEN_TIME);
        }
        if matches!(self.phase, Phase::Boarding(_)) && centered && self.platform_accessible() {
            self.phase = Phase::Rising;
            cue = true;
        }
        cue
    }
}
