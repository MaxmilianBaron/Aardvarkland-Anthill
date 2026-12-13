use super::*;

const EDGE: usize = 128;
const ATLAS: &[u8; 3 * EDGE * EDGE * 4] = include_bytes!("../../assets/sector-materials.bgra");
const PORTAL: &[u8; 4 * EDGE * EDGE * 4] = include_bytes!("../../assets/libertaria-portals.bgra");
const HARDWARE: &[u8; 4 * EDGE * EDGE * 4] = include_bytes!("../../assets/control-hardware.bgra");
const SECRET_HARDWARE: &[u8; 4 * EDGE * EDGE * 4] = include_bytes!("../../assets/secret-hardware.bgra");

fn sample(tile: usize, u: f32, v: f32) -> u32 {
    let px = |value: f32| ((value * EDGE as f32) as usize).min(EDGE - 1);
    let x = (tile - 1) * EDGE + px(u);
    let i = (px(v) * 3 * EDGE + x) * 4;
    rgb(ATLAS[i + 2].into(), ATLAS[i + 1].into(), ATLAS[i].into())
}

#[inline]
pub(crate) fn mix(a: u32, b: u32, weight: u32) -> u32 {
    // Red and blue have one byte of headroom each for the 8-bit weights.
    let blend = |mask| (((a & mask) * (256 - weight) + (b & mask) * weight) >> 8) & mask;
    blend(0xff00ff) | blend(0x00ff00)
}

fn square_sample(atlas: &[u8], columns: usize, quadrant: usize, u: f32, v: f32) -> u32 {
    let pixel = |coordinate: f32| ((coordinate * EDGE as f32) as usize).min(EDGE - 1);
    let x = quadrant % columns * EDGE + pixel(u);
    let y = quadrant / columns * EDGE + pixel(v);
    let i = (y * columns * EDGE + x) * 4;
    rgb(atlas[i + 2].into(), atlas[i + 1].into(), atlas[i].into())
}

pub(crate) fn inscription(text: &[u8], u: f32, v: f32) -> bool {
    if !(0.0..1.0).contains(&u) || !(0.0..1.0).contains(&v) {
        return false;
    }
    let column = (u * (6 * text.len() - 1) as f32) as usize;
    let row = ((v * 7.0) as usize).min(6);
    column % 6 < 5 && crate::aardvark_mono::glyph(text[column / 6])[row] & (16 >> (column % 6)) != 0
}

fn triangle(u: f32, v: f32) -> bool {
    (0.0..1.0).contains(&v) && (u - 0.5).abs() <= 0.5 * v
}

fn numbered_triangle(u: f32, v: f32, index: usize) -> Option<u32> {
    triangle(u, v).then(|| {
        if inscription(IDENTIFIERS[index].as_bytes(), (u - 0.36) / 0.28, (v - 0.48) / 0.40) {
            0x211c1a
        } else {
            COLORS[index + 1]
        }
    })
}

pub(crate) fn exit(u: f32, v: f32) -> u32 {
    if inscription(b"EXIT", (u - 0.34) / 0.32, (v - 0.115) / 0.064) {
        return 0xffe6ab;
    }
    square_sample(PORTAL, 2, 0, u, v)
}

pub(crate) fn hidden_panel(chapter: Chapter, u: f32, v: f32) -> u32 {
    let material = match chapter {
        Chapter::Roots => 1,
        Chapter::Survey => 2,
        Chapter::Spillway => 3,
        _ => 0,
    };
    square_sample(SECRET_HARDWARE, 2, material, u, v)
}

pub(crate) fn portal_wall(u: f32, v: f32) -> u32 {
    square_sample(PORTAL, 2, 1, u, v)
}

pub(crate) fn portal_plane(u: f32, v: f32, roof: bool) -> u32 {
    square_sample(PORTAL, 2, if roof { 3 } else { 2 }, u, v)
}

pub(crate) fn gate(face: &GateFace, v: f32, index: usize) -> u32 {
    const WIDTH: usize = 512;
    const WIDE: &[u8; WIDTH * EDGE * 4] = include_bytes!("../../assets/libertaria-sluice.bgra");
    let u = face.u;
    let color = COLORS[index + 1];
    if face.end_cap {
        return mix(portal_wall(u, v), color, 30);
    }
    let (stone, label, accent) = if face.wide {
        let x = ((u * WIDTH as f32) as usize).min(WIDTH - 1);
        // Keep the wayfinding mark tall enough on lower gallery ceilings.
        let art_v = if v < 0.34 { v * 0.20 / 0.34 } else { 0.20 + (v - 0.34) * 0.80 / 0.66 };
        let y = ((art_v * EDGE as f32) as usize).min(EDGE - 1);
        let at = (y * WIDTH + x) * 4;
        let stone = rgb(WIDE[at + 2].into(), WIDE[at + 1].into(), WIDE[at].into());
        let label = numbered_triangle((u - 0.467) / 0.066, (art_v - 0.053) / 0.131, index);
        (stone, label, (0.726..0.769).contains(&art_v))
    } else {
        let label = numbered_triangle((u - 0.442) / 0.116, (v - 0.099) / 0.102, index);
        (square_sample(PORTAL, 2, 0, u, v), label, (0.24..0.30).contains(&u) || (0.70..0.76).contains(&u))
    };
    label.unwrap_or_else(|| mix(stone, color, if accent { 88 } else { 36 }))
}

pub(crate) enum SwitchLabel {
    Sector(usize),
    Text(&'static [u8]),
}

pub(crate) fn switch(u: f32, v: f32, state: LeverState, label: SwitchLabel) -> u32 {
    let panel_u = (u - 0.18) / 0.64;
    let panel_v = (v - 0.20) / 0.58;
    if !(0.0..1.0).contains(&panel_u) || !(0.0..1.0).contains(&panel_v) {
        return square_sample(HARDWARE, 2, 2, u, v.rem_euclid(1.0));
    }
    match label {
        SwitchLabel::Sector(index) => {
            // The inset nameplate is centred at (91, 29) in both lever poses.
            let mark_u = (panel_u * EDGE as f32 - 91.0) / 20.0 + 0.5;
            let mark_v = (panel_v * EDGE as f32 - 29.0) / 15.0 + 0.5;
            if let Some(mark) = numbered_triangle(mark_u, mark_v, index) {
                return mark;
            }
        }
        SwitchLabel::Text(text) if inscription(text, (panel_u - 0.595) / 0.235, (panel_v - 0.196) / 0.062) => {
            return 0xe4c69d
        }
        SwitchLabel::Text(_) => {}
    }
    let lamp = (0.55..0.89).contains(&panel_u) && (0.36..0.70).contains(&panel_v);
    let pose = if lamp { state.open } else { state.thrown };
    square_sample(HARDWARE, 2, usize::from(pose), panel_u, panel_v)
}

pub(crate) fn lever(u: f32, v: f32, state: LeverState, index: usize) -> u32 {
    switch(u, v, state, SwitchLabel::Sector(index))
}

pub(crate) fn room_wall(u: f32, v: f32) -> u32 {
    square_sample(HARDWARE, 2, 2, (u * 0.55).rem_euclid(1.0), v)
}

pub(crate) fn room_plane(x: f32, y: f32, roof: bool) -> u32 {
    let (u, v) = ((x * 0.58).rem_euclid(1.0), (y * 0.58).rem_euclid(1.0));
    if roof {
        square_sample(HARDWARE, 2, 2, u, v)
    } else {
        sample(3, u, v)
    }
}
