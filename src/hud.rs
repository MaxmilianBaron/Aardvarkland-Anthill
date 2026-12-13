use super::*;

pub(super) const HUD: i32 = 506;
pub(super) const STATUS_Y: i32 = 506;
const PORTRAIT_W: usize = 192;
const PORTRAIT_H: usize = 144;
const PORTRAIT_BYTES: usize = PORTRAIT_W * PORTRAIT_H * 4;
const LIVING_PORTRAITS: usize = 7;
const DEFEATED_PORTRAIT: usize = LIVING_PORTRAITS;
const PORTRAITS: &[u8; PORTRAIT_BYTES * (1 + LIVING_PORTRAITS * 5)] =
    include_bytes!("../assets/hud-aardvark-unified.bgra");
const BLEEDING: &[u8; PORTRAIT_BYTES * 4] = include_bytes!("../assets/hud-aardvark-bleeding.bgra");

const PORTRAIT_EMBER: (f32, f32) = (21.5, 113.5);

fn portrait_index(hp: u8) -> usize {
    match hp {
        0 => DEFEATED_PORTRAIT,
        86.. => 0,
        71..=85 => 1,
        56..=70 => 2,
        41..=55 => 3,
        26..=40 => 4,
        10..=25 => 5,
        1..=9 => 6,
    }
}

fn portrait_expression(tier: usize, reacting: bool, time: f32) -> (usize, bool) {
    if tier == DEFEATED_PORTRAIT {
        return (tier, false);
    }
    let first = LIVING_PORTRAITS + 1 + tier * 4;
    if reacting {
        return (first + 3, false);
    }
    let blink = (time + 1.15).rem_euclid(3.7);
    if blink < 0.18 {
        return (first + usize::from((0.045..0.135).contains(&blink)), false);
    }
    if (7.4..7.8).contains(&time.rem_euclid(8.9)) {
        return (first + 2, true);
    }
    (tier, false)
}
pub(super) fn rect_on(frame: &mut [u32], stride: usize, rows: usize, x: i32, y: i32, w: i32, h: i32, color: u32) {
    let start = x.max(0).min(stride as i32) as usize;
    let end = (x + w).max(0).min(stride as i32) as usize;
    if start >= end {
        return;
    }
    for row in y.max(0)..(y + h).min(rows as i32) {
        frame[row as usize * stride + start..row as usize * stride + end].fill(color);
    }
}
pub(super) fn rgb(r: u32, g: u32, b: u32) -> u32 {
    r << 16 | g << 8 | b
}

pub(super) fn draw_label_at(
    frame: &mut [u32],
    stride: usize,
    rows: usize,
    x: i32,
    y: i32,
    label: &str,
    scale: i32,
    color: u32,
) {
    let width = 6 * scale;
    let height = 8 * scale;
    for (offset, code) in label.bytes().enumerate() {
        if !(33..=126).contains(&code) {
            continue;
        }
        let glyph = (code as usize - 32) * STATUS_GLYPH_W * STATUS_GLYPH_H;
        for row in 0..height {
            let py = y + row;
            if !(0..rows as i32).contains(&py) {
                continue;
            }
            for col in 0..width {
                let px = x + offset as i32 * width + col;
                if !(0..stride as i32).contains(&px) {
                    continue;
                }
                let sx = (col * STATUS_GLYPH_W as i32 / width) as usize;
                let sy = (row * STATUS_GLYPH_H as i32 / height) as usize;
                let opacity = u32::from(STATUS_FONT[glyph + sy * STATUS_GLYPH_W + sx]);
                if opacity == 0 {
                    continue;
                }
                let pixel = &mut frame[py as usize * stride + px as usize];
                let mix = |shift: u32| {
                    (((color >> shift) & 255) * opacity + ((*pixel >> shift) & 255) * (255 - opacity) + 127) / 255
                };
                *pixel = rgb(mix(16), mix(8), mix(0));
            }
        }
    }
}
pub(super) const STATUS_GLYPH_W: usize = 6;
pub(super) const STATUS_GLYPH_H: usize = 8;
static STATUS_FONT: &[u8; 95 * STATUS_GLYPH_W * STATUS_GLYPH_H] = &aardvark_mono::atlas();

