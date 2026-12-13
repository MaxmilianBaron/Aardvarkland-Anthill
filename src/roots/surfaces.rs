use crate::render::light_pool;
use crate::{point, rgb, Point};

const EDGE: usize = 128;
const ATLAS: &[u8; 256 * 256 * 4] = include_bytes!("../../assets/whispering-roots-materials.bgra");

fn sample(tile: usize, u: f32, v: f32) -> u32 {
    let texel = |value: f32| ((value * EDGE as f32) as usize).min(EDGE - 1);
    let x = tile % 2 * EDGE + texel(u);
    let y = tile / 2 * EDGE + texel(v);
    let offset = (y * 2 * EDGE + x) * 4;
    rgb(
        ATLAS[offset + 2].into(),
        ATLAS[offset + 1].into(),
        ATLAS[offset].into(),
    )
}

pub(crate) fn plane(x: f32, y: f32, roof: bool, depth: f32) -> u32 {
    let repeat = |value: f32| {
        let period = (value * 0.62).rem_euclid(2.0);
        period.min(2.0 - period)
    };
    if !crate::linear_campaign::reference_fixtures() {
        // The same exposed root crosses the path, arches overhead, and meets the seed.
        let ((ax,ay),(bx,by))=(crate::linear_campaign::ROOT_TRAIL_START,crate::linear_campaign::ROOT_TRAIL_END);
        let progress=(y-(ay as f32+0.5))/(by as f32-ay as f32);
        if (0.0..=1.0).contains(&progress) {
            let axis=ax as f32+0.5+(bx as f32-ax as f32)*progress;
            let overhead=(0.24..0.74).contains(&progress);
            if roof==overhead && (x-axis).abs()<0.94 {
                return sample(1, ((x-axis+0.94)/1.88).clamp(0.0,1.0), repeat(y));
            }
        }
        return crate::ancient_burrow::paving(crate::Chapter::ROOTS,x,y,roof,depth);
    }
    let ancestor_gallery=(48.0..63.0).contains(&x) && y<10.0;
    if !roof && ancestor_gallery { sample(2,repeat(x),repeat(y)) }
    else { crate::ancient_burrow::paving(crate::Chapter::ROOTS,x,y,roof,depth) }
}

pub(crate) fn wall(u: f32, v: f32, scar: bool) -> u32 {
    sample(if scar { 2 } else { 1 }, u.rem_euclid(1.0), v)
}

pub(crate) fn panel(material: u8, u: f32, v: f32) -> u32 {
    // A broken sap line marks a panel without exposing the room beyond it.
    let u = u.rem_euclid(1.0);
    let seam = (u - 0.69 - (v * 8.0).sin() * 0.025).abs();
    if seam < 0.018 && (0.32..0.69).contains(&v) {
        wall(0.52, v, true)
    } else {
        wall(u, v, material == b'e')
    }
}

pub(super) fn light(color: u32, pos: Point, depth: f32, roof: bool) -> u32 {
    let spring = light_pool(pos.x, pos.y, point(20.0, 33.5), 10.0);
    let trunk = light_pool(pos.x, pos.y, point(54.5, 43.0), 11.0);
    let crown = light_pool(pos.x, pos.y, point(33.0, 17.5), 10.0);
    let seed = light_pool(pos.x, pos.y, super::SEED, 7.3);
    let vault = light_pool(pos.x, pos.y, super::BONUS_ARMOR, 7.0);
    let shaft = light_pool(pos.x, pos.y, super::ENTRY, 7.0);
    let falloff = if roof { 0.74 } else { 1.17 } / (1.0 + depth * 0.04);
    let channel = |shift, lift: f32| {
        ((((color >> shift) & 255u32) as f32) * falloff.max(0.46) + lift).min(255.0) as u32
    };
    rgb(
        channel(16, 29.0 * trunk + 40.0 * seed + 17.0 * shaft + 10.0 * crown),
        channel(8, 41.0 * spring + 24.0 * crown + 48.0 * vault + 22.0 * seed),
        channel(
            0,
            17.0 * spring + 28.0 * crown + 63.0 * vault + 13.0 * shaft,
        ),
    )
}
