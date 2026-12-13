use super::*;
use std::sync::OnceLock;

#[derive(Clone, Copy, Default)]
struct Light {
    lamp: [u8; 3],
    fire: u8,
    torch: u8,
    phase: u8,
}

impl Light {
    fn flickering(mut self, variation: f32) -> Self {
        if self.torch == 0 {
            return self;
        }
        let warm = f32::from(self.torch) * variation;
        self.lamp = std::array::from_fn(|i| {
            (f32::from(self.lamp[i]) * (0.45 + 0.40 * variation) + warm * [0.49, 0.28, 0.12][i])
                as u8
        });
        self
    }

    fn glow(self, fire_level: u32) -> u32 {
        let heat = u32::from(self.fire) * fire_level / 255;
        let [r, g, b] = self.lamp.map(u32::from);
        rgb(
            (r + heat).min(255),
            (g + heat * 43 / 100).min(255),
            (b + heat / 18).min(255),
        )
    }
}

fn fire_level(time: f32) -> u32 {
    (185.0 + (time * 7.7).sin() * 36.0 + (time * 13.9 + 0.9).sin() * 19.0) as u32
}

fn bake(chapter: Chapter, map: &Map) -> Vec<Light> {
    let (columns, rows) = chapter.extent();
    let lamp = match chapter {
        Chapter::BURROW => [69, 39, 19],
        Chapter::FOUNDRY => [64, 45, 26],
        Chapter::ROOTS => [30, 56, 30],
        Chapter::RELAY => [23, 45, 65],
        Chapter::VAULT => [34, 52, 61],
        Chapter::SPILLWAY => [52, 46, 26],
        Chapter::SURVEY => [54, 32, 63],
    };
    let mut field = vec![Light::default(); W * H];
    #[derive(PartialEq, Clone, Copy)]
    enum Source {
        Fire,
        Sconce,
        Instrument,
    }
    use Source::*;
    let mut emit = |x: i32, y: i32, dx: i32, dy: i32, source: Source| {
        let fire = source == Fire;
        let radius = if fire { 8 } else { 7 };
        let (sx, sy) = (x + dx, y + dy);
        if solid(map, sx, sy, true) {
            return;
        }
        let origin = point(
            sx as f32 + 0.5 - dx as f32 * 0.39,
            sy as f32 + 0.5 - dy as f32 * 0.39,
        );
        for py in (sy - radius).max(0)..=(sy + radius).min(rows as i32 - 1) {
            for px in (sx - radius).max(0)..=(sx + radius).min(columns as i32 - 1) {
                if solid(map, px, py, true) {
                    continue;
                }
                let target = point(px as f32 + 0.5, py as f32 + 0.5);
                let weight = 1.0 - super::distance(origin, target) / radius as f32;
                if weight <= 0.0 || !visible(map, origin, target, true) {
                    continue;
                }
                let falloff = weight * weight;
                let forward = ((target.x - origin.x) * dx as f32
                    + (target.y - origin.y) * dy as f32)
                    .max(0.0);
                let beam = falloff * (0.78 + 0.22 * (forward / 2.0).min(1.0));
                let cell = &mut field[py as usize * W + px as usize];
                if fire {
                    cell.fire = cell.fire.max((105.0 * falloff) as u8);
                } else {
                    let emitted = (74.0 * beam) as u8;
                    if source == Sconce && emitted > cell.torch {
                        cell.torch = emitted;
                        cell.phase = torches::phase(x, y);
                    }
                    for (channel, strength) in cell.lamp.iter_mut().zip(lamp) {
                        *channel = (*channel).max((strength as f32 * beam) as u8);
                    }
                }
            }
        }
    };
    for mount in torches::mounts(chapter) {
        emit(
            mount.tile.0,
            mount.tile.1,
            mount.facing.0,
            mount.facing.1,
            Sconce,
        );
    }
    for y in 1..rows - 1 {
        for x in 1..columns - 1 {
            let glow = map[y][x] == linear_campaign::PIER
                && matches!(
                    chapter,
                    Chapter::Burrow | Chapter::Foundry | Chapter::Survey
                );
            if map[y][x] == b'X' || glow {
                for (dx, dy) in [(0, -1), (-1, 0), (0, 1), (1, 0)] {
                    emit(
                        x as i32,
                        y as i32,
                        dx,
                        dy,
                        if !glow || chapter == Chapter::Foundry {
                            Fire
                        } else {
                            Sconce
                        },
                    );
                }
            }
        }
    }
    if !linear_campaign::reference_fixtures() {
        use linear_campaign::Feature;
        for face in &linear_campaign::mission(chapter).facades {
            let (dx, dy) = face.face;
            let (span, source) = match face.kind {
                Feature::Kiln => (-2..=2, Fire),
                Feature::Vista => (-2..=2, Sconce),
                Feature::Workshop if chapter == Chapter::Burrow => (-1..=0, Fire),
                Feature::Workshop => (-1..=0, Instrument),
                _ => continue,
            };
            for u in span {
                let (x, y) = face.tile(u, 0);
                emit(x as i32, y as i32, -dx as i32, -dy as i32, source);
            }
        }
    }
    field
}

