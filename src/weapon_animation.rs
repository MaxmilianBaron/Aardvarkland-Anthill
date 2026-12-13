use super::combat::{PULSE_TIME, RIVETER_RACK_PROGRESS, RIVETER_RELOAD_TIME, TONGUE_TIME};

const TONGUE_STEPS: &[(f32, usize)] = &[(0.16, 0), (0.35, 1), (0.58, 2), (0.78, 1), (1.0, 0)];

fn phase(remaining: f32, total: f32) -> f32 {
    (1.0 - remaining / total).clamp(0.0, 1.0)
}

fn index(progress: f32, steps: &[(f32, usize)]) -> usize {
    steps.iter().find(|&&(end, _)| progress < end).map_or(0, |&(_, pose)| pose)
}

pub fn ease(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

pub fn pistol(remaining: f32) -> (f32, bool) {
    let progress = phase(remaining, PULSE_TIME);
    let kick = ease(progress / 0.16) - ease((progress - 0.18) / 0.82);
    (kick, remaining > 0.0 && progress < 0.24)
}

// These three contacts are also the transients in the RivetRack sound.
pub const CATCH: f32 = 0.093;
pub const RETURN: f32 = 0.190;
pub const LOCK: f32 = 0.262;

#[derive(Default, Debug, PartialEq)]
pub struct RiveterPose {
    pub kick: f32,
    pub lift: f32,
    pub pull: f32,
    pub flash: f32,
}

pub fn riveter_view(remaining: f32) -> RiveterPose {
    if remaining <= 0.0 {
        return RiveterPose::default();
    }
    let time = (RIVETER_RELOAD_TIME - remaining).max(0.0);
    let stroke = time - RIVETER_RELOAD_TIME * RIVETER_RACK_PROGRESS;
    RiveterPose {
        kick: ease(time / 0.042) - ease((time - 0.048) / 0.165),
        lift: ease((stroke + 0.07) / 0.115) - ease((stroke - LOCK) / 0.142),
        pull: ease(stroke / CATCH) - ease((stroke - RETURN) / (LOCK - RETURN)),
        flash: 1.0 - ease(time / 0.110),
    }
}

pub fn tongue(remaining: f32) -> f32 {
    if remaining <= 0.0 {
        return 0.0;
    }
    [0.24, 0.64, 1.0][index(phase(remaining, TONGUE_TIME), TONGUE_STEPS)]
}

pub fn check() -> Result<(), String> {
    let visited = (0..100).fold(0u32, |mask, i| mask | (1 << index((i as f32 + 0.5) / 100.0, TONGUE_STEPS)));
    let at = |t| riveter_view(RIVETER_RELOAD_TIME - t);
    let start = RIVETER_RACK_PROGRESS * RIVETER_RELOAD_TIME;
    if pistol(0.0) != (0.0, false)
        || pistol(PULSE_TIME * 0.84).0 < 0.95
        || visited != 0b111
        || at(0.0).flash != 1.0
        || at(0.045).kick < 0.99
        || at(0.25) != RiveterPose::default()
        || at(start).pull > 0.001
        || at(start + CATCH).pull < 0.999
        || at(start + RETURN).pull < 0.999
        || at(start + LOCK).pull > 0.001
        || riveter_view(0.0) != RiveterPose::default()
    {
        return Err("The recoil, slide and latch events are out of sequence".into());
    }
    let mut previous = 0.0;
    for frame in 0..=60 {
        let pose = at(frame as f32 / 60.0);
        if pose.kick * pose.pull != 0.0 || (pose.pull - previous).abs() > 0.35 {
            return Err(format!("Riveter support paw discontinuity at frame {frame}"));
        }
        previous = pose.pull;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn slide_follows_the_latch_and_finishes_at_rest() {
        super::check().unwrap();
    }
}
