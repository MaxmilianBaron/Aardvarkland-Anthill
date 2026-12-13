use crate::rgb;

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
    let sounding_chamber = {
        let (cx, cy) = crate::linear_campaign::SOUNDING_CHAMBER;
        (x - cx as f32 - 0.5).abs() < 6.0 && (y - cy as f32 - 0.5).abs() < 4.0
    };
    if !roof && sounding_chamber {
        sample(2, repeat(x), repeat(y))
    } else {
        crate::ancient_burrow::paving(crate::Chapter::Survey, x, y, roof, depth)
    }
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
