use crate::render::light_pool;
use crate::{point, rgb, Hit, Point};

pub(super) const KILN_BOUNDS: (usize, usize, usize, usize) = (54, 30, 57, 33);
const TILE: usize = 128;
const MATERIALS: &[u8; 256 * 256 * 4] = include_bytes!("../../assets/molting-materials.bgra");
const KILN_FRAMES: usize = 8;
const KILN_COLUMNS: usize = 4;
const KILN: &[u8; KILN_FRAMES * TILE * TILE * 4] =
    include_bytes!("../../assets/molting-furnace-cycle-v2.bgra");

fn pixel(data: &[u8], width: usize, x: usize, y: usize) -> u32 {
    let offset = (y * width + x) * 4;
    rgb(
        data[offset + 2] as u32,
        data[offset + 1] as u32,
        data[offset] as u32,
    )
}

fn texel(value: f32) -> usize {
    ((value * TILE as f32) as usize).min(TILE - 1)
}

pub(crate) fn plane(x: f32, y: f32, roof: bool, depth: f32) -> u32 {
    let quench_sump=if crate::linear_campaign::reference_fixtures() {
        (34.0..40.0).contains(&x) && (60.0..63.0).contains(&y)
    } else {
        let (cx,cy)=crate::linear_campaign::QUENCH_SUMP;
        (x-cx as f32-0.5).abs()<6.0 && (y-cy as f32-0.5).abs()<3.0
    };
    if roof || !quench_sump {
        return crate::ancient_burrow::paving(crate::Chapter::FOUNDRY,x,y,roof,depth);
    }
    let (left,top)=(TILE,0);
    let u = (x * 0.5).rem_euclid(1.0);
    let v = (y * 0.5).rem_euclid(1.0);
    pixel(MATERIALS, TILE * 2, left + texel(u), top + texel(v))
}

pub(crate) fn kiln(hit: Hit, v: f32, time: f32) -> u32 {
    let (left, top, right, bottom) = KILN_BOUNDS;
    if !(left as i32..=right as i32).contains(&hit.x)
        || !(top as i32..=bottom as i32).contains(&hit.y)
    {
        return fire_texture(hit.along.rem_euclid(1.0),v,time);
    }
    let (start, end) = if hit.side {
        (top, bottom)
    } else {
        (left, right)
    };
    let u = (hit.along - start as f32) / (end - start + 1) as f32;
    fire_texture(u,v,time)
}

pub(crate) fn fire_texture(u:f32,v:f32,time:f32)->u32 {
    let x = texel(u);
    let y = texel(v);
    let grate = (42..51).contains(&x) || (77..86).contains(&x);
    let opening = (24..105).contains(&x) && (53..94).contains(&y) && !grate;
    let frame = if opening { (time * 9.6) as usize % KILN_FRAMES } else { 0 };
    pixel(
        KILN,
        KILN_COLUMNS * TILE,
        frame % KILN_COLUMNS * TILE + x,
        frame / KILN_COLUMNS * TILE + y,
    )
}

pub(super) fn heat(color: u32, pos: Point, depth: f32, roof: bool) -> u32 {
    let press = light_pool(pos.x, pos.y, point(37.5, 47.5), 10.0);
    let gallery = light_pool(pos.x, pos.y, point(43.0, 15.0), 16.0);
    let control = light_pool(pos.x, pos.y, point(73.5, 21.5), 9.0);
    let base = if roof { 0.72 } else { 1.15 };
    let ambient = base * (1.0 / (1.0 + depth * 0.044)).max(0.49);
    let channel = |shift: u32, lift: f32| {
        ((((color >> shift) & 255) as f32) * ambient + lift).clamp(0.0, 255.0) as u32
    };
    rgb(
        channel(16, 18.0 * press + 7.0 * control),
        channel(
            8,
            7.0 * press + 13.0 * gallery + 15.0 * control,
        ),
        channel(0, 14.0 * gallery + 22.0 * control),
    )
}
