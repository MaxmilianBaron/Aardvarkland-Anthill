use super::{
    center,
    itineraries::{Form, Room},
    sectors, Area, Builder, Cell, Chapter, H, W,
};

impl Room {
    pub fn bounds(self) -> Area {
        let ((x, y), (rx, ry)) = (self.center, self.radius);
        (x - rx, y - ry, x + rx, y + ry)
    }
    fn contains_box(self, p: Cell, margin: usize) -> bool {
        p.0.abs_diff(self.center.0) <= self.radius.0 + margin
            && p.1.abs_diff(self.center.1) <= self.radius.1 + margin
    }
    fn contains_floor(self, dx: usize, dy: usize) -> bool {
        let (w, h) = self.radius;
        match self.form {
            Form::Terrace => dx + dy <= w + h - 4,
            Form::Catwalk => dy <= 2 || dx < w - 2,
            Form::Flue => dx <= 3 || dy <= h - 2,
            Form::Grove => dx * dx * h * h + dy * dy * w * w <= w * w * h * h + w * h,
            Form::Ribs => dx <= 2 || dy <= h - 2 || dx == 4,
            Form::Weir => dx + dy <= w + h - 3 && (dx <= w - 2 || dy <= 2),
            Form::Fan => dx * dx + dy * dy <= w.max(h).pow(2) && dx + dy < w + h - 2,
            Form::Well => (dx * dx * h * h + dy * dy * w * w) <= w * w * h * h,
            Form::Chapel => dx + dy <= w + h - 4,
            Form::Court => dx + dy <= w + h - 3,
            Form::Cloister => dx <= w - 3 || dy <= h - 3,
            Form::Tower => dx <= w / 2 || dy <= h / 2,
            Form::Grotto => dx * dx * h * h + dy * dy * w * w <= w * w * h * h + w * h && dx + dy < w + h - 1,
            Form::Kiln => dx + dy <= w + h - 2,
            _ => true,
        }
    }
}

pub(super) fn elevations(chapter: Chapter) -> [f32; 4] {
    match chapter {
        Chapter::Burrow => [0.0, 0.36, 0.72, 0.0],
        Chapter::Foundry => [0.0, 0.54, 0.18, -0.36],
        Chapter::Roots => [0.0, -0.36, 0.18, 0.72],
        Chapter::Survey => [0.0, -0.36, -0.72, -1.08],
        Chapter::Relay => [0.0, 0.54, 1.08, 0.54],
        Chapter::Vault => [0.0, 0.54, 0.0, -0.72],
        Chapter::Spillway => [0.0, -0.36, 0.36, -0.72],
    }
}

pub(super) fn carve_room(b: &mut Builder, room: Room, floor: f32) {
    use Form::*;
    let (x, y) = room.center;
    let (l, t, r, bt) = room.bounds();
    let (rx, ry) = room.radius;
    let roof = match room.form {
        Well | Tower => 3.7,
        Chapel | Kiln => 3.15,
        Court | Cloister => 2.75,
        Grotto => 2.1,
        _ => 1.95,
    };
    for row in t..=bt {
        for col in l..=r {
            let dx = col.abs_diff(x);
            let dy = row.abs_diff(y);
            if !room.contains_floor(dx, dy) {
                continue;
            }
            let (rise, headroom) =
                super::architecture::profile(room, dx, dy).unwrap_or_else(|| match room.form {
                    Well => (-0.14 * ((rx - dx).min(ry - dy).min(3) as f32), roof),
                    Chapel => (0.0, roof - 0.18 * (dy as f32)),
                    Bridge if dy >= 2 => (
                        0.14 * (dy.saturating_sub(2).min(rx - dx).min(ry - dy).min(3) as f32),
                        1.85,
                    ),
                    Cloister if dx >= rx - 2 || dy >= ry - 2 => (0.14, 1.75),
                    Grotto => (0.0, roof + 0.12 * ((rx - dx).min(ry - dy).min(6) as f32)),
                    _ => (0.0, roof),
                });
            let cell = (col, row, col, row);
            b.room(cell, floor + headroom);
            b.geometry.set_floor(cell, floor + rise);
        }
    }
    super::architecture::supports(b, room);
    let columns: &[(isize, isize)] = match room.form {
        _ if matches!(room.set_piece, super::itineraries::SetPiece::Overlook(..)) => &[],
        Court => &[(-5, -4), (5, -4), (-5, 4), (5, 4)],
        // Keep the sight line from the central aisle to the lens clear.
        Cloister if room.set_piece.has_bench() => &[(-5, -3), (-5, 3), (5, -3), (5, 3)],
        Cloister => &[(-5, -3), (0, -3), (5, -3), (-5, 3), (0, 3), (5, 3)],
        Kiln => &[(-5, -3), (5, -3)],
        Chapel if room.set_piece.has_bench() => &[],
        Chapel => &[(-6, -3), (-6, 3)],
        _ => &[],
    };
    for &(dx, dy) in columns {
        let p = (x.wrapping_add_signed(dx), y.wrapping_add_signed(dy));
        if b.tiles[p.1][p.0] == b'.' {
            b.tiles[p.1][p.0] = if dy == -3 && dx != 0 { super::PIER } else { b'M' };
        }
    }
    // Mount a light on the first solid cell beyond each flank.
    for col in [x - rx / 2, x + rx / 2] {
        for dir in [-1, 1] {
            let mut row = y;
            while b.tiles[row][col] == b'.' {
                row = row.wrapping_add_signed(dir);
            }
            if b.tiles[row][col] == b'#' && row.abs_diff(y) <= ry + 1 {
                b.tiles[row][col] = b'I';
            }
        }
    }
}

