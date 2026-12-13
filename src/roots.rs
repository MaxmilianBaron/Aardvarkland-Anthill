use super::*;
pub(super) mod surfaces;
pub fn secret_bark(material: u8, u: f32, v: f32, depth: f32) -> u32 {
    let edge = u.min(1.0 - u).min(v).min(1.0 - v);
    let seam = (u - 0.69 - (v * 8.0).sin() * 0.03).abs();
    if edge > 0.08 && v > 0.35 && v < 0.67 && seam < 0.012 {
        return if material == b'4' { 0x4ab19e } else { 0x706a44 };
    }
    bark(u, v, depth + if edge < 0.035 { 3.0 } else { 0.0 })
}

pub fn bark(u: f32, v: f32, depth: f32) -> u32 {
    const SIZE: usize = 128;
    static BARK: std::sync::OnceLock<Vec<u32>> = std::sync::OnceLock::new();
    let texture = BARK.get_or_init(|| {
        (0..SIZE * SIZE)
            .map(|pixel| paint_bark((pixel % SIZE) as f32 / SIZE as f32, (pixel / SIZE) as f32 / SIZE as f32))
            .collect()
    });
    let coordinate = |value: f32| ((value * SIZE as f32) as usize).min(SIZE - 1);
    let color = texture[coordinate(v) * SIZE + coordinate(u)];
    let light = (1.06 / (1.0 + depth * 0.11)).clamp(0.36, 1.0);
    let channel = |shift: u32| (((color >> shift) & 255) as f32 * light) as u32;
    rgb(channel(16), channel(8), channel(0))
}

fn paint_bark(u: f32, v: f32) -> u32 {
    let bend = (v * 6.5 + u * 7.0).sin() * 0.62 + (v * 20.0 + u * 22.0).sin() * 0.17;
    let field = u * 13.0 + bend;
    let grain = field.rem_euclid(1.0);
    let fiber = (1.0 - (grain - 0.59).abs() * 3.2).max(0.0);
    let striation = (field * 17.0 + (v * 44.0).sin() * 0.9).sin() * 5.0;
    let knot = (u * 17.0 + v * 8.5 + (v * 16.0).sin()).cos() * (v * 17.0 - u * 4.0).sin();
    let moss = (knot + 0.12).max(0.0) * 23.0;
    let grain_noise = ((u * 131.0) as u32).wrapping_mul(0x9e3779b1) ^ ((v * 139.0) as u32).wrapping_mul(0x85ebca77);
    let detail = ((grain_noise >> 9) & 7) as f32 - 3.0;
    let ridge = if grain < 0.096 { -16.0 } else { fiber * 27.0 };
    let luma = ridge + striation + detail + 6.0 * knot;
    let channel = |base: f32| (base + luma).clamp(0.0, 255.0) as u32;
    rgb(channel(63.0 - moss * 0.22), channel(47.0 + moss), channel(35.0 + moss * 0.30))
}
