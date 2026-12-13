use crate::{ancient_burrow, point, rgb, world, Door, Game, Hit, Point, Secret};

pub(crate) mod door;

pub(crate) const SEAT: Point = point(5.65, 32.5);
pub(crate) const ANGLE: f32 = 0.0;
pub(crate) const FIREWOOD: Point = point(7.64, 33.64);
pub(crate) const NAME: &str = "Maxmilian Baron Room";
pub(crate) const PANEL: (usize, usize) = (1, 21);
pub(crate) const PANEL_TILE: u8 = b'1';
#[cfg(test)]
pub(crate) const APPROACH: Point = point(1.5, 20.5);
pub(crate) const DISCOVERY: Point = point(2.5, 30.5);
pub(crate) const SECRET: Secret =
    Secret { name: NAME, door: Door::brickwork(&[PANEL], PANEL_TILE, door::DURATION), discovery: &[DISCOVERY] };
pub(crate) const LANDMARK: (i32, i32) = (4, 32);
pub(crate) const ROOM: (usize, usize, usize, usize) = (1, 29, 7, 35);
pub(crate) const CEILING: f32 = 1.94;

const WALL_X: usize = ROOM.2 + 1;
const WALL_CENTER: f32 = SEAT.y;
const FIRE_WIDTH: f32 = 2.13;
const FIRE_HEIGHT: f32 = 1.60;
const RELIEF_SIZE: f32 = FIRE_HEIGHT;
const RELIEF_SPACING: f32 = (FIRE_WIDTH + RELIEF_SIZE) * 0.5 + 0.11;
const FIRE_PX: (usize, usize) = (256, 192);
const FIRE_FRAMES: usize = 8;
const FIRE: &[u8; FIRE_FRAMES * FIRE_PX.0 * FIRE_PX.1 * 4] = include_bytes!("../../assets/amber-hearth-fireplace.bgra");
const RELIEF_EDGE: usize = 192;
const TORCH_RELIEF: &[u8; RELIEF_EDGE * RELIEF_EDGE * 4] =
    include_bytes!("../../assets/amber-hearth-minarchist-relief.bgra");

pub(crate) const PROP_EDGE: usize = 192;
const PROP_BYTES: usize = PROP_EDGE * PROP_EDGE * 4;
pub(crate) const CHAIR_VIEWS: usize = 3;
const CHAIR: &[u8; CHAIR_VIEWS * PROP_BYTES] = include_bytes!("../../assets/amber-hearth-chair.bgra");
pub(crate) const FIREWOOD_PIXELS: &[u8; PROP_BYTES] = include_bytes!("../../assets/amber-hearth-firewood.bgra");

const RUG_ORIGIN: Point = point(4.55, 31.625);
const RUG_SIZE: Point = point(2.8, 1.75);
const RUG_PX: (usize, usize) = (256, 160);
const RUG: &[u8; RUG_PX.0 * RUG_PX.1 * 4] = include_bytes!("../../assets/amber-hearth-rug.bgra");

pub(crate) fn carve(tiles: &mut world::Tiles) {
    let (left, top, right, bottom) = ROOM;
    for row in &mut tiles[23..top] {
        row[1..=2].fill(b'.');
    }
    for y in 21..=22 {
        tiles[y][1] = b'.';
    }
    tiles[PANEL.1][PANEL.0] = SECRET.door.material;
    for row in &mut tiles[top..=bottom] {
        row[left..=right].fill(b'.');
    }
    // Keep a jog and a stone cheek between the entrance and the chair.
    for (x, y) in [(3, 29), (4, 29)] {
        tiles[y][x] = b'#';
    }
    tiles[24][3] = b'I';
    for row in &mut tiles[top..=bottom] {
        row[WALL_X] = b'X';
    }
}

pub(crate) fn contains(x: i32, y: i32) -> bool {
    let (left, top, right, bottom) = ROOM;
    (left as i32..=right as i32).contains(&x) && (top as i32..=bottom as i32).contains(&y)
}

