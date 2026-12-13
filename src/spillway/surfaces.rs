use crate::rgb;

const EDGE: usize = 128;
const ATLAS: &[u8; 256 * 256 * 4] = include_bytes!("../../assets/the-last-spillway-materials.bgra");

fn sample(tile: usize, u: f32, v: f32) -> u32 {
    let texel = |value: f32| ((value * EDGE as f32) as usize).min(EDGE - 1);
    let x = tile % 2 * EDGE + texel(u);
    let y = tile / 2 * EDGE + texel(v);
    let i = (y * 2 * EDGE + x) * 4;
    rgb(ATLAS[i + 2].into(), ATLAS[i + 1].into(), ATLAS[i].into())
}

pub(crate) fn plane(x: f32, y: f32, roof: bool, time: f32, depth: f32) -> u32 {
    let repeat = |value: f32| (value * 0.52).rem_euclid(1.0);

    let (fx, fy) = crate::linear_campaign::FLOODWAY;
    let (bx, by) = crate::linear_campaign::REGENT_BASIN;
    let u = x - fx as f32 - 0.5;
    let v = y - fy as f32 - 0.5;
    let gutter = (v.abs() - 3.0).abs() < 0.65 && u.abs() < 11.0;
    let basin = ((x - bx as f32 - 0.5).abs() - 10.0).abs() < 0.65 && (y - by as f32 - 0.5).abs() < 7.0;
    if !roof && (gutter || basin) {
        return sample(2, repeat(x), repeat(y + time * 0.13));
    }
    if !roof && v.abs() <= 2.4 && u.abs() < 11.0 {
        return sample(3, repeat(x), repeat(y));
    }
    return crate::ancient_burrow::paving(crate::Chapter::Spillway, x, y, roof, depth);
}

pub(crate) fn wall(u: f32, v: f32) -> u32 {
    sample(1, (u * 0.50).rem_euclid(1.0), v)
}

pub(crate) fn gate(u: f32, v: f32) -> u32 {
    sample(3, (u * 0.50).rem_euclid(1.0), v)
}

pub(crate) fn panel(u: f32, v: f32) -> u32 {
    if (0.735..0.765).contains(&u.rem_euclid(1.0)) && (0.47..0.55).contains(&v) {
        sample(3, 0.045, 0.17)
    } else {
        wall(u, v)
    }
}
