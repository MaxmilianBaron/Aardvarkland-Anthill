use std::mem::size_of;

const RECORDING: &[u8] = include_bytes!("../../assets/amber-hearth-crackle.pcm");
const SAMPLE_BYTES: usize = size_of::<i16>();
const LOOP_SAMPLES: usize = RECORDING.len() / SAMPLE_BYTES;

const _: () = assert!(RECORDING.len() % SAMPLE_BYTES == 0 && LOOP_SAMPLES > 0);

pub(super) struct Fireplace {
    cursor: usize,
}

impl Fireplace {
    pub(super) fn new() -> Self {
        Self { cursor: 0 }
    }

    pub(super) fn sample(&mut self) -> i32 {
        let offset = self.cursor * SAMPLE_BYTES;
        let sample = i16::from_le_bytes([RECORDING[offset], RECORDING[offset + 1]]);
        self.cursor += 1;
        if self.cursor == LOOP_SAMPLES {
            self.cursor = 0;
        }
        i32::from(sample)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recording_wraps_without_a_gap_or_sharp_level_change() {
        assert!(LOOP_SAMPLES >= 20 * crate::audio::RATE);
        let mut hearth = Fireplace::new();
        let first = hearth.sample();
        let last = (1..LOOP_SAMPLES).map(|_| hearth.sample()).last().unwrap();
        assert_eq!(hearth.sample(), first);
        assert!((first - last).abs() < 500, "recording seam: {last} → {first}");
    }
}