pub(crate) fn hidden_on_automap(g: &Game, x: i32, y: i32) -> bool {
    !g.map_progress.secret_progress
        [g.chapter.definition().secrets.iter().position(|s| s.door.material == PANEL_TILE).unwrap()]
    .1 && (contains(x, y) || ((1..=2).contains(&x) && (PANEL.1 as i32..ROOM.1 as i32).contains(&y)))
}

pub(crate) fn faces_fireplace(hit: Hit, dx: f32) -> bool {
    hit.side && dx > 0.0 && hit.x == WALL_X as i32 && (ROOM.1 as i32..=ROOM.3 as i32).contains(&hit.y)
}

pub(crate) fn seated_focal(width: f32) -> f32 {
    const SIDE_MARGIN: f32 = 0.16;
    let half_span = RELIEF_SPACING + RELIEF_SIZE * 0.5 + SIDE_MARGIN;
    width * 0.5 * (WALL_X as f32 - SEAT.x) / half_span
}

pub(crate) fn fireplace(along: f32, z: f32, time: f32) -> Option<u32> {
    let u = (along - WALL_CENTER) / FIRE_WIDTH + 0.5;
    let v = 1.0 - z / FIRE_HEIGHT;
    if !(0.0..1.0).contains(&u) || !(0.0..1.0).contains(&v) {
        return relief(along - WALL_CENTER, z);
    }
    let (width, height) = FIRE_PX;
    let x = (u * width as f32) as usize;
    let y = (v * height as f32) as usize;
    let frame = (time * 9.0) as usize % FIRE_FRAMES;
    let i = ((frame * height + y) * width + x) * 4;
    (FIRE[i + 3] > 215).then(|| rgb(FIRE[i + 2].into(), FIRE[i + 1].into(), FIRE[i].into()))
}

fn relief(side: f32, z: f32) -> Option<u32> {
    let u = (side.abs() - RELIEF_SPACING) / RELIEF_SIZE + 0.5;
    let v = 1.0 - z / RELIEF_SIZE;
    if !(0.0..1.0).contains(&u) || !(0.0..1.0).contains(&v) {
        return None;
    }
    if side < 0.0 {
        return Some(ancient_burrow::aardvark_relief(1.0 - u, v));
    }
    let x = (u * RELIEF_EDGE as f32) as usize;
    let y = (v * RELIEF_EDGE as f32) as usize;
    let i = (y * RELIEF_EDGE + x) * 4;
    Some(rgb(TORCH_RELIEF[i + 2].into(), TORCH_RELIEF[i + 1].into(), TORCH_RELIEF[i].into()))
}

pub(crate) fn chair(observer: Point) -> (usize, &'static [u8], bool) {
    let from = point(observer.x - SEAT.x, observer.y - SEAT.y);
    let (sin, cos) = ANGLE.sin_cos();
    let forward = from.x * cos + from.y * sin;
    let side = from.y * cos - from.x * sin;
    let (frame, mirror) = if side.abs() > forward.abs() * 1.24 {
        (1, side < 0.0)
    } else if forward < 0.0 {
        (0, false)
    } else {
        (2, false)
    };
    (frame, &CHAIR[frame * PROP_BYTES..(frame + 1) * PROP_BYTES], mirror)
}

