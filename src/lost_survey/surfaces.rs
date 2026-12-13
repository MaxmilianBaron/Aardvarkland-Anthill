use crate::render::light_pool;
use crate::{point, rgb, Point};

const EDGE: usize = 128;
const ATLAS: &[u8; 256 * 256 * 4] = include_bytes!("../../assets/elaras-lost-survey-materials.bgra");

fn sample(tile: usize, u: f32, v: f32) -> u32 {
    let texel = |value: f32| ((value * EDGE as f32) as usize).min(EDGE - 1);
    let x = tile % 2 * EDGE + texel(u);
    let y = tile / 2 * EDGE + texel(v);
    let i = (y * 2 * EDGE + x) * 4;
    rgb(ATLAS[i + 2].into(), ATLAS[i + 1].into(), ATLAS[i].into())
}

pub(crate) fn plane(x: f32, y: f32, roof: bool, depth: f32) -> u32 {
    let repeat = |value: f32| (value * 0.62).rem_euclid(1.0);
    let sounding_chamber=if crate::linear_campaign::reference_fixtures() {
        (44.0..55.0).contains(&x) && (5.0..15.0).contains(&y)
    } else {
        let (cx,cy)=crate::linear_campaign::SOUNDING_CHAMBER;
        (x-cx as f32-0.5).abs()<6.0 && (y-cy as f32-0.5).abs()<4.0
    };
    if !roof && sounding_chamber { sample(2,repeat(x),repeat(y)) }
    else { crate::ancient_burrow::paving(crate::Chapter::SURVEY,x,y,roof,depth) }
}

pub(crate) fn wall(u: f32, v: f32) -> u32 {
    sample(1, (u * 0.5).rem_euclid(1.0), v)
}

pub(crate) fn gate(u: f32, v: f32) -> u32 {
    sample(2, (u * 0.5).rem_euclid(1.0), v)
}

pub(crate) fn panel(u: f32, v: f32) -> u32 {
    if (0.72..0.76).contains(&u.rem_euclid(1.0)) && (0.45..0.54).contains(&v) {
        sample(2, 0.107, 0.145)
    } else {
        wall(u, v)
    }
}

const LIGHTS: [(Point, f32, [f32; 3]); 7] = [
    (super::ENTRY, 13.0, [48.0, 23.0, 9.0]),
    (point(34.5, 42.5), 14.0, [34.0, 26.0, 54.0]),
    (super::APPROACH[0], 13.0, [52.0, 15.0, 45.0]),
    (super::APPROACH[1], 17.0, [15.0, 32.0, 60.0]),
    (super::APPROACH[2], 15.0, [13.0, 52.0, 56.0]),
    (super::NOTEBOOK, 13.0, [43.0, 31.0, 12.0]),
    (point(41.5, 58.5), 14.0, [21.0, 28.0, 56.0]),
];

pub(super) fn light(color: u32, pos: Point, depth: f32, roof: bool) -> u32 {
    let gain = ((if roof { 0.91 } else { 1.22 }) / (1.0 + depth * 0.029)).max(0.52);
    let fade = (1.0 + depth * 0.028).recip();
    let mut glow = [0.0; 3];
    for (source, radius, tint) in LIGHTS {
        let strength = light_pool(pos.x, pos.y, source, radius);
        for (total, color) in glow.iter_mut().zip(tint) {
            *total += color * strength;
        }
    }
    let channel = |shift, lift: f32| {
        ((((color >> shift) & 255u32) as f32) * gain + fade * lift).min(255.0) as u32
    };
    rgb(channel(16, glow[0]),channel(8, glow[1]),channel(0, glow[2]))
}