fn line_axis(path: &mut Vec<Cell>, to: Cell) {
    let mut p = *path.last().unwrap();
    debug_assert!(p.0 == to.0 || p.1 == to.1);
    while p != to {
        p = (
            p.0.wrapping_add_signed((to.0 as isize - p.0 as isize).signum()),
            p.1.wrapping_add_signed((to.1 as isize - p.1 as isize).signum()),
        );
        path.push(p);
    }
}

fn passage(from: Cell, to: Cell, organic: bool, transverse_aisle: bool, bow: isize) -> Vec<Cell> {
    let mut path = vec![from];
    let (dx, dy) = (to.0.abs_diff(from.0), to.1.abs_diff(from.1));
    if organic {
        let n = dx.max(dy);
        for i in 1..=n {
            let mut next = (
                (from.0 * (n - i) + to.0 * i + n / 2) / n,
                (from.1 * (n - i) + to.1 * i + n / 2) / n,
            );
            // Follow one bank of the stream, bending back to the marked crossing.
            let shift = 4 * bow * i as isize * (n - i) as isize / (n * n) as isize;
            if dx > dy {
                next.1 = next.1.wrapping_add_signed(shift);
            } else {
                next.0 = next.0.wrapping_add_signed(shift);
            }
            let prev = *path.last().unwrap();
            line_axis(&mut path, (next.0, prev.1));
            line_axis(&mut path, next);
        }
    } else if dx >= dy && !transverse_aisle {
        let x = (from.0 + to.0) / 2;
        line_axis(&mut path, (x, from.1));
        line_axis(&mut path, (x, to.1));
        line_axis(&mut path, to);
    } else {
        let y = (from.1 + to.1) / 2;
        line_axis(&mut path, (from.0, y));
        line_axis(&mut path, (to.0, y));
        line_axis(&mut path, to);
    }
    path
}

