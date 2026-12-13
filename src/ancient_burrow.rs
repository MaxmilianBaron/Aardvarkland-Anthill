use super::*;

pub(super) const ORIGIN_LEFT: usize = 3;
pub(super) const ORIGIN_ROOF: f32 = 2.18;
const BREACH_SPAN: usize = 3;
const FORUM_RELIEF: u8 = 0x80;
const BALCONY_RELIEF: u8 = 0x81;
const TONGS_RELIEF: u8 = 0x82;
const HAMMER_RELIEF: u8 = 0x83;
const SEED_RELIEF: u8 = 0x84;
const ROOTS_RELIEF: u8 = 0x85;
const BELL_RELIEF: u8 = 0x86;
const CORE_RELIEF: u8 = 0x87;
const SLUICE_RELIEF: u8 = 0x88;
const NOTEBOOK_RELIEF: u8 = 0x89;
const PLUMB_RELIEF: u8 = 0x8a;
const ROSETTE_RELIEF: u8 = 0x8b;

#[derive(Clone, Copy)]
enum Side {
    North,
    East,
    South,
    West,
}

impl Side {
    fn normal(self) -> (i32, i32) {
        match self {
            Self::North => (0, -1),
            Self::East => (1, 0),
            Self::South => (0, 1),
            Self::West => (-1, 0),
        }
    }
}

pub(super) struct ReliefPanel {
    tag: u8,
    start: (i32, i32),
    width: i32,
    front: Side,
}

const fn panel(tag: u8, start: (i32, i32), width: i32, front: Side) -> ReliefPanel {
    ReliefPanel { tag, start, width, front }
}

pub(super) fn reliefs(chapter: Chapter) -> &'static [ReliefPanel] {
    use Side::*;
    match chapter {
        Chapter::Burrow => {
            const {
                &[
                    panel(b'i', (17, 37), 2, South), // Stonecutters' Cloister
                    panel(b't', (28, 44), 3, South), // Forum entrance
                    panel(b'u', (14, 56), 2, North), // Stonecutters' workshop
                    panel(FORUM_RELIEF, (25, 58), 3, North),
                    panel(BALCONY_RELIEF, (40, 60), 3, North),
                ]
            }
        }
        Chapter::Foundry => {
            const {
                &[
                    panel(b'y', (47, 77), 3, West),
                    panel(b'x', (36, 78), 3, South),
                    panel(TONGS_RELIEF, (59, 89), 3, North),
                    panel(HAMMER_RELIEF, (87, 95), 3, West),
                ]
            }
        }
        Chapter::Roots => {
            const {
                &[
                    panel(b'H', (48, 48), 3, North), // Main junction near the Seed Cradle
                    panel(b'v', (17, 72), 3, East),
                    panel(SEED_RELIEF, (24, 90), 3, East),
                    panel(ROOTS_RELIEF, (57, 87), 3, North),
                ]
            }
        }
        Chapter::Relay => const { &[panel(BELL_RELIEF, (30, 72), 3, South)] },
        Chapter::Vault => const { &[panel(CORE_RELIEF, (204, 61), 3, South)] },
        Chapter::Spillway => const { &[panel(SLUICE_RELIEF, (119, 28), 3, West)] },
        Chapter::Survey => {
            const {
                &[
                    panel(b'z', (33, 72), 2, East),
                    panel(NOTEBOOK_RELIEF, (53, 74), 3, East),
                    panel(PLUMB_RELIEF, (80, 87), 3, West),
                    panel(ROSETTE_RELIEF, (70, 101), 3, North),
                ]
            }
        }
    }
}

pub(super) fn relief_on_face(chapter: Chapter, hit: Hit, dx: f32, dy: f32) -> Option<(u8, f32)> {
    linear_campaign::mission(chapter).reliefs.iter().find_map(|panel| {
        let (nx, ny) = panel.front.normal();
        let vertical_wall = nx != 0;
        if vertical_wall != hit.side || dx * nx as f32 + dy * ny as f32 >= 0.0 {
            return None;
        }
        let (plane, offset, along) = if vertical_wall {
            (hit.x == panel.start.0, hit.y - panel.start.1, hit.along - panel.start.1 as f32)
        } else {
            (hit.y == panel.start.1, hit.x - panel.start.0, hit.along - panel.start.0 as f32)
        };
        if !plane || !(0..panel.width).contains(&offset) {
            return None;
        }
        let u = (along / panel.width as f32).clamp(0.0, 1.0);
        Some((panel.tag, if nx > 0 || ny < 0 { 1.0 - u } else { u }))
    })
}

