use super::{
    center,
    itineraries::{Form, Room, SetPiece},
    sectors, Area, Builder, Cell, Chapter, Door, Facade, Feature, Landmark, PickupKind, Secret,
    H,
};

// A 5 x 4 recess has two side bays and a back wall. Rotate the layout
// with its entrance so walking down the aisle never consumes a health kit.
pub(super) fn provision(
    b: &mut Builder,
    room: Room,
    floor: f32,
    chapter: Chapter,
    stage: usize,
    first: bool,
) -> (Area, Cell) {
    use PickupKind::*;
    let (stand, door, area) = shelf(b, room, false, floor);
    let dx = door.0 as isize - stand.0 as isize;
    let dy = door.1 as isize - stand.1 as isize;
    let mut store = |across: isize, depth: isize, kind| {
        let at = (
            door.0.wrapping_add_signed(depth * dx - across * dy),
            door.1.wrapping_add_signed(depth * dy + across * dx),
        );
        debug_assert!(at.0 >= area.0 && at.0 <= area.2 && at.1 >= area.1 && at.1 <= area.3);
        b.stock(at, kind);
    };
    let amber = chapter == Chapter::Burrow;
    let entry = first && stage == 0;
    if amber && entry {
        store(0, 2, Cells(24));
    } else {
        let supplies = match (chapter, stage, first) {
            (Chapter::Burrow, 2.., false) | (Chapter::Foundry, 2.., false) => Rivets(8),
            (Chapter::Burrow, _, _) => Cells(24),
            _ => Cells(36),
        };
        store(-1, 2, supplies);
        if first && (!amber || stage >= 2) {
            store(0, 4, Rivets(8));
        }
        let special = match (chapter, stage) {
            (Chapter::Foundry, 0) => Some(Cells(45)),
            (_, 0) => Some(Vest(35)),
            (Chapter::Foundry, 1) => Some(Rivets(8)),
            (Chapter::Burrow | Chapter::Survey, 1) => None,
            (_, 1) => Some(Backpack),
            (Chapter::Burrow, 2) => Some(Backpack),
            (Chapter::Foundry, 2) => Some(FirstAid(35)),
            (_, 2) => Some(Vest(25)),
            _ => None,
        };
        if let Some(item) = special.filter(|_| first) {
            store(2, 3, item);
        }
        if room.set_piece == SetPiece::SentryPost {
            store(0, 4, Cells(21));
        }
        // Clear all three entrance lanes, including an off-centre approach.
        store(2, if first { 1 } else { 2 }, FirstAid(30));
        if first && stage == 2 && amber {
            store(-2, 4, Rivets(8));
        }
    }
    (area, ((area.0 + area.2) / 2, (area.1 + area.3) / 2))
}

pub(super) fn shelf(b: &mut Builder, room: Room, secret: bool, floor: f32) -> (Cell, Cell, Area) {
    // Prefer a cross-wall; use a side wall if the supply room sits between two transverse aisles.
    for side_wall in [false, true] {
        let coords = |across, depth| {
            if side_wall {
                (depth, across)
            } else {
                (across, depth)
            }
        };
        let (cx, cy) = coords(room.center.0, room.center.1);
        let limit = if side_wall { crate::world::W } else { H };
        let radius = if side_wall {
            room.radius.0
        } else {
            room.radius.1
        };
        for offset in [0, -3, 3, -5, 5] {
            let col = cx.wrapping_add_signed(offset);
            for dir in [-1, 1] {
                let mut row = cy;
                let material = |col, row| {
                    let (x, y) = coords(col, row);
                    b.tiles[y][x]
                };
                while material(col, row) == b'.' {
                    row = row.wrapping_add_signed(dir);
                }
                if row.abs_diff(cy) < radius / 2
                    || row < 6
                    || row + 6 >= limit
                    || !matches!(material(col, row), b'#' | b'I')
                {
                    continue;
                }
                let near = row.wrapping_add_signed(dir);
                let end = row.wrapping_add_signed(4 * dir);
                let lo = near.min(end);
                let hi = near.max(end);
                if (lo - 1..=hi + 1)
                    .any(|py| py != row && (col - 3..=col + 3).any(|px| material(px, py) != b'#'))
                {
                    continue;
                }
                let (l, t) = coords(col - 2, lo);
                let (r, bt) = coords(col + 2, hi);
                let area = (l, t, r, bt);
                let stand = coords(col, row.wrapping_add_signed(-dir));
                let (x, y) = coords(col, row);
                let base = b.geometry.floor(center(stand));
                // At a bend, the tile beside the panel can already be corridor.
                // Keep the first row of the recess behind it solid except for the
                // single doorway. Never wall off a tile in the existing passage.
                let recess = secret && (col - 2..=col + 2)
                    .any(|px| !matches!(material(px, row), b'#' | b'I'));
                if recess {
                    let inner = near.wrapping_add_signed(dir);
                    let (left, top) = coords(col - 2, inner.min(end));
                    let (right, bottom) = coords(col + 2, inner.max(end));
                    b.room((left, top, right, bottom), floor + 1.65);
                    let (a, b_y) = coords(col, near);
                    b.room((a, b_y, a, b_y), floor + 1.55);
                } else {
                    b.room(area, floor + 1.65);
                }
                b.room((x, y, x, y), floor + 1.55);
                b.geometry.set_floor((x, y, x, y), base);
                b.geometry.set_floor(area, base);
                if secret {
                    b.tiles[y][x] = b'1';
                } else {
                    // A broad lit opening shows both supply cases from the main aisle.
                    for offset in [col - 1, col + 1] {
                        let (ax, ay) = coords(offset, row);
                        if !matches!(b.tiles[ay][ax], b'#' | b'I') {
                            continue;
                        }
                        let inside = coords(offset, row.wrapping_add_signed(-dir));
                        if b.tiles[inside.1][inside.0] != b'.' {
                            continue;
                        }
                        b.room((ax, ay, ax, ay), base + 1.55);
                        b.geometry.set_floor((ax, ay, ax, ay), base);
                    }
                    let (px, py) = coords(col, end.wrapping_add_signed(dir));
                    b.tiles[py][px] = b'I';
                }
                return (stand, (x, y), area);
            }
        }
    }
    panic!("No free supply recess in {}", room.name)
}

