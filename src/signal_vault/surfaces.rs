use crate::{rgb, tile, Hit, Map, Point};

const EDGE: usize = 128;
const ATLAS: &[u8; 256 * 256 * 4] = include_bytes!("../../assets/the-signal-vault-materials.bgra");

fn sample(tile: usize, u: f32, v: f32) -> u32 {
    let texel = |value: f32| ((value * EDGE as f32) as usize).min(EDGE - 1);
    let x = tile % 2 * EDGE + texel(u);
    let y = tile / 2 * EDGE + texel(v);
    let i = (y * 2 * EDGE + x) * 4;
    rgb(ATLAS[i + 2].into(), ATLAS[i + 1].into(), ATLAS[i].into())
}

pub(crate) fn plane(x: f32, y: f32, roof: bool, depth: f32) -> u32 {
    let repeat = |value: f32| (value * 0.45).rem_euclid(1.0);
    let test_bank = {
        crate::linear_campaign::PUMP_CENTERS
            .iter()
            .any(|&(cx, cy)| (x - cx as f32 - 0.5).abs() < 5.0 && (y - cy as f32 - 0.5).abs() < 3.0)
    };
    if !roof && test_bank {
        sample(3, repeat(x), repeat(y))
    } else {
        crate::ancient_burrow::paving(crate::Chapter::Vault, x, y, roof, depth)
    }
}

pub(crate) fn wall(u: f32, v: f32) -> u32 {
    sample(1, (u * 0.5).rem_euclid(1.0), v)
}

#[derive(Clone, Copy)]
pub(crate) struct PumpFace {
    material: usize,
    u: f32,
}

impl PumpFace {
    pub(crate) fn new(map: &Map, hit: Hit, direction: Point) -> Self {
        // Fit the test-bank hardware across the entire face, instead of repeating it per tile.
        let (dx, dy) = if hit.side { (0, 1) } else { (1, 0) };
        let on_housing = |offset| tile(map, hit.x + dx * offset, hit.y + dy * offset) == b'k';
        let (mut first, mut last) = (0, 0);
        while on_housing(first - 1) {
            first -= 1;
        }
        while on_housing(last + 1) {
            last += 1;
        }
        let axis = if hit.side { hit.y } else { hit.x };
        let u = (hit.along - (axis + first) as f32) / (last - first + 1) as f32;
        let reverse = if hit.side { direction.x < 0.0 } else { direction.y > 0.0 };
        if !hit.side {
            for (i, &(_, y)) in crate::linear_campaign::PUMP_CENTERS.iter().enumerate() {
                if hit.y == y as i32 - 3 {
                    return Self { material: 4 + i, u: if reverse { 1.0 - u } else { u } };
                }
            }
        }
        let north_face = !hit.side && direction.y > 0.0;
        return Self { material: if north_face { 2 } else { 1 }, u: if reverse { 1.0 - u } else { u } };
    }
    pub(crate) fn sample(self, v: f32) -> u32 {
        if self.material >= 4 {
            if (0.18..0.82).contains(&self.u) && (0.035..0.95).contains(&v) {
                return crate::linear_campaign::instrument(
                    self.material - 4,
                    (self.u - 0.18) / 0.64,
                    (v - 0.035) / 0.915,
                );
            }
            return sample(1, self.u, v);
        }
        sample(self.material, self.u, v)
    }
}

pub(crate) fn gate(u: f32, v: f32) -> u32 {
    sample(3, (u * 0.5).rem_euclid(1.0), v)
}

pub(crate) fn panel(u: f32, v: f32) -> u32 {
    if (0.735..0.767).contains(&u.rem_euclid(1.0)) && (0.42..0.59).contains(&v) {
        sample(2, 0.48, 0.073)
    } else {
        wall(u, v)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::point;

    #[test]
    fn each_pump_has_one_centered_front_and_plain_sides() {
        let map = crate::Chapter::Vault.layout();
        for (i, &(x, y)) in crate::linear_campaign::PUMP_CENTERS.iter().enumerate() {
            let (x, y) = (x as i32, y as i32 - 3);
            for offset in -1..=1 {
                let hit = Hit { distance: 1.0, along: (x + offset) as f32 + 0.5, side: false, x: x + offset, y };
                assert_eq!(map[y as usize][(x + offset) as usize], b'k');
                let face = PumpFace::new(&map, hit, point(0.0, 1.0));
                assert_eq!(face.material, 4 + i);
                assert!((face.u - (0.5 - offset as f32 / 3.0)).abs() < 0.0001);
                let side = PumpFace::new(&map, Hit { side: true, along: y as f32 + 0.5, ..hit }, point(1.0, 0.0));
                assert_eq!((side.material, side.u), (1, 0.5));
            }
        }
    }
}
