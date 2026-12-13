use super::*;
pub(super) mod surfaces;
pub(super) const SUPPLY_SIGN_TILE: u8 = b';';
pub fn secret_panel(material: u8, u: f32, v: f32) -> u32 {
    let edge = u.min(1.0 - u).min(v).min(1.0 - v);
    let base = mine_material(if material == b'2' { 1 } else { 0 }, u, v, if edge < 0.035 { 0.72 } else { 1.0 });
    let handle = (u - 0.72).abs() < 0.027 && (0.50..0.62).contains(&v);
    let rivet = ((u - 0.16).abs() < 0.020 || (u - 0.84).abs() < 0.020) && (v - 0.24).abs() < 0.021;
    if handle {
        0x7d6856
    } else if rivet {
        0x605750
    } else {
        base
    }
}

pub fn storage_wall(u: f32, v: f32) -> u32 {
    let edge = u.min(1.0 - u).min(v).min(1.0 - v);
    let brace = (u - 0.18).abs().min((u - 0.82).abs());
    if edge < 0.043 || brace < 0.055 {
        return mine_material(0, u, v, if edge < 0.015 { 0.63 } else { 1.06 });
    }
    let plank = (v * 6.0).fract();
    mine_material(1, u, v, if plank < 0.052 { 0.55 } else { 0.92 + plank * 0.16 })
}

pub fn route_plate(material: u8, u: f32, v: f32) -> u32 {
    let backdrop = mine_material(0, u, v, 1.08);
    if !(0.07..=0.93).contains(&u) || !(0.33..=0.58).contains(&v) {
        return backdrop;
    }
    if !(0.10..=0.90).contains(&u) || !(0.36..=0.55).contains(&v) {
        return 0x91694c;
    }
    let text: &[u8] = match material {
        b'J' => b"GALLERY",
        b'K' => b"PRESS LINE",
        SUPPLY_SIGN_TILE => b"SUPPLIES",
        WAY_SIGN => b"TO EXIT",
        _ => b"SERVICE",
    };
    let span = (text.len() as f32 * 0.064).min(0.73);
    let sample = (u - 0.5) / span + 0.5;
    if sectors::surfaces::inscription(text, sample, (v - 0.401) / 0.106) {
        0xeecf9e
    } else {
        0x263e40
    }
}

pub(super) const WAY_SIGN: u8 = b':';
