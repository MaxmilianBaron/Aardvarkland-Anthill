use super::*;
use std::sync::OnceLock;

const WICK_DEPTH: f32 = 0.235;
const SIDE_WIDTH: f32 = 0.38;
const BODY_EDGE: usize = 96;
const FLAME_EDGE: usize = 64;
const FLAME_FRAMES: usize = 8;
const FLAME_HEIGHT: f32 = 0.265;
const CEILING_GAP: f32 = 0.04;
const FRONT_VIEW_TANGENT: f32 = 0.63;
const BODY: &[u8; BODY_EDGE * BODY_EDGE * 2 * 4] =
    include_bytes!("../assets/libertaria-torch-body.bgra");
const FLAME: &[u8; FLAME_EDGE * FLAME_EDGE * FLAME_FRAMES * 4] =
    include_bytes!("../assets/libertaria-torch-flames.bgra");

// The surveyor's unlit lamp uses the side view of the same fixture, resting on its side.
pub(super) fn fallen_lamp(bounds_slot:usize) -> PickupSprite {
    static SIDEWAYS: OnceLock<Vec<u8>> = OnceLock::new();
    let pixels=SIDEWAYS.get_or_init(|| {
        let mut pixels=vec![0;BODY_EDGE*BODY_EDGE*4];
        for y in 0..BODY_EDGE {
            for x in 0..BODY_EDGE {
                let from=((BODY_EDGE+y)*BODY_EDGE+x)*4;
                let to=(x*BODY_EDGE+BODY_EDGE-1-y)*4;
                pixels[to..to+4].copy_from_slice(&BODY[from..from+4]);
            }
        }
        pixels
    });
    PickupSprite {pixels,edge:BODY_EDGE,bounds_slot,scale:1.0}
}

struct Sconce {
    wall: Point,
    normal: Point,
    rim: f32,
    phase: u8,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct Mount {
    pub tile: (i32,i32),
    pub facing: (i32,i32),
}

impl Mount {
    pub(super) fn passage(self) -> (i32,i32) {
        (self.tile.0 + self.facing.0, self.tile.1 + self.facing.1)
    }

    fn rim(self, map: &Map) -> f32 {
        let (x,y) = self.passage();
        (map.floor_at(x,y) + 1.0).min(map.ceiling_at(x,y) - FLAME_HEIGHT - CEILING_GAP)
    }
}

const fn wall_sconce(x: i32, y: i32, dx: i32, dy: i32) -> Mount {
    Mount { tile: (x,y), facing: (dx,dy) }
}

fn route_sconces(chapter: Chapter) -> &'static [Mount] {
    match chapter {
        Chapter::BURROW => const { &[
            wall_sconce(31,5,1,0),    // Riveter bench approach
            wall_sconce(43,52,0,-1),  // Founders' Balcony landing
        ] },
        Chapter::FOUNDRY => const { &[
            wall_sconce(27,31,-1,0),  // Green sector control
            wall_sconce(42,16,-1,0),  // Yellow sector control
            wall_sconce(46,35,-1,0),  // Ash service walk
            wall_sconce(36,46,0,1),   // Presses
            wall_sconce(46,63,0,-1),  // Lower lift approach
            wall_sconce(88,98,0,1),   // Quenching Basin
        ] },
        Chapter::ROOTS => const { &[wall_sconce(66,84,0,1)] }, // Root Canopy landing
        Chapter::RELAY => const { &[
            wall_sconce(24,38,0,1),   // Green sector control
            wall_sconce(29,39,-1,0),  // Junction turn
            wall_sconce(54,31,-1,0),  // Cable duct
            wall_sconce(64,92,0,1),   // Resonance Pit descent
        ] },
        Chapter::SPILLWAY => const { &[wall_sconce(40,49,-1,0)] }, // Winch service stair
        Chapter::SURVEY => const { &[
            wall_sconce(39,12,0,1),   // Survey vent marker
            wall_sconce(74,92,0,1),   // Tablet Mezzanine
        ] },
        Chapter::VAULT => &[],
    }
}

