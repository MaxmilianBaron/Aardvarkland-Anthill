use super::{center, Area, Builder, Cell, Game, Landmark, Map, Point, FLOODWAY, OPEN_TIME};

// Both winches are accessible from the upstream bank. On the downstream bank
// the two routes meet again before the player reaches the Regent's basin.
pub(crate) const WINCHES: [Cell; 2] = [
    (FLOODWAY.0 - 5, FLOODWAY.1 - 4),
    (FLOODWAY.0 - 5, FLOODWAY.1 + 4),
];
pub(crate) const COVER: Cell = (FLOODWAY.0 + 3, FLOODWAY.1 - 6);
pub(crate) const BRIDGE: Cell = (FLOODWAY.0 + 3, FLOODWAY.1);

pub(crate) fn approach(index: usize) -> Point {
    let (x, y) = WINCHES[index];
    center((x, if index == 0 { y + 1 } else { y - 1 }))
}

pub(super) fn carve(b: &mut Builder, bounds: Area, floor: f32) {
    let (x, y) = FLOODWAY;
    let (pier, _) = BRIDGE;
    for row in bounds.1..=bounds.3 {
        b.tiles[row][pier] = match row {
            r if r.abs_diff(COVER.1) <= 1 => b'5',
            r if r.abs_diff(y) <= 2 => b'.',
            _ => b'J',
        };
    }
    // The north gallery's roof and baffles interrupt fire across the sluice.
    for row in bounds.1..=y - 2 {
        let rise = 0.14 * (y - 2 - row).min(3) as f32;
        b.geometry
            .set_floor((bounds.0, row, bounds.2, row), floor + rise);
    }
    b.geometry
        .set_ceiling((x - 8, y - 8, x + 10, y - 4), floor + 1.48);
    for col in [x - 3, x + 1, x + 7] {
        b.tiles[y - 4][col] = b'M';
    }
    for (index, &(col, row)) in WINCHES.iter().enumerate() {
        b.tiles[row][col] = b'7' + index as u8;
        b.landmarks.push(Landmark {
            tile: (col as i32, row as i32),
            label: if index == 0 {
                "Covered gallery winch"
            } else {
                "Direct bridge winch"
            },
        });
    }
}

pub(crate) fn open_gallery(map: &mut Map, phase: f32) {
    if phase >= OPEN_TIME {
        for row in COVER.1 - 1..=COVER.1 + 1 {
            map[row][COVER.0] = b'.';
        }
    }
}

pub(crate) fn verify() -> Result<(), String> {
    use crate::{route, Chapter};
    let chapter = Chapter::Spillway;
    let map = chapter.layout();
    let mut game = chapter.begin(None);
    let west = center((BRIDGE.0 - 2, BRIDGE.1));
    let east = center((BRIDGE.0 + 2, BRIDGE.1));
    let path = |g: &Game| route(&g.level(&map), west, east, false);
    if !path(&game).is_empty() {
        return Err("Both closed sluices must separate the banks".into());
    }
    let mut lengths = [0; 2];
    for index in 0..2 {
        game.map_progress.spillway_gate = [0.0; 2];
        game.pos = approach(index);
        game.angle = if index == 0 {
            -crate::FRAC_PI_2
        } else {
            crate::FRAC_PI_2
        };
        let closed = game.level(&map);
        if !game.use_control(&closed)
            || game.map_progress.spillway_gate[index] == 0.0
            || game.map_progress.spillway_gate[1 - index] != 0.0
        {
            return Err("The winch must release only the selected crossing".into());
        }
        game.map_progress.spillway_gate[index] = OPEN_TIME;
        let cells = path(&game);
        let target = if index == 0 { COVER } else { BRIDGE };
        if !cells
            .iter()
            .any(|p| p.x as usize == target.0 && (p.y as usize).abs_diff(target.1) <= 1)
        {
            return Err(format!("Crossing {index} did not connect its own lane"));
        }
        lengths[index] = cells.len();
    }
    if lengths[0] <= lengths[1] || lengths[1] != 4 {
        return Err("Bridge must give the short exposed crossing".into());
    }
    println!("Spillway winches independently connect the banks: covered gallery {} steps, direct bridge {}.", lengths[0], lengths[1]);
    Ok(())
}