impl ReliefPanel {
    pub(super) fn along_wall(&self, tiles: &world::Tiles, x: usize, y: usize) -> Option<Self> {
        [Side::North, Side::South, Side::East, Side::West]
            .into_iter()
            .map(|front| panel(self.tag, (x as i32, y as i32), self.width, front))
            .find(|candidate| candidate.fits_room_wall(tiles))
    }

    pub(super) fn fits_room_wall(&self, tiles: &world::Tiles) -> bool {
        let (x, y) = self.start;
        let (nx, ny) = self.front.normal();
        (0..self.width).all(|offset| {
            let wall_x = (x + offset * i32::from(ny != 0)) as usize;
            let wall_y = (y + offset * i32::from(nx != 0)) as usize;
            tiles[wall_y][wall_x] == b'#' && tiles[(wall_y as i32 + ny) as usize][(wall_x as i32 + nx) as usize] == b'.'
        })
    }
}

const WALL_EDGE: usize = 192;
type WallAtlas = [u8; WALL_EDGE * WALL_EDGE * 8 * 4];
const WALLS: &WallAtlas = include_bytes!("../assets/ancient-burrow-walls.bgra");
const MONUMENTS: &WallAtlas = include_bytes!("../assets/libertarian-monuments.bgra");
const LOCAL_RELIEFS: &[u8; WALL_EDGE * WALL_EDGE * 12 * 4] =
    include_bytes!("../assets/ancient-burrow-local-reliefs.bgra");

pub(super) fn aardvark_relief(u: f32, v: f32) -> u32 {
    atlas_color(MONUMENTS, 3, u, v)
}

pub(super) fn inscription(tag: u8) -> Option<(&'static str, &'static str)> {
    Some(match tag {
        b'i' => ("The First Burrow", "The first diggers laid the foundations of Libertaria here."),
        b't' => ("Freedom", "The builders left the arch open to all."),
        b'u' => ("Creativity", "They found a new shape in an uncut stone."),
        b'v' => ("Self-Reliance", "Plant before the season turns."),
        b'x' => ("Enterprise", "The market grew one exchange at a time."),
        b'y' => ("Ingenuity", "Milo drew heat from moonlight."),
        b'z' => ("Art", "A chisel gave the forum a face."),
        b'H' => ("The Council Tree", "Elara heard the ancestors in its roots."),
        FORUM_RELIEF => ("The Forum of Voices", "The lowest seat had the same right to speak."),
        BALCONY_RELIEF => ("Founders' Balcony", "The carved rail looks over the old gathering hall."),
        TONGS_RELIEF => ("The Foundry Tongs", "The smiths carried hot iron to the quench."),
        HAMMER_RELIEF => ("The Quench-Court Hammer", "One strike told the apprentices when to begin."),
        SEED_RELIEF => ("The First Seed", "The rootkeepers saved a seed from every harvest."),
        ROOTS_RELIEF => ("The Root Canopy", "The old roots hold the vault above the walk."),
        BELL_RELIEF => ("The Echo Bell", "One strike carried between the relay terraces."),
        CORE_RELIEF => ("The Amber Core", "The vault kept the old signal alive."),
        SLUICE_RELIEF => ("The Spillway Gate", "The keepers opened it when the river rose."),
        NOTEBOOK_RELIEF => ("The Field Notebook", "Elara recorded every passage she found."),
        PLUMB_RELIEF => ("The Surveyor's Plumb Line", "A weighted line gave Elara a true vertical."),
        ROSETTE_RELIEF => ("The Mason's Rosette", "A small mark left by the tablet carvers."),
        _ => return None,
    })
}

pub(super) fn wall(tag: u8, u: f32, v: f32) -> u32 {
    let (atlas, panel): (&[u8], usize) = match tag {
        FORUM_RELIEF..=ROSETTE_RELIEF => (LOCAL_RELIEFS, usize::from(tag - FORUM_RELIEF)),
        b't'..=b'v' | b'x'..=b'z' => (MONUMENTS, usize::from(tag - b't')),
        b'H' => (MONUMENTS, 7),
        b'h' => (WALLS, 0),
        b'i' => (WALLS, 1),
        b'm' => (WALLS, 2),
        b'l' => (WALLS, 3),
        b'o' => (WALLS, 4),
        b'p' => (WALLS, 5),
        b'q' => (WALLS, 6),
        _ => unreachable!("unknown Ancient Burrow carving"),
    };
    atlas_color(atlas, panel, u, v)
}

fn atlas_color(atlas: &[u8], panel: usize, u: f32, v: f32) -> u32 {
    atlas_sample(atlas, panel, u, v, WALL_EDGE)
}

