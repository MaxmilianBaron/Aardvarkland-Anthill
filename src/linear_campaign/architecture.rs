use super::{
    itineraries::{Form, Room, SetPiece},
    Builder, Chapter, Facade, Feature,
};

pub(super) fn overlook(b: &mut Builder, room: Room, face: (isize, isize), floor: f32) -> Facade {
    let (cx, cy) = room.center;
    let (dx, dy) = face;
    let distance = if dx != 0 { room.radius.0 } else { room.radius.1 };
    let wall = (
        cx.wrapping_add_signed(dx * (distance as isize + 1)),
        cy.wrapping_add_signed(dy * (distance as isize + 1)),
    );
    let window = Facade {
        kind: Feature::Vista,
        wall,
        face,
        width: 7,
    };
    for across in -4isize..=4 {
        for depth in 0..=4 {
            let (x, y) = window.tile(across, depth);
            let area = (x, y, x, y);
            if depth == 0 {
                assert!(
                    matches!(b.tiles[y][x], b'#' | b'I'),
                    "Open passage behind {}",
                    room.name
                );
                b.tiles[y][x] = b'M';
            } else if across.abs() == 4 {
                if depth <= 2 {
                    b.tiles[y][x] = if depth == 1 { b'I' } else { b'M' };
                }
            } else {
                // Three shallow steps below the arcade give the panorama a low sill.
                let drop = (4 - depth) as f32 * 0.15;
                b.room(area, floor + 2.65 + 0.12 * (depth - 1) as f32);
                b.geometry.set_floor(area, floor - drop);
            }
        }
    }
    window
}

pub(crate) fn district(chapter: Chapter) -> usize {
    match chapter {
        Chapter::Burrow => 0,
        Chapter::Foundry => 1,
        Chapter::Roots => 2,
        Chapter::Survey => 3,
        Chapter::Relay => 4,
        Chapter::Vault => 5,
        Chapter::Spillway => 6,
    }
}

pub(crate) const PIER: u8 = b'^';
pub(crate) const JAMB: u8 = b'|';
pub(crate) fn pier_texture(panel: usize, u: f32, v: f32) -> u32 {
    const PIXELS: &[u8; 256 * 256 * 3 * 8] = include_bytes!("../../assets/guild-piers.rgb");
    let x = ((u * 256.) as usize).min(255);
    let y = ((v * 256.) as usize).min(255);
    let i = ((panel * 256 + y) * 256 + x) * 3;
    u32::from_be_bytes([0, PIXELS[i], PIXELS[i + 1], PIXELS[i + 2]])
}

pub(crate) fn vista(chapter: Chapter, u: f32, v: f32) -> u32 {
    const PIXELS: &[u8; 576 * 256 * 3 * 7] = include_bytes!("../../assets/burrow-overlooks.rgb");
    let tile = district(chapter);
    let x = ((u * 576.) as usize).min(575);
    let y = ((v * 256.) as usize).min(255);
    let i = ((tile * 256 + y) * 576 + x) * 3;
    u32::from_be_bytes([0, PIXELS[i], PIXELS[i + 1], PIXELS[i + 2]])
}

// Floor profiles return to the passage datum at each open edge.
pub(super) fn profile(room: Room, dx: usize, dy: usize) -> Option<(f32, f32)> {
    use Form::*;
    let (w, h) = room.radius;
    let rim = (w - dx).min(h - dy);
    if matches!(room.set_piece, SetPiece::Overlook(..)) {
        return Some((0., 3.35));
    }
    let result = match room.form {
        Terrace => {
            let steps = rim.min((w + h - dx - dy).saturating_sub(4) / 2 + 1).min(4);
            (0.17 * steps as f32, 2.1 + 0.33 * steps as f32)
        }
        Catwalk => {
            let rise = (w - dx).min(4).min((h - dy).saturating_sub(1));
            let steps = rise.min(5usize.saturating_sub(dy));
            (steps as f32 * 0.18, if dy < 3 { 3.15 } else { 1.88 })
        }
        Flue => (
            -0.17 * rim.min(3).min(4usize.saturating_sub(dy)) as f32,
            if dx < 3 {
                4.0
            } else if dx == 4 {
                1.44
            } else {
                2.15
            },
        ),
        Grove => (-0.14 * rim.min(3) as f32, 1.85 + 0.22 * (w - dx).min(5) as f32),
        Ribs => (
            0.12 * rim.min(2) as f32,
            if dx == 0 || dx == 4 { 1.64 } else { 3.05 },
        ),
        Weir => (
            -0.18 * rim.min(dy).min(3) as f32,
            if dy == 0 { 2.8 } else { 2.05 },
        ),
        Fan => (0.16 * rim.min(3) as f32, 1.9 + 0.38 * rim.min(5) as f32),
        _ => return None,
    };
    Some(result)
}

pub(super) fn supports(b: &mut Builder, room: Room) {
    use Form::*;
    if matches!(room.set_piece, SetPiece::Overlook(..)) {
        return;
    }
    let (cx, cy) = room.center;
    let (rx, ry) = room.radius;
    let mut place = |dx: isize, dy: isize, mat| {
        if dx.unsigned_abs() >= rx || dy.unsigned_abs() >= ry {
            return;
        }
        let (x, y) = (cx.wrapping_add_signed(dx), cy.wrapping_add_signed(dy));
        if b.tiles[y][x] == b'.' {
            b.tiles[y][x] = mat;
        }
    };
    for side in [-1, 1] {
        match room.form {
            Terrace => {
                for flank in [-1, 1] {
                    place(flank * 4, side * 3, PIER);
                }
            }
            Catwalk => {
                for end in [-1, 1] {
                    place(end * (rx as isize - 3), side * 2, PIER);
                    place(end * 2, side * 3, b'M');
                }
            }
            Flue => {
                for i in 2..ry as isize {
                    let mat = if i == 2 { PIER } else { b'M' };
                    place(4 * side, i * side, mat);
                    place(-4 * side, i * side, mat);
                }
            }
            Grove => {
                for (x, y) in [(3, 2), (4, 2), (4, 3), (-3, 4), (-2, 4)] {
                    place(side * x, side * y, if x == 3 || x == -2 { PIER } else { b'e' });
                }
            }
            Ribs => {
                for i in 2..ry as isize {
                    place(side * 4, side * i, if i == 2 { PIER } else { b'M' });
                    if i >= 3 {
                        place(0, side * i, b'M');
                    }
                }
            }
            Weir => {
                for x in [-4, 0, 4] {
                    place(x, side * 3, PIER);
                    place(x + side, side * 3, b'M');
                }
            }
            Fan => {
                for (x, y) in [(1, 4), (4, 3), (5, 2)] {
                    let mat = if y == 2 { PIER } else { b'M' };
                    place(side * x, y, mat);
                    place(side * x, -y, mat);
                }
            }
            _ => {}
        }
    }
}