pub(super) struct StatusSurface<'a> {
    frame: &'a mut [u32],
    factor: usize,
}
impl StatusSurface<'_> {
    fn x(&self, x: i32) -> usize {
        x as usize * WIDTH * self.factor / 1056
    }
    fn y(&self, y: i32) -> usize {
        HUD as usize * self.factor + (y - STATUS_Y) as usize * (HEIGHT - HUD as usize) * self.factor / 88
    }
    fn width(&self) -> usize {
        WIDTH * self.factor
    }

    fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, color: u32) {
        let start = self.x(x);
        let end = self.x(x + w);
        let stride = self.width();
        for row in self.y(y)..self.y(y + h) {
            self.frame[row * stride + start..row * stride + end].fill(color);
        }
    }

    fn label(&mut self, x: i32, y: i32, text: &str, scale: i32, color: u32) {
        self.label_sized(x, y, text, (6 * scale, 8 * scale), color);
    }

    fn label_sized(&mut self, x: i32, y: i32, text: &str, (cell_width, cell_height): (i32, i32), color: u32) {
        let stride = self.width();
        let top = self.y(y);
        let height = self.y(y + cell_height) - top;
        for (i, code) in text.bytes().enumerate() {
            if !(33..=126).contains(&code) {
                continue;
            }
            let cell = x + i as i32 * cell_width;
            let left = self.x(cell);
            let width = self.x(cell + cell_width) - left;
            let glyph = (code as usize - 32) * STATUS_GLYPH_W * STATUS_GLYPH_H;
            for dy in 0..height {
                let source = glyph + (dy * STATUS_GLYPH_H / height) * STATUS_GLYPH_W;
                for dx in 0..width {
                    let alpha = u32::from(STATUS_FONT[source + dx * STATUS_GLYPH_W / width]);
                    let pixel = &mut self.frame[(top + dy) * stride + left + dx];
                    let mix = |shift: u32| {
                        (((color >> shift) & 255) * alpha + ((*pixel >> shift) & 255) * (255 - alpha) + 127) / 255
                    };
                    *pixel = rgb(mix(16), mix(8), mix(0));
                }
            }
        }
    }

    fn center(&mut self, center: i32, y: i32, text: &str, scale: i32, color: u32) {
        self.center_sized(center, y, text, (6 * scale, 8 * scale), color);
    }

    fn center_sized(&mut self, center: i32, y: i32, text: &str, size: (i32, i32), color: u32) {
        let visible_width = text.len() as i32 * size.0 - size.0 / STATUS_GLYPH_W as i32;
        let x = center - visible_width / 2;
        self.label_sized(x + 1, y + 2, text, size, 0x201a1b);
        self.label_sized(x, y, text, size, color);
    }

    fn portrait(&mut self, g: &Game, left: i32) {
        let dead = g.loadout.hp == 0;
        let hurt = (g.feedback.hurt / 0.22).clamp(0.0, 1.0);
        let reacting = g.feedback.portrait_hurt > 0.0;
        let tier = portrait_index(g.loadout.hp);
        let (pose, drawing) = portrait_expression(tier, reacting, g.hearth_time());
        let sprite = &PORTRAITS[pose * PORTRAIT_BYTES..(pose + 1) * PORTRAIT_BYTES];
        let bleeding = (dead || tier == LIVING_PORTRAITS - 1).then(|| {
            let phase = if dead { 3 } else { (g.hearth_time() * 4.0) as usize % 3 };
            &BLEEDING[phase * PORTRAIT_BYTES..(phase + 1) * PORTRAIT_BYTES]
        });
        self.rect(left, STATUS_Y, 120, 88, 0x261815);
        self.rect(left + 1, STATUS_Y + 1, 118, 86, if dead || reacting { 0xa34b46 } else { 0x9a6346 });
        self.rect(left + 2, STATUS_Y + 2, 116, 84, if dead { 0x21151d } else { 0x342322 });
        let stride = self.width();
        let right = self.x(left + 118);
        let left = self.x(left + 2);
        let top = self.y(STATUS_Y + 2);
        let width = right - left;
        let height = self.y(STATUS_Y + 86) - top;
        let shift_x = if dead { 0.0 } else { 3.0 * g.feedback.hurt_side * hurt };
        let shift_y = if dead {
            let fall = (g.feedback.death_age / 0.30).clamp(0.0, 1.0);
            12.0 * fall * fall
        } else {
            2.0 * hurt
        };
        let scale_x = PORTRAIT_W as f32 / width as f32;
        let scale_y = PORTRAIT_H as f32 / height as f32;
        for dy in 0..height {
            for dx in 0..width {
                let sx = dx as f32 * scale_x - shift_x;
                let sy = dy as f32 * scale_y - shift_y;
                if !(0.0..PORTRAIT_W as f32).contains(&sx) || !(0.0..PORTRAIT_H as f32).contains(&sy) {
                    continue;
                }
                let source = (sy as usize * PORTRAIT_W + sx as usize) * 4;
                let pixel = &mut self.frame[(top + dy) * stride + left + dx];
                let composite = |pixel: &mut u32, layer: &[u8], alpha: u32| {
                    if alpha == 0 {
                        return;
                    }
                    let blend = |channel: usize, shift: u32| {
                        let base = (*pixel >> shift) & 255;
                        (u32::from(layer[source + channel]) * alpha + base * (255 - alpha) + 127) / 255
                    };
                    *pixel = rgb(blend(2, 16), blend(1, 8), blend(0, 0));
                };
                composite(pixel, sprite, u32::from(render::sprite_alpha(sprite[source + 3])));
                if let Some(layer) = bleeding {
                    composite(pixel, layer, u32::from(layer[source + 3]));
                }
            }
        }
        if !dead {
            let (ember_x, ember_y) = PORTRAIT_EMBER;
            let tip_x = (ember_x + shift_x) / scale_x;
            let tip_y = (ember_y + shift_y) / scale_y;
            self.cigar_smoke(left, top, width, height, tip_x, tip_y, g.hearth_time(), drawing);
        }
    }

    fn cigar_smoke(
        &mut self,
        left: usize,
        top: usize,
        width: usize,
        height: usize,
        tip_x: f32,
        tip_y: f32,
        time: f32,
        drawing: bool,
    ) {
        let scale = self.factor as f32;
        let stride = self.width();
        for offset in [0.0, 0.5] {
            let age = (time * 0.68 + 0.22 + offset).fract();
            let x = tip_x + scale * (-age * 5.0 - (age * 4.6).sin() * 1.3);
            let y = tip_y - scale * (1.0 + age * 15.0);
            let radius = scale * (0.8 + age * 1.65);
            let opacity = (if drawing { 0.52 } else { 0.34 }) * (1.0 - age) * (age * 7.0).min(1.0);
            for row in ((y - radius).floor() as i32).max(0)..((y + radius).ceil() as i32).min(height as i32) {
                for col in ((x - radius).floor() as i32).max(0)..((x + radius).ceil() as i32).min(width as i32) {
                    let distance =
                        ((col as f32 + 0.5 - x) / radius).powi(2) + ((row as f32 + 0.5 - y) / radius).powi(2);
                    let alpha = opacity * (1.0 - distance).max(0.0);
                    let pixel = &mut self.frame[(top + row as usize) * stride + left + col as usize];
                    let mix = |shift: u32, gray: f32| {
                        let base = ((*pixel >> shift) & 255) as f32;
                        (base + (gray - base) * alpha).round() as u32
                    };
                    *pixel = rgb(mix(16, 190.0), mix(8, 181.0), mix(0, 177.0));
                }
            }
        }
    }

    fn falling_cigar(&mut self, age: f32) {
        if age >= 0.43 {
            return;
        }
        let (ember_x, ember_y) = PORTRAIT_EMBER;
        let x = 470.0 + ember_x * 116.0 / PORTRAIT_W as f32 - age * 13.0;
        let y = STATUS_Y as f32 + 2.0 + ember_y * 84.0 / PORTRAIT_H as f32 + 89.0 * age * age + age * 12.0;
        let angle = -0.75 + age * 5.7;
        let (sin, cos) = angle.sin_cos();
        for n in 0..7 {
            let t = n as f32;
            let row = (y + sin * t) as i32;
            if row >= STATUS_Y + 86 {
                continue;
            }
            self.rect(
                (x + cos * t) as i32,
                row,
                2,
                2,
                match n {
                    0 => 0xffa245,
                    1 => 0xb95d26,
                    2 => 0x867169,
                    _ => 0x754a35,
                },
            );
        }
    }

    fn plate(&mut self, x: i32, w: i32, dark: bool) {
        let stride = self.width();
        let left = self.x(x);
        let width = self.x(x + w) - left;
        let top = self.y(STATUS_Y);
        let height = self.y(STATUS_Y + 88) - top;
        let factor = self.factor as i32;
        for y in 0..height as i32 {
            for column in 0..width as i32 {
                let px = left + column as usize;
                let hash = (px as u32).wrapping_mul(0x9e3779b1) ^ (y as u32).wrapping_mul(0x85ebca77);
                let grit = ((hash ^ (hash >> 15)) & 7) as i32 - 3;
                let strata = ((px as f32 / factor as f32 * 0.069).sin() * 1.7
                    + ((y as f32 * 0.23 + px as f32 * 0.037) / factor as f32).sin() * 2.2)
                    as i32;
                let edge = column.min(width as i32 - 1 - column).min(y).min(height as i32 - 1 - y) / factor;
                let bevel = match edge {
                    0 => -26,
                    1 => {
                        if y < 4 * factor || column < 4 * factor {
                            18
                        } else {
                            -14
                        }
                    }
                    2..=3 => 7,
                    4 => -12,
                    _ => 0,
                };
                let separator =
                    if y == 60 * factor && column >= 8 * factor && column < width as i32 - 8 * factor { -9 } else { 0 };
                let pores = if hash % 71 == 0 { -6 } else { 0 };
                let variation = grit + strata + bevel + separator + pores + (height as i32 / 2 - y) / (10 * factor);
                let channel = |base: i32| (base + variation).max(0) as u32;
                self.frame[(top + y as usize) * stride + px] = if dark {
                    rgb(channel(73), channel(41), channel(29))
                } else {
                    rgb(channel(95), channel(55), channel(39))
                };
            }
        }
    }
}