pub(super) fn secret_cache(b: &mut Builder, room: Room, floor: f32, chapter: Chapter) {
    let (_, gate, (l, t, r, bt)) = shelf(b, room, true, floor);
    let at = ((l + r) / 2, (t + bt) / 2);
    let name = if chapter == Chapter::Roots {
        "Elara's sealed cache"
    } else {
        "Sealed supplies"
    };
    b.secrets.push(Secret {
        name,
        door: Door::secret(Box::leak(Box::new([gate])), b'1'),
        discovery: Box::leak(Box::new([center(at)])),
    });
    b.stock(
        at,
        if chapter == Chapter::Foundry {
            PickupKind::Rivets(16)
        } else {
            PickupKind::Vest(45)
        },
    );
}

pub(super) fn furnish(
    b: &mut Builder,
    room: Room,
    chapter: Chapter,
    floor: f32,
    facades: &mut Vec<Facade>,
) {
    let (x, y) = room.center;
    let (l, t, _, bt) = room.bounds();
    let mut feature = |at: Cell, label| {
        b.landmarks.push(Landmark {
            tile: (at.0 as i32, at.1 as i32),
            label,
        })
    };
    match room.set_piece {
        SetPiece::Overlook(dx, dy) => {
            facades.push(super::architecture::overlook(b, room, (dx, dy), floor));
        }
        SetPiece::OriginArch => {
            let arch = l - 1;
            for row in y - 1..=y + 1 {
                b.tiles[row][arch] = if row == y { b'.' } else { b'M' };
            }
            b.geometry.set_ceiling((arch, y, arch, y), 1.2);
            facades.push(Facade {
                kind: Feature::Origin,
                wall: (arch, y),
                width: 3,
                face: (1, 0),
            });
            feature((x - 2, y), "Watchman's Resonator");
        }
        SetPiece::CastingFurnace => {
            // A firing chamber on the west wall; the incoming gangway passes north of the fire.
            let wx = x - 4;
            let wy = y + 4;
            for row in wy - 2..=wy + 2 {
                b.tiles[row][wx] = b'M';
            }
            facades.push(Facade {
                kind: Feature::Kiln,
                wall: (wx, wy),
                width: 5,
                face: (-1, 0),
            });
            b.geometry
                .set_floor((wx + 1, wy - 1, wx + 1, wy + 1), floor + 0.28);
            feature((wx + 1, wy), "Vest mould and quench rack");
        }
        SetPiece::PumpBank => {
            b.tiles[y - 3][x - 1..=x + 1].fill(b'k');
            for side in [x - 2, x + 2] {
                b.tiles[y - 3][side] = b'M';
            }
            b.geometry
                .set_ceiling((x - 2, y - 4, x + 2, y - 2), floor + 2.10);
            feature((x, y - 4), "Pump bank");
        }
        SetPiece::WardenGallery => {
            for col in x - 6..=x - 4 {
                b.tiles[y - 3][col] = b'k';
            }
            feature((x - 5, y - 2), "Receiver mast");
            // The narrow service deck cuts across the pit. Keep a dry aisle around either end.
            let (_, top, _, bottom) = room.bounds();
            for row in (top + 2..y - 2).chain(y + 3..bottom - 1) {
                b.tiles[row][x + 3] = b'M';
            }
        }
        SetPiece::CoveredFloodway => {
            feature((x, t + 3), "Covered Regent overlook");
            super::floodway::carve(b, room.bounds(), floor);
        }
        SetPiece::CoolingChannel => {
            for step in 0..3 {
                b.geometry.set_floor(
                    (
                        l + 2 + step,
                        y - 2 + step,
                        x + room.radius.0 - 2 - step,
                        y + 3 - step,
                    ),
                    floor - 0.16 * (step + 1) as f32,
                );
            }
        }
        _ if chapter == Chapter::Roots && matches!(room.form, Form::Grotto) => {
            for (dx, dy) in [(-4, -2), (4, 3)] {
                b.tiles[y.wrapping_add_signed(dy)][x.wrapping_add_signed(dx)] = b'e';
            }
        }
        _ if chapter == Chapter::Survey && room.form == Form::Well => {
            b.geometry
                .set_ceiling((x - 2, y - 2, x + 2, y + 2), floor + 4.5);
            b.tiles[bt + 1][x] = b'I';
        }
        _ => {}
    }
}

