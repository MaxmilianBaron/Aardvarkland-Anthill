use super::*;
use std::collections::VecDeque;
use std::sync::OnceLock;

pub(crate) mod surfaces;
pub(super) fn plan(chapter: Chapter) -> &'static Plan {
    &linear_campaign::mission(chapter).plan
}

pub(super) const NAMES: [&str; 4] = ["Grey Zone", "GREEN SECTOR", "YELLOW SECTOR", "RED SECTOR"];
pub(super) const COLORS: [u32; 4] = [0xadb5bc, 0x7be6a4, 0xf6d577, 0xf9776d];
pub(super) const IDENTIFIERS: [&str; 3] = ["1", "2", "3"];
pub(super) const GATES: [u8; 3] = [b'@', b'%', b'&'];
pub(super) const PANELS: [u8; 3] = [b'+', b'=', b'*'];

pub(super) struct Link {
    pub destination: &'static str,
    pub panel: (usize, usize),
    pub stand: Point,
    pub(super) gate_groups: &'static [&'static [(usize, usize)]],
}

impl Link {
    pub(super) fn gate_tiles(&self) -> impl Iterator<Item = (usize, usize)> + '_ {
        self.gate_groups.iter().flat_map(|group| group.iter().copied())
    }

    pub(super) fn faces_panel(&self, hit: Hit, dx: f32, dy: f32) -> bool {
        faces_panel(self.panel, self.stand, hit, dx, dy)
    }
}

fn faces_panel(panel: (usize, usize), stand: Point, hit: Hit, dx: f32, dy: f32) -> bool {
    if (hit.x as usize, hit.y as usize) != panel {
        return false;
    }
    let panel_x = panel.0 as f32 + 0.5;
    let panel_y = panel.1 as f32 + 0.5;
    let along_x = stand.x != panel_x;
    hit.side == along_x && if along_x { dx * (panel_x - stand.x) > 0.0 } else { dy * (panel_y - stand.y) > 0.0 }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum GateState {
    Locked,
    Ready,
    Opening,
    Open,
}

pub(super) fn gate_state(progress: [f32; 3], index: usize) -> GateState {
    if progress[index] >= OPEN_TIME {
        GateState::Open
    } else if progress[index] > 0.0 {
        GateState::Opening
    } else if progress[..index].iter().all(|&phase| phase >= OPEN_TIME) {
        GateState::Ready
    } else {
        GateState::Locked
    }
}

pub(super) struct Terminal {
    pub panel: (usize, usize),
    pub stand: Point,
    pub approach: Point,
    passage: [(usize, usize); 2],
}

impl Terminal {
    pub(super) const fn new((x, y): (usize, usize), (dx, dy): (isize, isize)) -> Self {
        let next = (x.wrapping_add_signed(dx), y.wrapping_add_signed(dy));
        Self {
            panel: (next.0.wrapping_add_signed(dx), next.1.wrapping_add_signed(dy)),
            stand: point(next.0 as f32 + 0.5, next.1 as f32 + 0.5),
            approach: point(x.wrapping_add_signed(-dx) as f32 + 0.5, y.wrapping_add_signed(-dy) as f32 + 0.5),
            passage: [(x, y), next],
        }
    }

    pub fn contains(&self, x: i32, y: i32) -> bool {
        self.passage.contains(&(x as usize, y as usize))
    }

    pub(super) fn faces_panel(&self, hit: Hit, dx: f32, dy: f32) -> bool {
        faces_panel(self.panel, self.stand, hit, dx, dy)
    }

    pub fn jamb(&self, x: i32, y: i32, side: bool) -> Option<bool> {
        let (entry_x, entry_y) = self.passage[0];
        let along_x = entry_x != self.panel.0;
        if side != along_x {
            return None;
        }
        let (offset, lateral) =
            if along_x { (x - entry_x as i32, y - entry_y as i32) } else { (y - entry_y as i32, x - entry_x as i32) };
        (offset == 0 && lateral.abs() == 1).then_some(lateral < 0)
    }
}

pub(super) struct Room {
    pub name: &'static str,
    pub bounds: (usize, usize, usize, usize),
    pub landmark: (usize, usize),
}

impl Room {
    pub fn contains(&self, x: i32, y: i32) -> bool {
        let (left, top, right, bottom) = self.bounds;
        (left as i32..=right as i32).contains(&x) && (top as i32..=bottom as i32).contains(&y)
    }
}

pub(super) struct Plan {
    pub links: [Link; 3],
    pub exit: Terminal,
    pub room: Room,
}

pub(super) fn close(chapter: Chapter, map: &mut Map, progress: [f32; 3], core: bool) {
    for ((link, material), phase) in plan(chapter).links.iter().zip(GATES).zip(progress) {
        if phase < OPEN_TIME {
            for (x, y) in link.gate_tiles() {
                map.close_sector_gate(x, y, material, core);
            }
        }
    }
}

fn index(x: i32, y: i32) -> Option<usize> {
    (x >= 0 && y >= 0 && x < W as i32 && y < H as i32).then(|| y as usize * W + x as usize)
}

pub(super) fn zones(chapter: Chapter) -> &'static [u8] {
    static ZONES: [OnceLock<Box<[u8]>>; Chapter::COUNT] = [const { OnceLock::new() }; Chapter::COUNT];
    ZONES[chapter.index()].get_or_init(|| {
        let map = chapter.layout();
        let data = plan(chapter);
        let entry = chapter.definition().entry;
        let x = entry.x as i32;
        let y = entry.y as i32;
        let mut result = vec![0; W * H];
        for stage in (0..=3).rev() {
            let mut closed = world::TileSet::empty();
            for link in &data.links[stage..] {
                for (x, y) in link.gate_tiles() {
                    closed.insert(x as i32, y as i32);
                }
            }
            let mut queue = VecDeque::from([(x, y)]);
            let mut seen = world::TileSet::empty();
            seen.insert(x, y);
            while let Some((x, y)) = queue.pop_front() {
                result[y as usize * W + x as usize] = stage as u8;
                for (nx, ny) in [(x - 1, y), (x + 1, y), (x, y - 1), (x, y + 1)] {
                    if !closed.contains(nx, ny)
                        && matches!(
                            tile(&map, nx, ny),
                            b'.' | b'A' | b'C' | b'D' | b'L' | b'U' | b'F' | b'G' | b'1'..=b'6' | b'n' | b'd' | b'e'
                        )
                        && seen.insert(nx, ny)
                    {
                        queue.push_back((nx, ny));
                    }
                }
            }
        }
        result.into_boxed_slice()
    })
}