pub(super) fn hud_center_at(
    frame: &mut [u32],
    stride: usize,
    rows: usize,
    center: i32,
    y: i32,
    text: &str,
    scale: i32,
    color: u32,
) {
    let x = center - ((text.len() as i32 * 6 - 1) * scale) / 2;
    let factor = (stride / WIDTH) as i32;
    draw_label_at(frame, stride, rows, x + factor, y + 2 * factor, text, scale, 0x201a1b);
    draw_label_at(frame, stride, rows, x, y, text, scale, color);
}

pub(super) fn render_status(frame: &mut [u32], g: &Game, dark: bool, factor: usize, settings: &settings::Settings) {
    static PLATES: [std::sync::OnceLock<Vec<u32>>; 4] = [const { std::sync::OnceLock::new() }; 4];
    let start = HUD as usize * WIDTH * factor * factor;
    let base = PLATES[usize::from(factor == 3) * 2 + usize::from(dark)].get_or_init(|| {
        let mut pixels = vec![0; WIDTH * HEIGHT * factor * factor];
        let mut surface = StatusSurface { frame: &mut pixels, factor };
        for (x, w) in [(0, 146), (146, 159), (305, 163), (468, 120), (588, 153), (741, 165), (906, 150)] {
            surface.plate(x, w, dark);
        }
        pixels.split_off(start)
    });
    frame[start..].copy_from_slice(base);
    let mut surface = StatusSurface { frame, factor };
    let weapon = g.loadout.tool.definition();
    let (count, ammo_label) = match weapon.ammo {
        crate::weapons::Ammo::None => ("-".to_owned(), "Melee"),
        crate::weapons::Ammo::Cells => (g.loadout.ammo.to_string(), "Cells"),
        crate::weapons::Ammo::Rivets => (g.loadout.rivets.to_string(), "Rivets"),
    };
    let hp = format!("{}%", g.loadout.hp);
    surface.center_sized(73, STATUS_Y + 14, &count, (33, 44), 0xffde69);
    surface.center_sized(225, STATUS_Y + 14, &hp, (33, 44), if g.loadout.hp <= 25 { 0x8dd16b } else { 0xa8f28c });
    surface.center(73, STATUS_Y + 65, ammo_label, 2, 0xe2d6c3);
    surface.center(225, STATUS_Y + 65, "Health", 2, 0xe2d6c3);

    let slots = g.loadout.owned_tools().count();
    let (columns, width, height, gap, top, scale) = match slots {
        0..=2 => (slots as i32, 36, 37, 20, 16, 3),
        3 => (3, 36, 37, 9, 16, 3),
        _ => {
            let columns = slots.div_ceil(2) as i32;
            (columns, (152 / columns - 8).min(44), 25, 8, 5, 2)
        }
    };
    let left = 386 - (columns * (width + gap) - gap) / 2;
    for (index, tool) in g.loadout.owned_tools().enumerate() {
        let x = left + (index as i32 % columns) * (width + gap);
        let y = top + (index as i32 / columns) * (height + 3);
        let empty = !g.has_ammo(tool);
        let key = settings::gear_key_name(settings.key(tool.definition().binding));
        let top = STATUS_Y + y;
        let selected = g.loadout.tool == tool;
        surface.rect(x, top, width, height, 0x35211d);
        surface.rect(
            x + 2,
            top + 2,
            width - 4,
            height - 4,
            if empty {
                0xa52d30
            } else if selected {
                0xa16242
            } else {
                0x65402f
            },
        );
        let cell_width = (6 * scale).min((width - 6) / key.len() as i32);
        surface.center_sized(
            x + width / 2,
            top + (height - 8 * scale) / 2,
            &key,
            (cell_width, 8 * scale),
            if selected { 0xffdf8b } else { 0xdad1c0 },
        );
    }
    surface.center(386, STATUS_Y + 65, "Gear", 2, 0xe2d6c3);

    surface.portrait(g, 468);
    if g.loadout.hp == 0 {
        surface.falling_cigar(g.feedback.death_age);
    }

    let weapon_label = if g.loadout.tool == Tool::Riveter && g.loadout.guided_riveter {
        "RIVETER +"
    } else if g.loadout.tool == Tool::Repeater && g.loadout.tuned_repeater {
        "REPEATER +"
    } else if g.loadout.tool == Tool::Resonator && g.loadout.focused_resonator {
        "RESONATOR +"
    } else {
        weapon.name
    };
    surface.center(823, STATUS_Y + 36, weapon_label, 2, 0xffd797);
    surface.center(981, STATUS_Y + 19, g.chapter.definition().exit.status, 2, 0xe6d6c4);
    let state = if g.door_open() { "OPEN" } else { "SEALED" };
    let signal = if g.core || g.door_open() { 0x90dcb2 } else { 0xffc478 };
    surface.rect(928, STATUS_Y + 48, 8, 8, signal);
    surface.label(942, STATUS_Y + 44, state, 2, signal);
    let armor = format!("{}%", g.loadout.armor);
    surface.center_sized(664, STATUS_Y + 14, &armor, (28, 37), 0x83bbff);
    surface.center(664, STATUS_Y + 65, if g.loadout.repair_plate { "Armor +1" } else { "Armor" }, 2, 0xe2d6c3);
}

