use crate::render::light_pool;
use crate::{point, rgb, tile, Hit, Map, Point};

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
    let test_bank=if crate::linear_campaign::reference_fixtures() {
        (94.0..109.0).contains(&x) && y>=119.0
    } else {
        crate::linear_campaign::PUMP_CENTERS.iter().any(|&(cx,cy)|
            (x-cx as f32-0.5).abs()<5.0 && (y-cy as f32-0.5).abs()<3.0)
    };
    if !roof && test_bank { sample(3,repeat(x),repeat(y)) }
    else { crate::ancient_burrow::paving(crate::Chapter::VAULT,x,y,roof,depth) }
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
        if !crate::linear_campaign::reference_fixtures() || (hit.x >= 94 && hit.y >= 119) {
            // Fit the test-bank hardware across the entire face, instead of repeating it per tile.
            let (dx, dy) = if hit.side { (0, 1) } else { (1, 0) };
            let on_housing = |offset| tile(map, hit.x + dx * offset, hit.y + dy * offset) == b'k';
            let (mut first, mut last) = (0, 0);
            while on_housing(first - 1) { first -= 1; }
            while on_housing(last + 1) { last += 1; }
            let axis = if hit.side { hit.y } else { hit.x };
            let u = (hit.along - (axis + first) as f32) / (last - first + 1) as f32;
            let reverse = if hit.side { direction.x < 0.0 } else { direction.y > 0.0 };
            if !crate::linear_campaign::reference_fixtures() && !hit.side {
                for (i,&(_,y)) in crate::linear_campaign::PUMP_CENTERS.iter().enumerate() {
                    if hit.y==y as i32-3 {return Self{material:4+i,u:if reverse {1.0-u} else {u}};}
                }
            }
            let north_face = !hit.side && direction.y > 0.0;
            return Self { material: if north_face { 2 } else { 1 }, u: if reverse { 1.0 - u } else { u } };
        }

        let (left, top, size) = if hit.y > 70 {
            (40.0, 98.0, 3.0)
        } else {
            (34.0, 29.0, 4.0)
        };
        Self { material: 2, u: (hit.along - if hit.side { top } else { left }) / size }
    }

    pub(crate) fn sample(self, v: f32) -> u32 {
        if self.material>=4 {
            if (0.18..0.82).contains(&self.u) && (0.035..0.95).contains(&v) {
                return crate::linear_campaign::instrument(self.material-4,(self.u-0.18)/0.64,(v-0.035)/0.915);
            }
            return sample(1,self.u,v);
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

pub(super) fn light(color: u32, pos: Point, depth: f32, roof: bool) -> u32 {
    let intake = light_pool(pos.x, pos.y, point(42.0, 100.0), 16.0);
    let pipes = light_pool(pos.x, pos.y, point(37.0, 30.0), 18.0);
    let catwalk = light_pool(pos.x, pos.y, point(80.0, 30.0), 20.0);
    let core = light_pool(pos.x, pos.y, super::CORE, 16.0);
    let pressure = light_pool(pos.x, pos.y, point(145.0, 56.0), 14.0);
    let gain = ((if roof { 0.80 } else { 1.15 }) / (1.0 + depth * 0.032)).max(0.42);
    let channel =
        |shift, lift: f32| ((((color >> shift) & 255u32) as f32) * gain + lift).min(255.0) as u32;
    rgb(
        channel(16, 20.0 * intake + 53.0 * core + 31.0 * pressure),
        channel(
            8,
            24.0 * pipes + 25.0 * catwalk + 25.0 * core + 11.0 * pressure,
        ),
        channel(0, 7.0 * intake + 27.0 * pipes + 36.0 * catwalk + 9.0 * core),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_bank_fan_spans_the_front_and_side_faces_show_pipework() {
        let map = crate::Chapter::VAULT.layout();
        let hit = Hit { distance: 1.0, along: 100.5, side: false, x: 100, y: 122 };
        let front_left = PumpFace::new(&map, hit, point(0.0, 1.0));
        let front_right = PumpFace::new(&map, Hit { along: 103.5, x: 103, ..hit }, point(0.0, 1.0));
        assert_eq!((front_left.material, front_left.u), (2, 0.875));
        assert_eq!((front_right.material, front_right.u), (2, 0.125));

        let side = PumpFace::new(&map, Hit { along: 123.5, side: true, y: 123, ..hit }, point(1.0, 0.0));
        let rear = PumpFace::new(&map, Hit { y: 124, ..hit }, point(0.0, -1.0));
        assert_eq!((side.material, side.u), (1, 0.5));
        assert_eq!((rear.material, rear.u), (1, 0.125));
    }
}