pub(super) fn at(zones: &[u8], x: i32, y: i32) -> usize {
    index(x, y).map_or(0, |i| zones[i] as usize)
}
// Surface coordinates follow the contiguous shutter, while collision still uses individual tiles.
pub(super) struct GateFace {
    pub u: f32,
    pub wide: bool,
    pub end_cap: bool,
}

pub(super) fn gate_face(map: &Map, hit: Hit, material: u8, reverse: bool) -> GateFace {
    let (dx, dy) = if hit.side { (0, 1) } else { (1, 0) };
    let on_gate = |offset| tile(map, hit.x + dx * offset, hit.y + dy * offset) == material;
    let (mut first, mut last) = (0, 0);
    while on_gate(first - 1) {
        first -= 1;
    }
    while on_gate(last + 1) {
        last += 1;
    }
    let start = if hit.side { hit.y } else { hit.x };
    let width = last - first + 1;
    let fraction = (hit.along - (start + first) as f32) / width as f32;
    let end_cap =
        width == 1 && [-1, 1].into_iter().any(|offset| tile(map, hit.x + dy * offset, hit.y + dx * offset) == material);
    let mut u = if reverse { 1.0 - fraction } else { fraction };
    if width > 1 {
        // Keep the central plaque readable on both narrow passages and very long shutters.
        let half = (0.64 / width as f32).min(0.19);
        let from_center = u - 0.5;
        let offset = from_center.abs();
        let texture_offset =
            if offset <= half { offset * 0.15 / half } else { 0.15 + (offset - half) * 0.35 / (0.5 - half) };
        u = 0.5 + texture_offset.copysign(from_center);
    }
    GateFace { u, wide: width > 1, end_cap }
}

pub(super) fn gate_index(material: u8) -> Option<usize> {
    GATES.iter().position(|&tag| tag == material)
}
pub(super) fn panel_index(material: u8) -> Option<usize> {
    PANELS.iter().position(|&tag| tag == material)
}

#[cfg(test)]
mod gate_render_tests {
    use super::*;

    #[test]
    fn carved_controls_accept_only_the_marked_face_in_each_chapter() {
        for chapter in Chapter::all() {
            let plan = plan(chapter);
            for link in &plan.links {
                let center = point(link.panel.0 as f32 + 0.5, link.panel.1 as f32 + 0.5);
                let (dx, dy) = (center.x - link.stand.x, center.y - link.stand.y);
                let hit =
                    Hit { x: link.panel.0 as i32, y: link.panel.1 as i32, side: dx != 0.0, along: 0.5, distance: 0.5 };
                assert!(link.faces_panel(hit, dx, dy));
                assert!(!link.faces_panel(hit, -dx, -dy));
                assert!(!link.faces_panel(Hit { side: !hit.side, ..hit }, dy, dx));
            }
        }
    }

    #[test]
    fn each_sector_shutter_is_centered_from_both_sides() {
        for chapter in Chapter::all() {
            let mut map = chapter.layout();
            close(chapter, &mut map, [0.0; 3], false);
            for (link, mat) in plan(chapter).links.iter().zip(GATES) {
                let tiles = link.gate_tiles().collect::<Vec<_>>();
                let (x, y) = tiles[tiles.len() / 2];
                let side = tiles.iter().all(|&(tx, _)| tx == x);
                let along = if side { y } else { x };
                let hit = Hit { x: x as i32, y: y as i32, side, along: along as f32 + 0.5, distance: 1.0 };
                for reverse in [true, false] {
                    let face = gate_face(&map, hit, mat, reverse);
                    assert!(face.wide && !face.end_cap);
                    assert!((face.u - 0.5).abs() < 0.0001);
                }
                let (x, y) = tiles[0];
                assert!(gate_face(&map, Hit { x: x as i32, y: y as i32, side: !side, ..hit }, mat, false).end_cap);
            }
        }
    }

    #[test]
    fn a_stone_pier_starts_a_separate_shutter() {
        let mut map = Chapter::Foundry.layout();
        for y in 10..=16 {
            map[y][45] = if y == 13 { b'#' } else { b'%' };
        }
        let face = |y, along| gate_face(&map, Hit { x: 45, y, along, side: true, distance: 1.0 }, b'%', false);
        assert_eq!(face(12, 13.0).u, 1.0);
        assert_eq!(face(14, 14.0).u, 0.0);
    }
}