pub(super) fn mounts(chapter: Chapter) -> &'static [Mount] {
    static MOUNTS: [OnceLock<Vec<Mount>>; Chapter::COUNT] = [const { OnceLock::new() }; Chapter::COUNT];
    MOUNTS[chapter.index()].get_or_init(|| {
        let map = chapter.layout();
        let (columns, rows) = chapter.extent();
        let mut sources = Vec::new();
        for y in 1..rows-1 {
            for x in 1..columns-1 {
                if map[y][x] != b'I' { continue; }
                for (dx,dy) in [(0,-1),(-1,0),(0,1),(1,0)] {
                    let mount = wall_sconce(x as i32,y as i32,dx,dy);
                    let (nx,ny) = mount.passage();
                    if !solid(&map,nx,ny,true) { sources.push(mount); }
                }
            }
        }
        if linear_campaign::reference_fixtures() { sources.extend_from_slice(route_sconces(chapter)); }
        sources
    })
}

pub(super) fn phase(x: i32, y: i32) -> u8 {
    (x * 37 + y * 73).rem_euclid(251) as u8
}

fn animation_step(time: f32, phase: u8) -> f32 {
    time * 12.0 + f32::from(phase) * 1.61
}

pub(super) fn flicker(time: f32, phase: u8) -> f32 {
    let step = animation_step(time, phase);
    let frame = step as usize % FLAME_FRAMES;
    let levels = [0.89, 0.94, 1.0, 0.88, 0.68, 0.79, 1.0, 0.86];
    let current = levels[frame];
    let blend = step.fract();
    let eased = blend * blend * (3.0 - 2.0 * blend);
    let flutter = 0.035 * (time * 13.0 + f32::from(phase)).sin();
    (current + (levels[(frame + 1) % FLAME_FRAMES] - current) * eased + flutter).min(1.0)
}

fn sconces(chapter: Chapter) -> &'static [Sconce] {
    static SOURCES: [OnceLock<Vec<Sconce>>; Chapter::COUNT] = [const { OnceLock::new() }; Chapter::COUNT];
    SOURCES[chapter.index()].get_or_init(|| {
        let map = chapter.layout();
        mounts(chapter).iter().map(|&mount| {
            let (x,y) = mount.tile;
            let (dx,dy) = (mount.facing.0 as f32,mount.facing.1 as f32);
            Sconce {
                wall: point(x as f32 + 0.5 + 0.5 * dx, y as f32 + 0.5 + 0.5 * dy),
                normal: point(dx, dy),
                rim: mount.rim(&map),
                phase: phase(x, y),
            }
        }).collect()
    })
}

#[derive(Clone, Copy)]
enum Facing {
    Front,
    Side { mirror: bool },
}

impl Facing {
    fn from_offset(in_front: f32, across: f32) -> Self {
        // Keep the profile outside the narrow frontal view, about 32 degrees from the wall normal.
        if across.abs() > in_front * FRONT_VIEW_TANGENT {
            Self::Side {
                mirror: across > 0.0,
            }
        } else {
            Self::Front
        }
    }

    fn sample(self, from_wick: f32) -> (usize, f32) {
        // The views have different extents. Align their painted wicks in world space.
        match self {
            Self::Front => (0, 0.5 + from_wick / 0.47),
            Self::Side { mirror: false } => (1, 59.0 / BODY_EDGE as f32 + from_wick / SIDE_WIDTH),
            Self::Side { mirror: true } => (1, 59.0 / BODY_EDGE as f32 - from_wick / SIDE_WIDTH),
        }
    }
}

pub(super) struct VisibleSconce {
    rim: f32,
    depth: f32,
    wick_offset: f32,
    facing: Facing,
    flame_frame: usize,
}

fn dot(a: Point, b: Point) -> f32 {
    a.x * b.x + a.y * b.y
}

