use crate::render::light_pool;
use crate::{point, rgb, Point};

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
    let strip = (52.0..53.0).contains(&x) || (60.0..61.0).contains(&x);
    let repeat = |value: f32| (value * 0.52).rem_euclid(1.0);
    if !crate::linear_campaign::reference_fixtures() {
        let (fx,fy)=crate::linear_campaign::FLOODWAY;
        let (bx,by)=crate::linear_campaign::REGENT_BASIN;
        let u=x-fx as f32-0.5;
        let v=y-fy as f32-0.5;
        let gutter=(v.abs()-3.0).abs()<0.65 && u.abs()<11.0;
        let basin=((x-bx as f32-0.5).abs()-10.0).abs()<0.65 && (y-by as f32-0.5).abs()<7.0;
        if !roof && (gutter || basin) {return sample(2,repeat(x),repeat(y+time*0.13));}
        if !roof && v.abs()<=2.4 && u.abs()<11.0 {return sample(3,repeat(x),repeat(y));}
        return crate::ancient_burrow::paving(crate::Chapter::SPILLWAY,x,y,roof,depth);
    }
    if !roof && ((strip && (24.0..40.0).contains(&y))
        || ((85.0..90.0).contains(&x) && (62.0..65.0).contains(&y))) {
        sample(2, repeat(x), repeat(y + time * 0.13))
    } else if !roof && (53.0..60.0).contains(&x) && (24.0..40.0).contains(&y) {
        sample(3, repeat(x), repeat(y))
    } else {
        crate::ancient_burrow::paving(crate::Chapter::SPILLWAY,x,y,roof,depth)
    }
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

pub(super) fn light(color: u32, pos: Point, depth: f32, roof: bool) -> u32 {
    let amber = if pos.y > 44.0 {
        light_pool(pos.x, pos.y, point(50.0, 60.0), 23.0)
            + light_pool(pos.x, pos.y, point(27.0, 56.0), 14.0)
    } else {
        light_pool(pos.x, pos.y, point(67.0, 14.0), 19.0)
    };
    let mist = if pos.x < 35.0 {
        light_pool(pos.x, pos.y, point(17.0, 36.0), 20.0)
    } else {
        light_pool(pos.x, pos.y, point(56.0, 34.0), 19.0)
            + light_pool(pos.x, pos.y, point(83.0, 41.0), 19.0)
    };
    let gain = ((if roof { 0.88 } else { 1.24 }) / (1.0 + depth * 0.030)).max(0.52);
    let fade = (1.0 + depth * 0.022).recip();
    let channel = |shift, lift: f32| {
        ((((color >> shift) & 255u32) as f32) * gain + lift * fade).min(255.0) as u32
    };
    rgb(
        channel(16, 54.0 * amber + 8.0 * mist),
        channel(8, 24.0 * amber + 29.0 * mist),
        channel(0, 7.0 * amber + 40.0 * mist),
    )
}