pub(super) fn survey_station(b: &mut Builder, room: Room, index: usize) -> (Cell, Cell) {
    let label = ["Camp datum", "Plumb line", "Last survey bearing"][index];
    let (stand, panel) = instrument_panel(b, room, b'a' + index as u8, label);
    (stand, panel)
}

pub(super) fn instrument_panel(
    b: &mut Builder,
    room: Room,
    material: u8,
    label: &'static str,
) -> (Cell, Cell) {
    let (x, y) = room.center;
    let (left, top, right, bottom) = room.bounds();
    let (stand, panel) = (top..=bottom)
        .flat_map(|cy| (left..=right).map(move |cx| (cx, cy)))
        .filter(|&(cx, cy)| b.tiles[cy][cx] == b'.')
        .flat_map(|s| {
            [
                (s.0, s.1 - 1),
                (s.0 + 1, s.1),
                (s.0, s.1 + 1),
                (s.0 - 1, s.1),
            ]
            .map(|p| (s, p))
        })
        .filter(|&(_, p)| b.tiles[p.1][p.0] == b'#')
        .min_by_key(|&(s, _)| s.0.abs_diff(x) + s.1.abs_diff(y))
        .expect("An instrument panel needs a readable wall");
    b.tiles[panel.1][panel.0] = material;
    b.landmarks.push(Landmark {
        tile: (stand.0 as i32, stand.1 as i32),
        label,
    });
    (stand, panel)
}

pub(super) struct Outlet {
    pub terminal: sectors::Terminal,
    pub lever: Cell,
    pub shutter: &'static [Cell],
}

pub(super) fn outlet(
    b: &mut Builder,
    room: Room,
    chapter: Chapter,
    floor: f32,
    facades: &mut Vec<Facade>,
) -> Outlet {
    let (x, y) = room.center;
    let r = x + room.radius.0;
    let end = r + 12;
    let area = (r - 2, y - 1, end - 1, y + 1);
    b.room(area, floor + 1.82);
    b.geometry.set_floor(area, floor);
    let shutter = (y - 1..=y + 1)
        .map(|row| {
            b.tiles[row][r + 6] = b'F';
            (r + 6, row)
        })
        .collect::<Vec<_>>();
    let lever = (r + 3, y - 2);
    b.tiles[lever.1][lever.0] = b'T';
    let terminal = sectors::Terminal::new((end - 2, y), (1, 0));
    b.tiles[y][end] = b'?';
    if chapter == Chapter::Spillway {
        facades.push(Facade {
            kind: Feature::Breach,
            wall: (end, y),
            width: 3,
            face: (1, 0),
        });
    }
    Outlet {
        terminal,
        lever,
        shutter: Box::leak(shutter.into_boxed_slice()),
    }
}

pub(super) fn mount_reliefs(
    b: &Builder,
    chapter: Chapter,
    rooms: &[Room],
) -> Vec<super::ancient_burrow::ReliefPanel> {
    let source = super::ancient_burrow::reliefs(chapter);
    source
        .iter()
        .enumerate()
        .map(|(i, relief)| {
            let room = rooms[1 + i * (rooms.len() - 2) / source.len()];
            let (x, y) = room.center;
            let (l, t, r, bt) = room.bounds();
            (t - 1..=bt + 1)
                .flat_map(|row| (l - 1..=r + 1).map(move |col| (col, row)))
                .filter_map(|(col, row)| {
                    relief
                        .along_wall(&b.tiles, col, row)
                        .map(|p| (col.abs_diff(x) + row.abs_diff(y), p))
                })
                .min_by_key(|(score, _)| *score)
                .unwrap_or_else(|| panic!("No relief wall in {}", room.name))
                .1
        })
        .collect()
}
