use crate::{rgb, sectors::surfaces::mix};

pub(crate) const DURATION: f32 = 1.28;
const ROWS: usize = 10;
const HEADER_JOINTS: [f32; 5] = [0.0, 0.25, 0.5, 0.75, 1.0];
const STRETCHER_JOINTS: [f32; 4] = [0.0, 0.25, 0.75, 1.0];
const FACE_WIDTH: usize = 120;
const FACE_HEIGHT: usize = 54;
const FACE_COUNT: usize = 4;
const FACES: &[u8; FACE_WIDTH * FACE_HEIGHT * FACE_COUNT * 4] =
    include_bytes!("../../../assets/amber-hearth-brick-faces.bgra");
const MORTAR: u32 = 0x6a5140;

pub(crate) const TRAVEL: [(f32, f32); ROWS / 2] = [(0.04, 0.54), (0.13, 0.65), (0.26, 0.77), (0.38, 0.89), (0.50, 1.0)];

#[derive(Clone, Copy)]
struct Brick {
    face: usize,
    u: f32,
}

pub(crate) struct Column([Option<Brick>; ROWS]);

impl Column {
    pub(crate) fn new(open: f32, u: f32) -> Self {
        Self(std::array::from_fn(|row| {
            let headers = row % 2 == 0;
            let joints: &[f32] = if headers { &HEADER_JOINTS } else { &STRETCHER_JOINTS };
            let distance = row.abs_diff(ROWS / 2).min(row.abs_diff(ROWS / 2 - 1));
            let (start, end) = TRAVEL[distance];
            let t = ((open - start) / (end - start)).clamp(0.0, 1.0);
            let travel = t * t * (3.0 - 2.0 * t);

            joints.windows(2).enumerate().find_map(|(index, bounds)| {
                let [left, right] = [bounds[0], bounds[1]];
                let center = (left + right) * 0.5;
                let direction = if center < 0.5 { -1.0 } else { 1.0 };
                let slide = direction * travel * (0.78 + (center - 0.5).abs() * 0.17);
                let from = u - slide;
                if !(left..right).contains(&from) {
                    return None;
                }
                let x = (from - left) / (right - left);
                let face_u = match (headers, index) {
                    (true, _) => 0.25 + 0.5 * x,
                    (false, 0) => 0.5 + 0.5 * x,
                    (false, 2) => 0.5 * x,
                    _ => x,
                };
                let seam = x < 0.034 || x > 0.966;
                Some(Brick {
                    face: if seam { FACE_COUNT } else { (row * 3 + index * 3 + row / 2) % FACE_COUNT },
                    u: face_u,
                })
            })
        }))
    }

    pub(crate) fn sample(&self, v: f32) -> Option<u32> {
        let y = v.clamp(0.0, 0.999_999) * ROWS as f32;
        let brick = self.0[y as usize]?;
        let v = y.fract();
        if brick.face == FACE_COUNT || !(0.055..0.945).contains(&v) {
            return Some(MORTAR);
        }
        let v = (v - 0.055) / 0.89;
        let x = (brick.u * FACE_WIDTH as f32) as usize;
        let y = (v * FACE_HEIGHT as f32) as usize + brick.face * FACE_HEIGHT;
        let i = (y * FACE_WIDTH + x) * 4;
        let clay = rgb(FACES[i + 2].into(), FACES[i + 1].into(), FACES[i].into());
        Some(mix(MORTAR, clay, FACES[i + 3].into()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn brick_opening_spreads_from_the_middle_and_clears_the_entire_passage() {
        for x in 0..100 {
            let u = x as f32 / 100.0;
            let closed = Column::new(0.0, u);
            let open = Column::new(1.0, u);
            for row in 0..ROWS {
                let v = (row as f32 + 0.5) / ROWS as f32;
                assert!(closed.sample(v).is_some());
                assert!(open.sample(v).is_none());
            }
        }
        let opening = Column::new(0.24, 0.5);
        assert!(opening.sample(0.45).is_none());
        assert!(opening.sample(0.05).is_some());
        assert!(opening.sample(0.95).is_some());
        let wider = Column::new(0.6, 0.5);
        assert!(wider.sample(0.25).is_none());
    }
}