// The light sources belong to the current layout. Interpolate the four corner
// contributions of a tile rather than stamping a rectangle of light onto it.
const STRIDE: usize = W + 1;
struct Corner {
    index: usize,
    source: Light,
}

fn corners(chapter: Chapter) -> &'static [Corner] {
    static CORNERS: [OnceLock<Vec<Corner>>; Chapter::COUNT] =
        [const { OnceLock::new() }; Chapter::COUNT];
    CORNERS[chapter.index()].get_or_init(|| {
        let map = chapter.layout();
        let field = bake(chapter, &map);
        let mut result = Vec::new();
        for y in 1..H {
            for x in 1..W {
                let mut total = [0u32; 5];
                let (mut strongest, mut phase, mut n) = (0, 0, 0);
                for (u, v) in [(x - 1, y - 1), (x, y - 1), (x - 1, y), (x, y)] {
                    if solid(&map, u as i32, v as i32, true) {
                        continue;
                    }
                    let light = field[v * W + u];
                    if light.torch > strongest {
                        strongest = light.torch;
                        phase = light.phase;
                    }
                    for (dst, src) in total
                        .iter_mut()
                        .zip(light.lamp.into_iter().chain([light.torch, light.fire]))
                    {
                        *dst += u32::from(src);
                    }
                    n += 1;
                }
                if n > 0 && total != [0; 5] {
                    let [r, g, b, torch, fire] = total.map(|sum| ((sum + n / 2) / n) as u8);
                    result.push(Corner {
                        index: y * STRIDE + x,
                        source: Light {
                            lamp: [r, g, b],
                            fire,
                            torch,
                            phase,
                        },
                    });
                }
            }
        }
        result
    })
}

#[derive(Default)]
pub(super) struct Illumination {
    chapter: Option<Chapter>,
    colors: Vec<u32>,
}

impl Illumination {
    pub fn update(&mut self, chapter: Chapter, time: f32, hearth_time: f32) {
        if self.chapter != Some(chapter) {
            self.colors.clear();
            self.colors.resize(STRIDE * (H + 1), 0);
            self.chapter = Some(chapter);
        }
        let fire = fire_level(if chapter == Chapter::Burrow {
            hearth_time
        } else {
            time
        });
        let phases: [f32; 256] = std::array::from_fn(|i| torches::flicker(time, i as u8));
        for corner in corners(chapter) {
            let source = corner.source;
            self.colors[corner.index] = source.flickering(phases[source.phase as usize]).glow(fire);
        }
    }

    #[inline]
    pub fn patch(&self, x: i32, y: i32) -> Patch {
        if self.colors.is_empty() || !(0..W as i32).contains(&x) || !(0..H as i32).contains(&y) {
            return Patch::default();
        }
        let i = y as usize * STRIDE + x as usize;
        let c = &self.colors;
        Patch([c[i], c[i + 1], c[i + STRIDE], c[i + STRIDE + 1]])
    }
}

#[derive(Clone, Copy, Default)]
pub(super) struct Patch([u32; 4]);

impl Patch {
    #[inline]
    pub fn sample(self, u: f32, v: f32) -> u32 {
        let [a, b, c, d] = self.0;
        if a == b && a == c && a == d {
            return a;
        }
        let u = (u * 256.0) as u32;
        let v = (v * 256.0) as u32;
        let mix = sectors::surfaces::mix;
        let u = u.min(256);
        mix(mix(a, b, u), mix(c, d, u), v.min(256))
    }
}

#[inline]
pub(super) fn illuminate(color: u32, glow: u32) -> u32 {
    if glow == 0 {
        return color;
    }
    let add = |shift: u32| (((color >> shift) & 255) + ((glow >> shift) & 255)).min(255);
    rgb(add(16), add(8), add(0))
}

// Ambient contrast for the extended campaign. Torch, forge and instrument
// light comes from the current rooms rather than old map coordinates.
pub(super) fn ambient(color: u32, _pos: Point, depth: f32, roof: bool) -> u32 {
    let base = if roof { 204.0 } else { 281.0 };
    let gain = (base / (1.0 + depth * 0.047)).max(109.0) as u32;
    let channel = |shift: u32| ((((color >> shift) & 255) * gain) >> 8).min(255);
    rgb(channel(16), channel(8), channel(0))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn light_is_continuous_across_shared_edges() {
        let a = Patch([0, 0x522414, 0, 0x123412]);
        let b = Patch([0x522414, 0, 0x123412, 0]);
        for v in [0.0, 0.2, 0.5, 0.9, 1.0] {
            assert_eq!(a.sample(1., v), b.sample(0., v));
        }
        assert_eq!(illuminate(0xfe8844, 0x244932), 0xffd176);
    }
}