#[inline]
fn atlas_sample(atlas: &[u8], panel: usize, u: f32, v: f32, edge: usize) -> u32 {
    let pixel = |coord: f32| ((coord * edge as f32) as usize).min(edge - 1);
    let x = panel % 4 * edge + pixel(u);
    let y = panel / 4 * edge + pixel(v);
    let at = (y * 4 * edge + x) * 4;
    rgb(atlas[at + 2].into(), atlas[at + 1].into(), atlas[at].into())
}

pub(super) fn masonry(chapter: Chapter, along: f32, z: f32, dressed: bool, depth: f32) -> u32 {
    static MIPS: std::sync::OnceLock<crate::mipmap::Pyramid> = std::sync::OnceLock::new();
    const STONE: &WallAtlas = include_bytes!("../assets/libertaria-masonry.bgra");
    let tile = if dressed { 7 } else { chapter.spec().masonry };
    let u = repeat(along * 0.62);
    let v = repeat(1.0 - z * 0.62);
    // Keep individual stones sharp up close. Fade to filtered detail over
    // a short distance band so the grout does not sparkle during motion.
    if depth <= 6.0 {
        return atlas_color(STONE, tile, u, v);
    }
    let mips = MIPS.get_or_init(|| crate::mipmap::Pyramid::new(STONE, WALL_EDGE * 4, 3, None));
    let (shift, start) = if depth < 12.0 {
        (1, 6.0)
    } else if depth < 24.0 {
        (2, 12.0)
    } else {
        (3, 24.0)
    };
    let sample = |lod| atlas_sample(mips.level(lod), tile, u, v, WALL_EDGE >> lod);
    let far = sample(shift);
    if depth >= start * 1.25 {
        return far;
    }
    let near = if shift == 1 { atlas_color(STONE, tile, u, v) } else { sample(shift - 1) };
    sectors::surfaces::mix(near, far, ((depth - start) * 1024.0 / start) as u32)
}

pub(super) fn paving(chapter: Chapter, x: f32, y: f32, roof: bool, depth: f32) -> u32 {
    use std::sync::OnceLock;
    static MIPS: OnceLock<crate::mipmap::Pyramid> = OnceLock::new();
    const PAVING: &WallAtlas = include_bytes!("../assets/libertaria-paving.bgra");
    let tile = if roof { 7 } else { chapter.spec().masonry };
    let scale = if roof { 0.57 } else { 0.68 };
    // At grazing angles a pixel covers several courses of stone along the ray.
    let u = repeat(x * scale);
    let v = repeat(y * scale);
    if depth < 2.4 {
        return atlas_color(PAVING, tile, u, v);
    }
    let shift = if depth < 3.9 {
        1
    } else if depth < 6.4 {
        2
    } else if depth < 10.5 {
        3
    } else {
        4
    };
    let mips = MIPS.get_or_init(|| crate::mipmap::Pyramid::new(PAVING, WALL_EDGE * 4, 4, None));
    atlas_sample(mips.level(shift), tile, u, v, WALL_EDGE >> shift)
}

fn repeat(coordinate: f32) -> f32 {
    let period = coordinate - (coordinate * 0.5).floor() * 2.0;
    period.min(2.0 - period)
}

pub(super) fn breach_normalized(u: f32, v: f32) -> u32 {
    const WIDTH: usize = WALL_EDGE * BREACH_SPAN;
    const HEIGHT: usize = 480;
    const IMAGE: &[u8; WIDTH * HEIGHT * 4] = include_bytes!("../assets/colony-breach.bgra");
    let x = ((u * WIDTH as f32) as usize).min(WIDTH - 1);
    let y = ((v * HEIGHT as f32) as usize).min(HEIGHT - 1);
    let at = (y * WIDTH + x) * 4;
    rgb(IMAGE[at + 2].into(), IMAGE[at + 1].into(), IMAGE[at].into())
}
pub(super) fn origin_gate(along: f32, height: f32) -> u32 {
    const WIDTH: usize = 3 * WALL_EDGE;
    const HEIGHT: usize = 416;
    const IMAGE: &[u8; WIDTH * HEIGHT * 4] = include_bytes!("../assets/gate-of-origin.bgra");
    let x = (((along - ORIGIN_LEFT as f32) * WALL_EDGE as f32) as usize).min(WIDTH - 1);
    let y = (((1.0 - height / ORIGIN_ROOF) * HEIGHT as f32) as usize).min(HEIGHT - 1);
    let at = (y * WIDTH + x) * 4;
    rgb(IMAGE[at + 2].into(), IMAGE[at + 1].into(), IMAGE[at].into())
}