pub(crate) fn rug(x: f32, y: f32) -> Option<(u32, u32)> {
    let u = (x - RUG_ORIGIN.x) / RUG_SIZE.x;
    let v = (y - RUG_ORIGIN.y) / RUG_SIZE.y;
    if !(0.0..1.0).contains(&u) || !(0.0..1.0).contains(&v) {
        return None;
    }
    let (width, height) = RUG_PX;
    let offset = ((v * height as f32) as usize * width + (u * width as f32) as usize) * 4;
    let alpha = u32::from(RUG[offset + 3]);
    (alpha != 0).then(|| (rgb(RUG[offset + 2].into(), RUG[offset + 1].into(), RUG[offset].into()), alpha))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{route, sectors, simulation::InputFrame, visible, Chapter};

    #[test]
    fn hearth_room_is_in_the_grey_zone_away_from_fire_lanes() {
        let chapter = Chapter::Burrow;
        let map = chapter.layout();
        let mut game = chapter.begin(None);
        assert!(world::clear(&map, SEAT, false));
        assert!(world::clear(&map, FIREWOOD, false));
        assert_eq!(map.floor(FIREWOOD), map.floor(SEAT));
        assert!(rug(SEAT.x, SEAT.y).is_some());
        assert!(rug(FIREWOOD.x, FIREWOOD.y).is_none());
        assert!(route(&game.level(&map), chapter.definition().entry, SEAT, false).is_empty());
        assert!(hidden_on_automap(&game, LANDMARK.0, LANDMARK.1));
        game.pos = APPROACH;
        game.angle = std::f32::consts::FRAC_PI_2;
        game.step_player(&map, InputFrame { interact: true, ..InputFrame::default() });
        assert!(game.take_sounds().contains(&Some(crate::audio::Sound::HearthStoneDoor)));
        for _ in 0..60 {
            game.step_player(&map, InputFrame::default());
        }
        assert!(route(&game.level(&map), chapter.definition().entry, SEAT, false).is_empty());
        for _ in 0..24 {
            game.step_player(&map, InputFrame::default());
        }
        let opened = game.level(&map);
        assert!(!route(&opened, chapter.definition().entry, SEAT, false).is_empty());
        assert_eq!(game.secrets(), 0);
        assert!(hidden_on_automap(&game, LANDMARK.0, LANDMARK.1));
        for next in route(&opened, APPROACH, DISCOVERY, false) {
            game.walk_player(&opened, next.x - game.pos.x, next.y - game.pos.y);
        }
        game.step_player(&map, InputFrame::default());
        assert_eq!(game.secrets(), 1);
        assert_eq!(game.map_progress.secret_notice.map(|(name, _)| name), Some(NAME));
        assert!(!hidden_on_automap(&game, LANDMARK.0, LANDMARK.1));
        assert_eq!(sectors::at(sectors::zones(chapter), SEAT.x as i32, SEAT.y as i32), 0);
        assert!(chapter.definition().spawns.iter().all(|spawn| !visible(&map, spawn.pos, SEAT, true)));
        let (sin, cos) = ANGLE.sin_cos();
        let hit = world::trace(&map, SEAT, cos, sin, false, |_, _, _| {});
        assert!(faces_fireplace(hit, cos));
        assert_eq!(hit.along, WALL_CENTER);
        assert!((hit.distance - 2.35).abs() < 0.001);
        assert_eq!(chair(point(SEAT.x + 1.0, SEAT.y)).0, 2);
        assert_eq!(chair(point(SEAT.x - 1.0, SEAT.y)).0, 0);
        let above = chair(point(SEAT.x, SEAT.y - 1.0));
        let below = chair(point(SEAT.x, SEAT.y + 1.0));
        assert_eq!((above.0, above.2, below.0, below.2), (1, true, 1, false));
        for side in [-RELIEF_SPACING, RELIEF_SPACING] {
            assert!(relief(side, 0.01).is_some());
            assert!(relief(side, FIRE_HEIGHT - 0.01).is_some());
            assert!(relief(side, FIRE_HEIGHT + 0.01).is_none());
            let outer_edge = point(WALL_X as f32, WALL_CENTER + side + side.signum() * (RELIEF_SIZE * 0.5 - 0.01));
            let (dx, dy) = (outer_edge.x - SEAT.x, outer_edge.y - SEAT.y);
            let hit = world::trace(&map, SEAT, dx, dy, false, |_, _, _| {});
            assert!(faces_fireplace(hit, dx));
            assert!((hit.along - outer_edge.y).abs() < 0.001);
        }
        assert!(relief(0.0, 1.21).is_none());
    }
}