pub(super) fn render_rest_status(frame: &mut [u32], g: &Game, factor: usize, key: &str) {
    let mut surface = StatusSurface { frame, factor };
    let prompt = format!("Continue - {key}");
    let x = (1056 - (120 + 16 + prompt.len() as i32 * 12)) / 2;
    surface.portrait(g, x);
    surface.label(x + 137, STATUS_Y + 39, &prompt, 2, 0x201713);
    surface.label(x + 136, STATUS_Y + 37, &prompt, 2, 0xf2d5ae);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_owned_bindings_are_centered_in_gear() {
        let mut game = Chapter::Burrow.begin(None);
        game.loadout = crate::weapons::PlayerLoadout::new();
        let mut frame = vec![0; WIDTH * HEIGHT];
        let slots = |frame: &[u32]| {
            let row = (STATUS_Y as usize + 16) * WIDTH;
            (314..458).filter(|&x| frame[row + x] == 0x35211d && frame[row + x - 1] != 0x35211d).collect::<Vec<_>>()
        };
        let mut config = settings::Settings::default();
        render_status(&mut frame, &game, true, 1, &config);
        assert_eq!(slots(&frame), vec![368]);
        let before = frame.clone();
        config.rebind(settings::Action::Resonator, b'Q');
        render_status(&mut frame, &game, true, 1, &config);
        assert_eq!(&before[..], &frame[..]);
        game.loadout.grant(Tool::Repeater);
        render_status(&mut frame, &game, true, 1, &config);
        assert_eq!(slots(&frame), vec![340, 396]);
    }

    #[test]
    fn four_weapon_slots_stay_in_the_gear_panel() {
        let mut game = Chapter::Spillway.begin(None);
        game.loadout.grant(Tool::Riveter);
        let mut before = vec![0; WIDTH * HEIGHT];
        let mut after = vec![0; WIDTH * HEIGHT];
        render_status(&mut before, &game, true, 1, &settings::Settings::default());
        game.loadout.grant(Tool::Repeater);
        render_status(&mut after, &game, true, 1, &settings::Settings::default());
        for y in STATUS_Y as usize..HEIGHT {
            let row = y * WIDTH;
            assert_eq!(before[row..row + 305], after[row..row + 305]);
            assert_eq!(before[row + 468..row + WIDTH], after[row + 468..row + WIDTH]);
        }
        for (x, y) in [(338, 5), (390, 5), (338, 33), (390, 33)] {
            assert_eq!(after[(STATUS_Y as usize + y) * WIDTH + x], 0x35211d);
        }
    }

    #[test]
    fn rebound_slots_show_the_selected_key_and_empty_shared_ammo() {
        let mut game = Chapter::Burrow.begin(None);
        game.loadout.grant(Tool::Resonator);
        game.loadout.grant(Tool::Repeater);
        game.loadout.grant(Tool::Riveter);
        game.loadout.rivets = 4;
        let mut before = vec![0; WIDTH * HEIGHT];
        let mut after = vec![0; WIDTH * HEIGHT];
        let mut config = settings::Settings::default();
        render_status(&mut before, &game, true, 1, &config);
        config.rebind(settings::Action::Resonator, b'Q');
        render_status(&mut after, &game, true, 1, &config);
        let pixel = |x: usize, y: usize| (STATUS_Y as usize + y) * WIDTH + x;
        assert_eq!(after[pixel(392, 7)], 0xa52d30);
        assert_eq!(after[pixel(392, 35)], 0xa52d30);
        assert_eq!(after[pixel(340, 35)], 0x65402f);
        assert!((10..24).any(|y| (402..421).any(|x| before[pixel(x, y)] != after[pixel(x, y)])));
    }
}
pub(super) fn ui_rect(frame: &mut [u32], factor: usize, x: i32, y: i32, w: i32, h: i32, color: u32) {
    let scale = factor as i32;
    rect_on(frame, WIDTH * factor, HEIGHT * factor, x * scale, y * scale, w * scale, h * scale, color);
}
pub(super) fn ui_label(frame: &mut [u32], factor: usize, x: i32, y: i32, text: &str, scale: i32, color: u32) {
    let unit = factor as i32;
    draw_label_at(frame, WIDTH * factor, HEIGHT * factor, x * unit, y * unit, text, scale * unit, color);
}
pub(super) fn ui_center(frame: &mut [u32], factor: usize, x: i32, y: i32, text: &str, scale: i32, color: u32) {
    let unit = factor as i32;
    hud_center_at(frame, WIDTH * factor, HEIGHT * factor, x * unit, y * unit, text, scale * unit, color);
}