pub(super) fn visible_sconces(
    chapter: Chapter,
    observer: Point,
    direction: Point,
    time: f32,
    output: &mut Vec<VisibleSconce>,
) {
    output.clear();
    let right = point(-direction.y, direction.x);
    for lamp in sconces(chapter) {
        let wall_offset = point(lamp.wall.x - observer.x, lamp.wall.y - observer.y);
        let in_front = -dot(wall_offset, lamp.normal);
        if in_front < 0.0 {
            continue;
        }
        let wick = point(
            wall_offset.x + WICK_DEPTH * lamp.normal.x,
            wall_offset.y + WICK_DEPTH * lamp.normal.y,
        );
        let depth = dot(wick, direction);
        let wick_offset = dot(wick, right);
        if !(0.024..30.0).contains(&depth) || wick_offset.abs() > 0.4 + depth * 0.76 {
            continue;
        }
        let tangent = point(-lamp.normal.y, lamp.normal.x);
        output.push(VisibleSconce {
            rim: lamp.rim,
            depth,
            wick_offset,
            facing: Facing::from_offset(in_front, dot(wall_offset, tangent)),
            flame_frame: animation_step(time, lamp.phase) as usize % FLAME_FRAMES,
        });
    }
}

pub(super) struct RayColumn<'a> {
    pub ray: Point,
    pub right: Point,
    pub eye: f32,
    pub horizon: f32,
    pub focal: f32,
    pub pixels: &'a mut [u32],
    pub depth: &'a mut [f32],
}

impl RayColumn<'_> {
    pub(super) fn draw(&mut self, lamps: &[VisibleSconce]) {
        let ray_side = dot(self.ray, self.right);
        for lamp in lamps {
            let from_wick = lamp.depth * ray_side - lamp.wick_offset;
            let top = lamp.rim;
            let (view, u) = lamp.facing.sample(from_wick);
            self.sprite(BODY, BODY_EDGE, view, lamp.depth, u, top - 0.34, top);
            let u = 0.5 + from_wick / 0.285;
            self.sprite(
                FLAME,
                FLAME_EDGE,
                lamp.flame_frame,
                lamp.depth,
                u,
                top - 0.005,
                top + FLAME_HEIGHT,
            );
        }
    }

    fn sprite(
        &mut self,
        atlas: &[u8],
        edge: usize,
        tile: usize,
        t: f32,
        u: f32,
        bottom: f32,
        top: f32,
    ) {
        if !(0.0..1.0).contains(&u) {
            return;
        }
        let screen_top = self.horizon + (self.eye - top) * self.focal / t;
        let screen_bottom = self.horizon + (self.eye - bottom) * self.focal / t;
        let first = (screen_top - 0.5).ceil().max(0.0) as usize;
        let end = (screen_bottom - 0.5).ceil().min(self.depth.len() as f32) as usize;
        let source_x = (u * edge as f32) as usize;
        for y in first..end {
            if t >= self.depth[y] {
                continue;
            }
            let v = (y as f32 + 0.5 - screen_top) / (screen_bottom - screen_top);
            let source_y = ((v * edge as f32) as usize).min(edge - 1);
            let at = ((tile * edge + source_y) * edge + source_x) * 4;
            if atlas[at + 3] < 216 {
                continue;
            }
            self.pixels[y] = rgb(atlas[at + 2].into(), atlas[at + 1].into(), atlas[at].into());
            self.depth[y] = t;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn oblique_angles_keep_the_torch_profile() {
        assert!(matches!(Facing::from_offset(1.0,0.5),Facing::Front));
        assert!(matches!(Facing::from_offset(1.0,0.85),Facing::Side { mirror: true }));
        assert!(matches!(Facing::from_offset(1.0,-0.85),Facing::Side { mirror: false }));
    }

    #[test]
    fn route_sconces_face_a_passage_and_fit_below_its_ceiling() {
        for chapter in Chapter::all() {
            let map = chapter.layout();
            let mounts = mounts(chapter);
            for &mount in route_sconces(chapter) {
                let (x,y) = mount.tile;
                let (px,py) = mount.passage();
                assert!(matches!(tile(&map,x,y),b'#'|b'R'|b'Z'|b'M'));
                assert!(!solid(&map,px,py,true));
                assert_eq!(mounts.iter().filter(|&&other| other == mount).count(),1);
                let rim = mount.rim(&map);
                assert!(rim - 0.34 > map.floor_at(px,py));
                assert!(rim + FLAME_HEIGHT < map.ceiling_at(px,py));
            }
        }
    }
}