pub(super) fn connect(
    b: &mut Builder,
    chapter: Chapter,
    rooms: &[Room],
    index: usize,
    levels: (f32, f32),
    gate: Option<usize>,
    arrival: &mut Cell,
) -> Option<sectors::Link> {
    let a = rooms[index];
    let z = rooms[index + 1];
    let organic = gate.is_none() && matches!(chapter, Chapter::Roots | Chapter::Survey);
    let path = if a.set_piece == super::itineraries::SetPiece::SeedVault {
        // The dry channel skirts the root. The seed opens a direct crossing between its two banks.
        let mut path = vec![a.center];
        let bend = a.center.1 + 16;
        line_axis(&mut path, (a.center.0, bend));
        line_axis(&mut path, (z.center.0, bend));
        line_axis(&mut path, z.center);
        path
    } else if chapter == Chapter::Spillway && matches!(z.form, Form::Well) && gate.is_none() {
        // Reach a gauge along its outer bank. Keep the inlet steps clear of the
        // shutter ramp that doubles back along the inside of the reservoir.
        let mut path = vec![a.center];
        line_axis(&mut path, (z.center.0, a.center.1));
        line_axis(&mut path, z.center);
        path
    } else {
        // Cross the pipe run at working chambers; longer feeder galleries follow its spine.
        let transverse = chapter == Chapter::Vault
            && a.center.1 != z.center.1
            && !matches!(a.form, Form::Bridge | Form::Cloister | Form::Grotto);
        use super::itineraries::SetPiece;
        let bow = match (a.form, z.form) {
            (Form::Grove, _) | (_, Form::Grove) => 4,
            (Form::Well, _) | (_, Form::Well) => -3,
            (Form::Grotto, _) | (_, Form::Grotto) => 3,
            _ => 0,
        };
        let open_run = gate.is_none() && a.set_piece == SetPiece::None && z.set_piece == SetPiece::None;
        let diagonal = open_run
            && matches!(chapter, Chapter::Burrow | Chapter::Spillway)
            && matches!(a.form, Form::Weir | Form::Well | Form::Terrace | Form::Grotto);
        passage(
            a.center,
            z.center,
            organic || diagonal,
            transverse,
            if open_run { bow } else { 0 },
        )
    };
    let first = path.iter().position(|&p| !a.contains_box(p, 0)).unwrap();
    let last = path.iter().rposition(|&p| !z.contains_box(p, 0)).unwrap();
    *arrival = path[last];
    let radius =
        if gate.is_none() && matches!(chapter, Chapter::Spillway | Chapter::Foundry) && index % 3 == 1 {
            2
        } else {
            1
        };
    for (i, &(x, y)) in path.iter().enumerate() {
        let fraction = (i.saturating_sub(first) as f32 / (last - first).max(1) as f32).min(1.0);
        let height = levels.0 + (levels.1 - levels.0) * (fraction * 6.).round() / 6.;
        let area = (x - radius, y - radius, x + radius, y + radius);
        b.room(area, height + 1.65);
        b.geometry.set_floor(area, height);
    }
    // Give long service passages a distinct section, without changing either threshold.
    if gate.is_none() && last >= first + 10 {
        let (height, roof, span) = match chapter {
            Chapter::Burrow => (0.15, 2.4, 4),
            Chapter::Foundry => (-0.14, 1.48, 3),
            Chapter::Roots => (-0.14, 2.22, 4),
            Chapter::Survey => (0.17, 2.95, 5),
            Chapter::Relay => (0.14, 2.4, 3),
            Chapter::Vault => (-0.17, 1.44, 4),
            Chapter::Spillway => (0.17, 2.8, 5),
        };
        // Measure the grade across the whole strip. A step at a corner must also be
        // walkable across the inside of the bend, where successive stamps overlap.
        for &(x, y) in &path[first..=last] {
            for py in y - radius..=y + radius {
                for px in x - radius..=x + radius {
                    if b.tiles[py][px] != b'.' {
                        continue;
                    }
                    // Include the other rooms at switchbacks so the landing on the
                    // inside of a turn never meets a step taller than one riser.
                    let grade = rooms
                        .iter()
                        .map(|r| {
                            px.abs_diff(r.center.0)
                                .saturating_sub(r.radius.0)
                                .max(py.abs_diff(r.center.1).saturating_sub(r.radius.1))
                        })
                        .min()
                        .unwrap()
                        .saturating_sub(1)
                        .min(span);
                    let at = (px, py, px, py);
                    let floor = levels.0 + height * grade as f32;
                    b.geometry.set_floor(at, floor);
                    b.geometry
                        .set_ceiling(at, floor + if grade == span { roof } else { 1.7 });
                }
            }
        }
    }
    // The light and the control are both approached from the outgoing room.
    let midpoint = (first + last) / 2;
    let straight = (3..path.len() - 3)
        .filter(|&i| path[i - 3].0 == path[i + 3].0 || path[i - 3].1 == path[i + 3].1)
        .filter(|&i| rooms.iter().all(|r| !r.contains_box(path[i], 1)))
        .min_by_key(|&i| i.abs_diff(midpoint));
    let offset = |p: Cell, dx: isize, dy: isize| (p.0.wrapping_add_signed(dx), p.1.wrapping_add_signed(dy));
    if gate.is_none() {
        if let Some(i) = straight {
            let (x, y) = path[i];
            let horiz = path[i - 1].1 == path[i + 1].1;
            let p = if horiz {
                (x, y - radius - 1)
            } else {
                (x + radius + 1, y)
            };
            if b.tiles[p.1][p.0] == b'#' {
                b.tiles[p.1][p.0] = b'I';
            }
        }
        return None;
    }
    let stage = gate.unwrap();
    let i = straight.unwrap_or_else(|| {
        panic!(
            "{} needs a straight shutter approach after {}",
            chapter.title(),
            a.name
        )
    });
    let (x, y) = path[i];
    let (dx, dy) = (
        path[i + 1].0 as isize - x as isize,
        path[i + 1].1 as isize - y as isize,
    );
    let normal = (-dy, dx);
    let side = |p: Cell, n: isize| offset(p, normal.0 * n, normal.1 * n);
    let stand = side(path[i - 2], 1);
    let panel = side(path[i - 2], 2);
    b.tiles[panel.1][panel.0] = sectors::PANELS[stage];
    let gate_cells = Box::leak(Box::new([side((x, y), -1), (x, y), side((x, y), 1)]));
    Some(sectors::Link {
        destination: z.name,
        panel,
        stand: center(stand),
        gate_groups: Box::leak(Box::new([&gate_cells[..]])),
    })
}

pub(super) fn seed_cut(b: &mut Builder, from: Room, to: Room, floor: f32) -> Cell {
    let (left, y) = from.center;
    let right = to.center.0;
    assert!(left < right && y == to.center.1);
    let cut = (left, y - 1, right, y + 1);
    b.room(cut, floor + 1.65);
    b.geometry.set_floor(cut, floor);
    let x = left + from.radius.0 + 2;
    for row in &mut b.tiles[y - 1..=y + 1] {
        row[x] = b'G';
    }
    (x, y)
}

pub(super) fn extent(b: &Builder) -> Cell {
    let mut max = (0, 0);
    for (y, row) in b.tiles.iter().enumerate() {
        for (x, &t) in row.iter().enumerate() {
            if t != b'#' {
                max = (max.0.max(x), max.1.max(y));
            }
        }
    }
    ((max.0 + 3).min(W), (max.1 + 3).min(H))
}