fn result_number(frame: &mut [u32], factor: usize, left: i32, right: i32, y: i32, text: &str) {
    let cells = text.len() as i32 * 6;
    let scale = ((right - left) / cells).clamp(1, 3);
    let start = right - cells * scale;
    let top = y + (3 - scale) * 4;
    ui_label(frame, factor, start + 1, top + 2, text, scale, 0x201a1b);
    ui_label(frame, factor, start, top, text, scale, 0xfbc58e);
}

pub(super) fn render_results(frame: &mut [u32], g: &Game, factor: usize) {
    for pixel in frame.iter_mut().take(HUD as usize * WIDTH * factor * factor) {
        *pixel = (*pixel & 0x00fcfcfc) >> 2;
    }
    let cx = WIDTH as i32 / 2;
    let cy = HUD / 2;
    let x = cx - 231;
    let top = cy - 165;
    ui_rect(frame, factor, x, top, 462, 330, 0x603c2b);
    ui_rect(frame, factor, x + 3, top + 3, 456, 324, 0x251a19);
    ui_center(frame, factor, cx, top + 26, g.chapter.title(), 4, 0xffca87);
    let status = if g.complete_clear() { "100% CLEAR" } else { g.chapter.definition().exit.results };
    ui_center(frame, factor, cx, top + 68, status, 3, 0x9fe0bb);
    let progress = (g.results_age / 0.85).clamp(0.0, 1.0);
    let counted = |n: usize| (n as f32 * progress).floor() as usize;
    for (i, (caption, found, total)) in [
        ("KILLS", g.kills(), g.chapter.foes()),
        ("ITEMS", g.items(), g.chapter.item_total()),
        ("SECRET", g.secrets(), g.chapter.definition().secrets.len()),
    ]
    .into_iter()
    .enumerate()
    {
        if total == 0 {
            continue;
        }
        let y = top + 108 + i as i32 * 36;
        let found = counted(found);
        ui_rect(frame, factor, x + 30, y - 4, 402, 30, 0x382722);
        ui_label(frame, factor, x + 49, y, caption, 3, 0xf1cfa9);
        result_number(frame, factor, x + 169, x + 334, y, &format!("{found} / {total}"));
        result_number(frame, factor, x + 350, x + 422, y, &format!("{}%", found * 100 / total));
    }
    for (i, (label, seconds)) in
        [("TIME", g.time as u32), ("PAR", g.chapter.par()), ("TOTAL", (g.episode_time + g.time) as u32)]
            .into_iter()
            .enumerate()
    {
        let middle = x + 97 + i as i32 * 134;
        let elapsed = counted(seconds as usize);
        ui_center(frame, factor, middle, top + 222, label, 2, 0xdfbb98);
        ui_center(frame, factor, middle, top + 242, &format!("{:02}:{:02}", elapsed / 60, elapsed % 60), 3, 0xffd5a5);
    }
    ui_center(frame, factor, cx, top + 294, "Space - Continue", 2, 0xc3a88d);
}
