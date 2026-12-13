use crate::{rgb, Hit};

const EDGE: usize = 128;
const ATLAS: &[u8; 256 * 256 * 4] = include_bytes!("../../assets/echo-relay-materials.bgra");

fn sample(tile: usize, u: f32, v: f32) -> u32 {
    let texel = |value: f32| ((value * EDGE as f32) as usize).min(EDGE - 1);
    let x = tile % 2 * EDGE + texel(u);
    let y = tile / 2 * EDGE + texel(v);
    let i = (y * 2 * EDGE + x) * 4;
    rgb(ATLAS[i + 2].into(), ATLAS[i + 1].into(), ATLAS[i].into())
}

pub(crate) fn plane(x: f32, y: f32, roof: bool, depth: f32) -> u32 {
    let repeat = |value: f32| (value * 0.7).rem_euclid(1.0);
    let recessed_bypass = {
        let (cx, cy) = crate::linear_campaign::RELAY_GALLERY;
        (x - cx as f32 - 0.5).abs() < 7.0 && (y - cy as f32 - 0.5).abs() < 3.0
    };
    if !roof && recessed_bypass {
        sample(2, repeat(x), repeat(y))
    } else {
        crate::ancient_burrow::paving(crate::Chapter::Relay, x, y, roof, depth)
    }
}

pub(crate) fn wall(along: f32, v: f32) -> u32 {
    sample(1, (along * 0.5).rem_euclid(1.0), v)
}

pub(crate) fn gate(along: f32, v: f32) -> u32 {
    sample(2, along.rem_euclid(1.0), v)
}

pub(crate) fn mast(hit: Hit, v: f32, time: f32) -> u32 {
    let u = {
        let (x, _) = crate::linear_campaign::RELAY_GALLERY;
        if hit.side {
            hit.along.rem_euclid(1.0)
        } else {
            (hit.along - (x - 6) as f32) / 3.0
        }
    };
    let color = sample(2, u, v);
    let (r, g, b) = ((color >> 16) & 255, (color >> 8) & 255, color & 255);
    let lamp = ((u - 0.36) * 11.0).floor() as i32;
    let active = (time * 3.0) as i32 % 6;
    if g > 120 && b > 110 && r < 100 && lamp == active {
        rgb((r + 36).min(255), (g + 58).min(255), (b + 60).min(255))
    } else {
        color
    }
}

pub(crate) fn panel(along: f32, v: f32) -> u32 {
    let u = along.rem_euclid(1.0);
    if (0.735..0.765).contains(&u) && (0.45..0.58).contains(&v) {
        sample(2, 0.49, 0.13)
    } else {
        wall(along, v)
    }
}
