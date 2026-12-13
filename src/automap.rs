use super::*;

const HEADER_HEIGHT: i32 = 68;

pub fn survey(level: &Map, seen: &mut world::TileSet, pos: Point, angle: f32, core: bool) {
    // Follow the same solid cells as the player view. Solid doors stop discovery.
    for ray in -28..=28 {
        let heading = angle + ray as f32 * 0.026;
        trace(level, pos, heading.cos(), heading.sin(), core, |x, y, edge| {
            if edge.distance <= 12.0 || (x, y) == (pos.x as i32, pos.y as i32) {
                seen.insert(x, y);
            }
        });
    }
}

fn hidden(g: &Game, x: i32, y: i32) -> bool {
    g.chapter == Chapter::Burrow && burrow::hearth::hidden_on_automap(g, x, y)
}
fn known(g: &Game, x: i32, y: i32) -> bool {
    if hidden(g, x, y) {
        return false;
    }
    g.survey.contains(x, y)
}

fn line(frame: &mut [u32], from: (i32, i32), to: (i32, i32), factor: usize, color: u32) {
    let (mut x, mut y) = from;
    let (x2, y2) = to;
    let dx = (x2 - x).abs();
    let dy = -(y2 - y).abs();
    let (sx, sy) = ((x2 - x).signum(), (y2 - y).signum());
    let mut error = dx + dy;
    loop {
        let half = factor as i32;
        rect_on(frame, WIDTH * factor, HEIGHT * factor, x - half, y - half, half * 2, half * 2, color);
        if (x, y) == to {
            break;
        }
        let next = error * 2;
        if next >= dy {
            error += dy;
            x += sx;
        }
        if next <= dx {
            error += dx;
            y += sy;
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum View {
    #[default]
    Overview,
    Local,
}

impl View {
    pub fn scroll(&mut self, steps: i32) {
        if steps > 0 {
            *self = Self::Local;
        }
        if steps < 0 {
            *self = Self::Overview;
        }
    }
}

#[derive(Clone, Copy)]
struct LabelBox {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

impl LabelBox {
    fn overlaps(self, other: Self) -> bool {
        self.left < other.right && other.left < self.right && self.top < other.bottom && other.top < self.bottom
    }
}

fn discovered_landmarks(g: &Game) -> impl Iterator<Item = &'static Landmark> + '_ {
    g.chapter.definition().landmarks.iter().filter(|mark| known(g, mark.tile.0, mark.tile.1))
}

mod stations;

fn draw_landmarks(
    g: &Game,
    frame: &mut [u32],
    factor: usize,
    at: impl Fn(i32, i32) -> (i32, i32),
    tile_size: i32,
    player: (i32, i32),
) {
    let mut occupied = Vec::new();
    let (px, py) = player;
    let arrow = LabelBox { left: px - 13, top: py - 13, right: px + 14, bottom: py + 14 };
    let text_scale = if tile_size >= 24 * factor as i32 { 2 } else { 1 };
    let stations = stations::discovered(g);
    for pin in &stations {
        let (x, y) = at(pin.tile.0, pin.tile.1);
        let x = (x + tile_size / 2) / factor as i32;
        let y = (y + tile_size / 2) / factor as i32;
        if let Some(bounds) = pin.draw(frame, factor, (x, y), text_scale == 2, arrow, &occupied) {
            occupied.push(bounds);
        }
    }
    let plan = sectors::plan(g.chapter);
    let room = plan.room.landmark;
    let exit = plan.exit.stand;
    let additions = [
        Landmark { tile: (room.0 as i32, room.1 as i32), label: plan.room.name },
        Landmark { tile: (exit.x as i32, exit.y as i32), label: "EXIT" },
    ];
    let additions = additions.iter().filter(|mark| known(g, mark.tile.0, mark.tile.1));
    let levers = ["Gate 1 Lever", "Gate 2 Lever", "Gate 3 Lever"];
    let levers = plan.links.iter().zip(levers).enumerate().filter_map(|(index, (link, label))| {
        let panel = (link.panel.0 as i32, link.panel.1 as i32);
        let stand = (link.stand.x as i32, link.stand.y as i32);
        known(g, panel.0, panel.1).then_some((stand, label, sectors::COLORS[index + 1]))
    });
    let root_shortcut = (g.chapter == Chapter::Roots)
        .then(|| {
            let (x, y) = linear_campaign::mission(g.chapter).seed_gate.expect("Roots has a seed gate");
            (x as i32, y as i32)
        })
        .filter(|&(x, y)| known(g, x, y))
        .map(|tile| {
            (
                tile,
                if g.map_progress.core_gate >= OPEN_TIME { "Seed Shortcut Open" } else { "Seed Shortcut Locked" },
                0xb2d9be,
            )
        });
    let coordinates = |mark: &Landmark| (mark.tile, mark.label, 0xdec9ab);
    for (mark_tile, mark_label, color) in
        root_shortcut.into_iter().chain(levers).chain(additions.map(coordinates)).chain(
            discovered_landmarks(g)
                .filter(|m| !stations.iter().any(|p| p.tile.0.abs_diff(m.tile.0) + p.tile.1.abs_diff(m.tile.1) <= 1))
                .map(coordinates),
        )
    {
        let (x, y) = at(mark_tile.0, mark_tile.1);
        let cx = (x + tile_size / 2) / factor as i32;
        let cy = (y + tile_size / 2) / factor as i32;
        if !(0..WIDTH as i32).contains(&cx) || !(HEADER_HEIGHT..HEIGHT as i32).contains(&cy) {
            continue;
        }
        let text = mark_label;
        let width = text.len() as i32 * 6 * text_scale;
        let height = 8 * text_scale;
        let separate = 19 + height / 2;
        for offset in [0, -separate, separate] {
            let left = cx - width / 2;
            let top = cy - height / 2 + offset;
            let label = LabelBox { left: left - 3, top: top - 2, right: left + width + 3, bottom: top + height + 2 };
            if label.left < 5
                || label.right > WIDTH as i32 - 5
                || label.top < HEADER_HEIGHT + 5
                || label.bottom > HEIGHT as i32 - 5
                || label.overlaps(arrow)
                || occupied.iter().any(|&other| label.overlaps(other))
            {
                continue;
            }
            ui_rect(frame, factor, label.left, label.top, label.right - label.left, label.bottom - label.top, 0x211a18);
            ui_label(frame, factor, left, top, text, text_scale, color);
            occupied.push(label);
            break;
        }
    }
}

pub fn render(level: &Map, g: &Game, frame: &mut [u32], factor: usize) {
    render_view(level, g, frame, factor, View::Overview, "Tab");
}

pub fn render_view(level: &Map, g: &Game, frame: &mut [u32], factor: usize, view: View, map_key: &str) {
    let scale = factor as i32;
    let stride = WIDTH * factor;
    let rows = HEIGHT * factor;
    let (columns, lines) = g.chapter.extent();
    let map_height = HEIGHT as i32 - HEADER_HEIGHT - 18;
    let fitted = ((WIDTH as i32 - 48) / columns as i32).min(map_height / lines as i32).clamp(1, 19);
    let tile_size = match view {
        View::Overview => fitted,
        View::Local => (2 * fitted).max(24),
    } * scale;
    const WALL: u32 = 0xd68160;
    const STEP: u32 = 0x9b7052;
    const CLOSED: u32 = 0xffbd62;
    const OPEN: u32 = 0xa59464;
    let (ox, oy) = match view {
        View::Overview => (
            (stride as i32 - columns as i32 * tile_size) / 2,
            (HEADER_HEIGHT + 9 + map_height / 2) * scale - lines as i32 * tile_size / 2,
        ),
        View::Local => (
            stride as i32 / 2 - (g.pos.x * tile_size as f32).round() as i32,
            (rows as i32 + HEADER_HEIGHT * scale) / 2 - (g.pos.y * tile_size as f32).round() as i32,
        ),
    };
    let visible_cells = |origin: i32, pixels: i32, count: usize| {
        let first = (-origin).div_euclid(tile_size).clamp(0, count as i32);
        let end = ((pixels - 1 - origin).div_euclid(tile_size) + 1).clamp(0, count as i32);
        first..end
    };
    let xs = visible_cells(ox, stride as i32, columns);
    let ys = visible_cells(oy, rows as i32, lines);
    let at = |x: i32, y: i32| (ox + x * tile_size, oy + y * tile_size);
    frame.fill(0x151013);
    if tile_size >= 7 * scale {
        for x in (ox.rem_euclid(tile_size)..stride as i32).step_by(tile_size as usize) {
            rect_on(frame, stride, rows, x, 0, 1, rows as i32, 0x21181b);
        }
        for y in (oy.rem_euclid(tile_size)..rows as i32).step_by(tile_size as usize) {
            rect_on(frame, stride, rows, 0, y, stride as i32, 1, 0x21181b);
        }
    }
    let base = g.chapter.layout();
    let zones = sectors::zones(g.chapter);
    for y in ys.clone() {
        for x in xs.clone() {
            if !known(g, x, y) || solid(level, x, y, g.core) {
                continue;
            }
            let (left, top) = at(x, y);
            let height = (level.floor_at(x, y) * 15.0).round() as i32;
            let intensity = (height + 29).clamp(20, 46) as u32;
            let sector = sectors::at(zones, x, y);
            let fill = sectors::surfaces::mix(
                rgb(intensity, intensity, intensity),
                sectors::COLORS[sector],
                if sector == 0 { 18 } else { 40 },
            );
            let inset = i32::from(tile_size >= 7 * scale);
            rect_on(frame, stride, rows, left + inset, top + inset, tile_size - inset, tile_size - inset, fill);
        }
    }
    for y in ys {
        for x in xs.clone() {
            if !known(g, x, y) || solid(level, x, y, g.core) {
                continue;
            }
            let (left, top) = at(x, y);
            let (right, bottom) = at(x + 1, y + 1);
            for (dx, dy, from, to) in [
                (-1, 0, (left, top), (left, bottom)),
                (1, 0, (right, top), (right, bottom)),
                (0, -1, (left, top), (right, top)),
                (0, 1, (left, bottom), (right, bottom)),
            ] {
                let (nx, ny) = (x + dx, y + dy);
                let next = tile(&base, nx, ny);
                let sector = sectors::gate_index(tile(level, nx, ny));
                let door = sector.is_some()
                    || match next {
                        b'G' | b'D' | b'F' | b'5' | b'6' | b'd' => true,
                        _ => false,
                    };
                if door {
                    let color = sector.map_or_else(
                        || if solid(level, nx, ny, g.core) { CLOSED } else { OPEN },
                        |i| sectors::COLORS[i + 1],
                    );
                    let unit = (to.0 - from.0, to.1 - from.1);
                    let inset =
                        |margin: i32| (from.0 + unit.0 * margin / tile_size, from.1 + unit.1 * margin / tile_size);
                    let margin = (tile_size / 4).min(3 * scale);
                    line(frame, inset(margin), inset(tile_size - margin), factor, color);
                } else if hidden(g, nx, ny) || solid(level, nx, ny, g.core) {
                    line(frame, from, to, factor, WALL);
                } else if known(g, nx, ny) && (level.floor_at(nx, ny) - level.floor_at(x, y)).abs() > 0.01 {
                    line(frame, from, to, factor, STEP);
                }
            }
        }
    }
    for (index, link) in sectors::plan(g.chapter).links.iter().enumerate() {
        if g.map_progress.sector_gates[index] < OPEN_TIME {
            continue;
        }
        for (x, y) in link.gate_tiles() {
            if known(g, x as i32, y as i32) && !solid(level, x as i32, y as i32, g.core) {
                let (left, top) = at(x as i32, y as i32);
                let size = (tile_size / 3).clamp(1, 3 * scale);
                let inset = (tile_size - size) / 2;
                rect_on(frame, stride, rows, left + inset, top + inset, size, size, sectors::COLORS[index + 1]);
            }
        }
    }

    let px = ox as f32 + g.pos.x * tile_size as f32;
    let py = oy as f32 + g.pos.y * tile_size as f32;
    draw_landmarks(
        g,
        frame,
        factor,
        at,
        tile_size,
        ((px / scale as f32).round() as i32, (py / scale as f32).round() as i32),
    );
    let (sin, cos) = g.angle.sin_cos();
    let arrow = |forward: f32, side: f32| {
        (
            (px + (forward * cos - side * sin) * factor as f32).round() as i32,
            (py + (forward * sin + side * cos) * factor as f32).round() as i32,
        )
    };
    let tip = arrow(11.0, 0.0);
    let left = arrow(-6.0, -6.0);
    let right = arrow(-6.0, 6.0);
    for (from, to) in [(tip, left), (tip, right), (left, right)] {
        line(frame, from, to, factor, 0xffefd0);
    }
    ui_rect(frame, factor, 0, 0, WIDTH as i32, HEADER_HEIGHT, 0x211819);
    ui_rect(frame, factor, 0, 37, WIDTH as i32, 1, 0x523733);
    ui_rect(frame, factor, 0, HEADER_HEIGHT - 1, WIDTH as i32, 1, 0x695048);
    ui_label(frame, factor, 24, 12, g.chapter.title(), 2, 0xe5c7ab);
    let hint = match view {
        View::Overview => "Wheel up  Detail",
        View::Local => "Wheel down  Overview",
    };
    ui_center(frame, factor, WIDTH as i32 / 2, 12, hint, 2, 0xd7b39d);
    let close = format!("{map_key}  Close");
    let left = WIDTH as i32 - 24 - close.len() as i32 * 12;
    ui_label(frame, factor, left, 12, &close, 2, 0xe5c7ab);
    let player_sector = sectors::at(zones, g.pos.x.floor() as i32, g.pos.y.floor() as i32);
    for (index, name) in [sectors::NAMES[0], "Gate 1", "Gate 2", "Gate 3"].into_iter().enumerate() {
        let left = WIDTH as i32 / 2 - 278 + index as i32 * 144;
        let active = index == player_sector;
        let color = sectors::COLORS[index];
        ui_rect(frame, factor, left, 42, 124, 20, if active { 0x473431 } else { 0x2d2323 });
        if index == 0 {
            ui_rect(frame, factor, left + 5, 48, 8, 8, color);
        } else {
            for row in 0..5 {
                ui_rect(frame, factor, left + 9 - row, 47 + row * 2, row * 2 + 1, 2, color);
            }
        }
        let status = if active {
            "Here"
        } else if index == 0 || g.map_progress.sector_gates[index - 1] >= OPEN_TIME {
            "Open"
        } else if g.map_progress.sector_gates[index - 1] > 0.0 {
            "Opening"
        } else {
            "Locked"
        };
        ui_label(
            frame,
            factor,
            left + 19,
            48,
            &format!("{name}  {status}"),
            1,
            if active { 0xffefd0 } else { 0xceb5a4 },
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn foundry_names_require_exploration_of_the_individual_floor_anchors() {
        let chapter = Chapter::Foundry;
        let mut game = chapter.begin(None);
        let map = chapter.layout();
        assert_eq!(discovered_landmarks(&game).count(), 0);
        let marks = &chapter.definition().landmarks;
        assert!(!marks.is_empty());
        for (i, mark) in marks.iter().enumerate() {
            let (x, y) = mark.tile;
            assert!(!solid(&map, x, y, false));
            assert!(game.survey.insert(x, y));
            let visible = discovered_landmarks(&game).collect::<Vec<_>>();
            assert_eq!(visible.len(), i + 1);
            assert_eq!(visible[i].label, mark.label);
        }
    }

    #[test]
    fn survey_and_navigation_cross_column_64_without_leaking_through_cover() {
        static FLAT: Geometry = Geometry::flat();
        let mut tiles = [[b'#'; W]; H];
        tiles[64][61..=65].fill(b'.');
        tiles[64][67] = b'.';
        let map = Map::new(tiles, &FLAT);
        let eye = point(62.5, 64.5);
        let end = point(65.5, 64.5);
        let beyond = point(67.5, 64.5);
        let mut seen = world::TileSet::empty();
        survey(&map, &mut seen, eye, 0.0, false);
        for x in 62..=65 {
            assert!(seen.contains(x, 64));
        }
        for (x, y) in [(0, 64), (1, 64), (63, 63), (66, 64), (67, 64)] {
            assert!(!seen.contains(x, y));
        }
        assert!(visible(&map, eye, end, false));
        assert!(!visible(&map, eye, beyond, false));
        assert_eq!(route(&map, eye, end, false).last(), Some(&end));
        assert!(route(&map, eye, beyond, false).is_empty());
        let mut pos = eye;
        walk(&map, &mut pos, 6.0, 0.0, false);
        assert!(pos.x > 65.0 && pos.x < 66.0);
    }

    #[test]
    fn local_view_centers_the_player_and_preserves_undiscovered_floor() {
        let chapter = Chapter::Burrow;
        let map = chapter.layout();
        let mut game = chapter.begin(None);
        game.angle = 0.0;
        let (x, y) = (game.pos.x.floor() as i32, game.pos.y.floor() as i32);
        let mut viewport = View::default();
        viewport.scroll(2);
        assert_eq!(viewport, View::Local);
        let mut frame = vec![0; WIDTH * HEIGHT];
        render_view(&map, &game, &mut frame, 1, viewport, "Page Down");
        let tip = (HEIGHT + HEADER_HEIGHT as usize) / 2 * WIDTH + WIDTH / 2 + 11;
        assert_eq!(frame[tip], 0xffefd0);
        let hidden = frame.clone();
        game.survey.insert(x, y);
        render_view(&map, &game, &mut frame, 1, viewport, "Page Down");
        assert_ne!(frame, hidden);
        assert!(!game.survey.contains(x + 1, y));
        viewport.scroll(0);
        assert_eq!(viewport, View::Local);
        viewport.scroll(-3);
        assert_eq!(viewport, View::Overview);
    }
}
