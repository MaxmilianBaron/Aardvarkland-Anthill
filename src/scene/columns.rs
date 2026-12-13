use super::materials::{Plane, Wall, WallFace};
use super::*;

#[derive(Clone, Copy)]
struct Ray {
    x: f32,
    cy: f32,
    dx: f32,
    dy: f32,
    rx: f32,
    ry: f32,
    focal: f32,
    eye: f32,
    ray_length: f32,
}

impl Ray {
    #[inline]
    fn shade_at(&self, color: u32, position: Point, range: f32, roof: bool) -> u32 {
        let lit = lighting::ambient(color, position, range, roof);
        let brightest = ((lit >> 16) & 255).max((lit >> 8) & 255).max(lit & 255);
        let gain = if roof { 210 + brightest / 7 } else { 222 + brightest / 8 };
        rgb(((lit >> 16) & 255) * gain / 255, ((lit >> 8) & 255) * gain / 255, (lit & 255) * gain / 255)
    }
}

impl Scene {
    pub(super) fn draw_ray(&self, x: f32, column: &mut [u32], depth: &mut [f32; RAY_HEIGHT]) -> f32 {
        let (cx, cy, dx, dy, focal) = (self.cx, self.cy, self.dx, self.dy, self.focal);
        let u = (x - cx) / focal;
        let (rx, ry) = (dx - dy * u, dy + dx * u);
        let eye = self.floor + 0.56;
        let ray = Ray { x, cy, dx, dy, rx, ry, focal, eye, ray_length: rx.hypot(ry) };
        let column = &mut column[..self.rows];
        let depth = &mut depth[..self.rows];

        let wall_distance = self.draw_surfaces(ray, column, depth);
        self.draw_floor_marks(ray, column, depth, wall_distance);
        torches::RayColumn {
            ray: point(rx, ry),
            right: point(-dy, dx),
            eye,
            horizon: cy,
            focal,
            pixels: column,
            depth,
        }
        .draw(&self.sconces);
        self.draw_props(ray, column, depth, wall_distance);
        self.draw_debris(ray, column, depth);
        self.draw_actors(ray, column, depth, wall_distance);
        self.draw_burrows(ray, column, depth, wall_distance);
        self.draw_acid(ray, column, depth);
        wall_distance
    }

    fn ground_at(&self, x: i32, y: i32) -> f32 {
        self.map.floor_at(x, y)
    }

    fn draw_surfaces(&self, ray: Ray, column: &mut [u32], depth: &mut [f32]) -> f32 {
        let Ray { cy, rx, ry, focal, eye, .. } = ray;
        let hud = column.len() as i32;
        let dark = self.dark;
        let map_definition = self.chapter.definition();
        let sectors = sectors::zones(self.chapter);

        let layout = sectors::plan(self.chapter);
        let mission = linear_campaign::mission(self.chapter);
        let cabinet = mission.workshop.map(|bench| bench.cabinet());
        let room = &layout.room;
        let portal = &layout.exit;
        let mut enter = 0.024;
        trace(&self.view_map, self.pos, rx, ry, self.core, |tx, ty, edge| {
            let in_portal = portal.contains(tx, ty);
            let in_hearth = self.chapter == Chapter::Burrow && burrow::hearth::contains(tx, ty);
            let in_room = room.contains(tx, ty);
            let portal_orientation = in_portal.then_some(portal.approach.x != portal.stand.x);
            let room_light = self.illumination.patch(tx, ty);
            let sector = sectors::at(sectors, tx, ty);
            let hole = if (0..W as i32).contains(&tx) && (0..H as i32).contains(&ty) {
                self.open_burrows[ty as usize * W + tx as usize]
            } else {
                None
            };
            let exit = edge.distance.max(enter);
            let low = self.ground_at(tx, ty);
            let high = self.map.ceiling_at(tx, ty);
            let project = |z: f32, t: f32| cy + (eye - z) * focal / t;
            for (height, is_roof) in [(low, false), (high, true)] {
                // A plane is visible from its exposed side, including lower ceilings viewed from a ledge.
                if (is_roof && eye >= height) || (!is_roof && eye <= height) {
                    continue;
                }
                let near = project(height, enter);
                let far = project(height, exit);
                let first = near.min(far).ceil().max(0.0) as usize;
                let end = near.max(far).ceil().min(hud as f32) as usize;
                if first >= end {
                    continue;
                }

                let desk = cabinet.filter(|c| {
                    if is_roof {
                        return false;
                    }
                    let x = tx - c.wall.0 as i32;
                    let y = ty - c.wall.1 as i32;
                    let (dx, dy) = (c.face.0 as i32, c.face.1 as i32);
                    dx * x + dy * y == 0 && (-2..=1).contains(&(dx * y - dy * x))
                });
                let plane = if let Some(c) = desk {
                    Plane::Counter(self.chapter, c)
                } else {
                    Plane::select(self.chapter, in_room, portal_orientation)
                };
                for y in first..end {
                    let t = (eye - height) * focal / (y as f32 - cy);
                    if t >= depth[y] {
                        continue;
                    }
                    depth[y] = t;
                    let wx = self.pos.x + rx * t;
                    let wy = self.pos.y + ry * t;
                    let mut c = plane.sample(wx, wy, t, is_roof, self.time);
                    if !is_roof && in_hearth {
                        if let Some((cloth, alpha)) = burrow::hearth::rug(wx, wy) {
                            c = sectors::surfaces::mix(c, cloth, alpha);
                        }
                    }
                    if !is_roof {
                        if let Some(burrow) = hole {
                            const HOLE: &[u8; 128 * 128 * 4] = include_bytes!("../../assets/burrow-hole.bgra");
                            let u = (wx - burrow.x) / 0.88 + 0.5;
                            let v = (wy - burrow.y) / 0.88 + 0.5;
                            if (0.0..1.0).contains(&u) && (0.0..1.0).contains(&v) {
                                let offset = ((v * 128.0) as usize * 128 + (u * 128.0) as usize) * 4;
                                if HOLE[offset + 3] >= 128 {
                                    c = rgb(HOLE[offset + 2] as u32, HOLE[offset + 1] as u32, HOLE[offset] as u32);
                                }
                            }
                        }
                    }
                    if dark {
                        let lit = ray.shade_at(c, point(wx, wy), t, is_roof);
                        c = if in_portal { sectors::surfaces::mix(lit, c, 115) } else { lit };
                        if sector > 0 && !in_portal {
                            c = sectors::surfaces::mix(c, sectors::COLORS[sector], if is_roof { 13 } else { 22 });
                        }
                    }
                    column[y] = if dark {
                        lighting::illuminate(c, room_light.sample(wx - tx as f32, wy - ty as f32))
                    } else {
                        c
                    };
                }
            }
            let material = tile(&self.map, edge.x, edge.y);
            let next_low = self.ground_at(edge.x, edge.y);
            let next_high = self.map.ceiling_at(edge.x, edge.y);
            if material == b'.'
                && next_low == low
                && next_high == high
                && !solid(&self.view_map, edge.x, edge.y, self.core)
            {
                enter = exit;
                return;
            }
            let blocked = solid(&self.view_map, edge.x, edge.y, self.core);
            let relief = if blocked { ancient_burrow::relief_on_face(self.chapter, edge, rx, ry) } else { None };
            let u = edge.along.rem_euclid(1.0);
            let reverse_u = if edge.side { rx < 0.0 } else { ry > 0.0 };
            let facing_u = if reverse_u { 1.0 - u } else { u };
            let gate = sectors::gate_index(material)
                .map(|index| (index, sectors::gate_face(&self.map, edge, material, reverse_u)));
            let sector_mark = sectors::gate_index(material)
                .or_else(|| sectors::panel_index(material))
                .map(|index| sectors::COLORS[index + 1]);
            let face = (edge.x as usize, edge.y as usize);
            let hidden_handle = matches!(material, b'1'..=b'4' | b'n')
                && map_definition.secrets.iter().any(|secret| {
                    secret.door.material == material
                        && if secret.door.tiles.len() <= 2 {
                            secret.door.tiles.contains(&face)
                        } else {
                            secret.door.tiles[secret.door.tiles.len() / 2] == face
                        }
                });
            let jamb = portal.jamb(edge.x, edge.y, edge.side).and_then(|near_end| {
                let margin = if near_end { 1.0 - u } else { u };
                (margin < 0.23).then_some(margin / 0.23)
            });
            let portal_lintel = !blocked && portal.contains(edge.x, edge.y);
            let bars = material == b'W';
            let sill = low.max(next_low).max(0.0) + 0.04;
            let lintel = (sill + 0.69).min(high.min(next_high));
            let full_window = bars && (edge.along.rem_euclid(1.0) * 5.0).fract() < 0.22;
            let door = self.doors[material as usize].map(|open| if blocked { 0.0 } else { open });
            let bricks = door
                .filter(|_| self.chapter == Chapter::Burrow && face == burrow::hearth::PANEL)
                .map(|open| burrow::hearth::door::Column::new(open, u));
            let empty = (0.0, 0.0, None);
            let floor_band = (low, low.max(next_low), None);
            let ceiling_band = (high.min(next_high), high, None);
            let frame_height = (high - low).max(0.001);
            let bands = if bricks.is_some() {
                [(low, high, Some(0.0)), floor_band, ceiling_band]
            } else if let Some(open) = door {
                if open == 0.0 {
                    [(low, high, Some(open)), empty, empty]
                } else {
                    [(low + open * frame_height, high, Some(open)), floor_band, ceiling_band]
                }
            } else if blocked || full_window {
                [(low, high, None), empty, empty]
            } else if bars {
                [(low, sill, None), (lintel, high, None), empty]
            } else {
                [floor_band, ceiling_band, empty]
            };
            let door_top = project(high, exit);
            let door_bottom = project(low, exit);
            let floor = low;
            let surface = WallFace {
                scene: self,
                edge,
                u,
                facing_u,
                material,
                depth: exit,
                in_room,
                direction: point(rx, ry),
                full_window,
                hidden_handle,
            };
            let facade = if blocked || next_high < high {
                mission.facades.iter().find_map(|f| f.coordinate(edge, rx, ry).map(|u| Wall::Facade(f.kind, u)))
            } else {
                None
            };
            let drawer = if next_low - low > 0.4 { cabinet.and_then(|c| c.coordinate(edge, rx, ry)) } else { None };
            let portal_wall = match material {
                _ if facade.is_some() => facade,
                b'?' if portal.faces_panel(edge, rx, ry) => Some(Wall::Exit),
                _ if in_portal || portal_lintel => Some(Wall::Portal(u)),
                _ => jamb.map(Wall::Portal),
            };
            let in_portal_wall = portal_wall.is_some();
            let position = point(self.pos.x + rx * exit, self.pos.y + ry * exit);
            let wall_glow = room_light.sample(position.x - tx as f32, position.y - ty as f32);
            for (low, high, lift) in bands {
                if high - low <= 0.001 {
                    continue;
                }
                // Hardware stays at reach height in galleries with a taller roof.
                let hardware_offset = (floor + 1.12 - high) / 1.12;
                let hardware_scale = (high - low) / 1.12;
                let top = project(high, exit);
                let bottom = project(low, exit);
                let first = top.ceil().max(0.0) as usize;
                let end = bottom.ceil().min(hud as f32) as usize;
                let tag = if door.is_some() && lift.is_none() { b'.' } else { material };
                let texture =
                    drawer.filter(|_| low == floor && !blocked).map(Wall::Cabinet).or(portal_wall).unwrap_or_else(
                        || {
                            if let Some((index, face)) = &gate {
                                Wall::SectorGate { index: *index, face }
                            } else if let Some((tag, u)) = relief {
                                Wall::Relief { tag, u }
                            } else {
                                Wall::for_tile(&surface, tag, layout)
                            }
                        },
                    );
                for y in first..end {
                    if exit > depth[y] {
                        continue;
                    }
                    let v = (y as f32 - top) / (bottom - top).max(0.01);
                    let v = if let Some(lift) = lift {
                        ((y as f32 - door_top) / (door_bottom - door_top).max(0.01) + lift).clamp(0.0, 1.0)
                    } else {
                        v
                    };
                    let hardware_v = hardware_offset + v * hardware_scale;
                    let z = high - v * (high - low);
                    let mut color = if let Some(bricks) = bricks.as_ref().filter(|_| lift.is_some()) {
                        let Some(color) = bricks.sample(v) else {
                            continue;
                        };
                        color
                    } else {
                        texture.sample(&surface, v, hardware_v, z)
                    };
                    depth[y] = exit;
                    if sector_mark == Some(color) {
                        column[y] = color;
                        continue;
                    }
                    if dark {
                        let lit = ray.shade_at(color, position, exit, false);
                        color = if in_portal_wall { sectors::surfaces::mix(lit, color, 174) } else { lit };
                        if sector > 0 && !in_portal_wall && !matches!(material, b'@' | b'%' | b'&' | b'+' | b'=' | b'*')
                        {
                            color = sectors::surfaces::mix(color, sectors::COLORS[sector], 13);
                        }
                    }
                    column[y] = if dark { lighting::illuminate(color, wall_glow) } else { color };
                }
            }
            enter = exit;
        })
        .distance
    }

    fn draw_floor_marks(&self, ray: Ray, column: &mut [u32], depth: &mut [f32], wall_distance: f32) {
        let Ray { cy, dx, dy, rx, ry, focal, eye, ray_length, .. } = ray;
        let hud = column.len() as i32;
        let dark = self.dark;
        for mark in &self.floor_marks {
            let radius = mark.radius;
            let offset = point(mark.pos.x - self.pos.x, mark.pos.y - self.pos.y);
            let projected_depth = offset.x * dx + offset.y * dy;
            let near = projected_depth - radius;
            let far = projected_depth + radius;
            let height = eye - mark.ground;
            if far <= 0.024 || near > wall_distance || height <= 0.0 {
                continue;
            }
            if (offset.x * ry - offset.y * rx).abs() > radius * ray_length {
                continue;
            }
            let start = (cy + focal * height / far).ceil().max(0.0) as usize;
            let end = (cy + focal * height / near.max(0.024)).ceil().min(hud as f32) as usize;
            for y in start..end {
                let t = focal * height / (y as f32 - cy);
                if (depth[y] - t).abs() > 0.008 {
                    continue;
                }
                let wx = self.pos.x + rx * t;
                let wy = self.pos.y + ry * t;
                if (self.ground_at(wx.floor() as i32, wy.floor() as i32) - mark.ground).abs() > 0.01 {
                    continue;
                }
                if let Some((source, alpha)) = mark.sample(wx - mark.pos.x, wy - mark.pos.y) {
                    let source = if dark { ray.shade_at(source, point(wx, wy), t, false) } else { source };
                    let old = column[y];
                    let blend =
                        |shift: u32| (((source >> shift) & 255) * alpha + ((old >> shift) & 255) * (255 - alpha)) / 255;
                    column[y] = rgb(blend(16), blend(8), blend(0));
                }
            }
        }
    }

    fn draw_props(&self, ray: Ray, column: &mut [u32], depth: &mut [f32], wall_distance: f32) {
        let Ray { x, cy, rx, ry, focal, eye, ray_length, .. } = ray;
        let hud = column.len() as i32;
        let dark = self.dark;
        for loot in &self.props {
            let z = loot.depth;
            let height = eye - loot.ground;
            let radius = loot.contact_radius;
            let offset = point(loot.pos.x - self.pos.x, loot.pos.y - self.pos.y);
            if height > 0.0 && z - radius < wall_distance && (offset.x * ry - offset.y * rx).abs() < radius * ray_length
            {
                let far = cy + focal * height / (z + radius);
                let near = cy + focal * height / (z - radius).max(0.024);
                for y in far.ceil().max(0.0) as usize..near.ceil().min(hud as f32) as usize {
                    let t = focal * height / (y as f32 - cy);
                    if (depth[y] - t).abs() > 0.008 {
                        continue;
                    }
                    let wx = self.pos.x + rx * t;
                    let wy = self.pos.y + ry * t;
                    if (self.ground_at(wx.floor() as i32, wy.floor() as i32) - loot.ground).abs() > 0.01 {
                        continue;
                    }
                    let q = ((wx - loot.pos.x).powi(2) + (wy - loot.pos.y).powi(2)) / (radius * radius);
                    if q < 1.0 {
                        let c = column[y];
                        let gain = 255 - (96.0 * (1.0 - q)) as u32;
                        let dim = |shift: u32| ((c >> shift) & 255) * gain / 255;
                        column[y] = rgb(dim(16), dim(8), dim(0));
                    }
                }
            }

            if z >= wall_distance {
                continue;
            }
            let scale = loot.texel_scale;
            let bounds = loot.bounds;
            let offset = (x - loot.x) / scale;
            let source_x = bounds.anchor() + if loot.mirror { -offset } else { offset };
            if source_x < bounds.left as f32 || source_x >= bounds.right as f32 {
                continue;
            }
            let foot = cy + focal * height / z;
            let top = foot - bounds.bottom as f32 * scale;
            let first = (top + bounds.top as f32 * scale - 0.5).ceil().max(0.0) as usize;
            let end = (foot - 0.5).ceil().min(hud as f32) as usize;
            let light = (1.03 / (1.0 + z * 0.08)).max(0.65);
            for y in first..end {
                if z > depth[y] {
                    continue;
                }
                let sy = (((y as f32 + 0.5 - top) / scale) as usize).min(bounds.bottom - 1);
                let i = ((sy >> loot.mip_shift) * loot.edge + (source_x as usize >> loot.mip_shift)) * 4;
                let a = loot.pixels[i + 3];
                if a < 40 {
                    continue;
                }
                let sample = |offset: usize| (loot.pixels[i + offset] as f32 * light).min(255.0) as u32;
                let source = rgb(sample(2), sample(1), sample(0));
                let lit = if dark {
                    let ambient = ray.shade_at(source, loot.pos, z * 0.35, false);
                    let readable = sectors::surfaces::mix(source, ambient, 85);
                    lighting::illuminate(readable, loot.room_glow)
                } else {
                    source
                };
                column[y] = if a == 255 { lit } else { sectors::surfaces::mix(column[y], lit, u32::from(a)) };
                depth[y] = z;
            }
        }
    }

    fn draw_debris(&self, ray: Ray, column: &mut [u32], depth: &mut [f32]) {
        let Ray { x, cy, focal, eye, .. } = ray;
        let hud = column.len() as i32;
        let dark = self.dark;
        for (drop, center, z) in &self.spray {
            let (center, z) = (*center, *z);
            let radius = (drop.size * focal / z).clamp(1.0, 110.0);
            let d = (x - center).abs();
            if d >= radius {
                continue;
            }
            let ground = self.ground_at(drop.pos.x.floor() as i32, drop.pos.y.floor() as i32);
            let u = (x - center) / radius;
            let h = radius
                * if drop.landed {
                    match drop.fragment {
                        1 => 0.62,
                        2 => 0.48,
                        _ => 0.51,
                    }
                } else {
                    0.72
                };
            let y = if drop.landed { cy + (eye - ground) * focal / z - h } else { cy + (eye - drop.z) * focal / z };
            let is_piece = drop.fragment > 0 && drop.pattern != 255;
            let pattern = if drop.species == 4 && is_piece { drop.fragment } else { drop.pattern };
            let rotation = f32::from(pattern) * 2.39996 + (drop.z - self.map.floor(drop.pos)) * 2.2;
            let (sin, cos) = if is_piece && !drop.landed { rotation.sin_cos() } else { (0.0, 1.0) };
            let extent = if drop.landed { 1.0 } else { 1.35 };
            for row in (y - h * extent).ceil().max(0.0) as usize..(y + h * extent).ceil().min(hud as f32) as usize {
                if z > depth[row] {
                    continue;
                }
                let v = (row as f32 - y) / h.max(0.01);
                if is_piece {
                    let tile = if drop.species == 4 {
                        usize::from(drop.fragment.saturating_sub(1)).min(9)
                    } else {
                        fragment_tile(drop)
                    };
                    let sx = ((u * cos - v * sin) * 60.0 + 64.0) as i32;
                    let sy = ((u * sin + v * cos) * 60.0 + 64.0) as i32;
                    if (0..128).contains(&sx) && (0..128).contains(&sy) {
                        let i = ((tile * 128 + sy as usize) * 128 + sx as usize) * 4;
                        let sprite = if drop.species == 4 {
                            include_bytes!("../../assets/flood-regent-debris.bgra").as_slice()
                        } else {
                            ant_models::DEBRIS.as_slice()
                        };
                        if sprite[i + 3] >= ant_models::SOLID_ALPHA {
                            let color = rgb(sprite[i + 2] as u32, sprite[i + 1] as u32, sprite[i] as u32);
                            column[row] = if drop.landed && dark {
                                let ambient = ray.shade_at(color, drop.pos, z, false);
                                let light =
                                    |shift: u32| (((color >> shift) & 255) + ((ambient >> shift) & 255) * 2) / 3;
                                rgb(light(16), light(8), light(0))
                            } else {
                                color
                            };
                            if drop.landed {
                                depth[row] = z;
                            }
                        }
                    }
                    continue;
                }
                let boundary = u * u + v * v;
                let inner = boundary < 0.45;
                if drop.fragment == 3 {
                    let strand = (v - (u * 7.9 + 0.9).sin() * 0.43).abs();
                    if boundary >= 0.58 && strand >= 0.10 * (1.0 - u.abs()) {
                        continue;
                    }
                } else if boundary >= 1.0 {
                    continue;
                }
                let red = match (drop.landed, inner) {
                    (true, true) => 0x5d1a26,
                    (true, false) => 0x3f181d,
                    (false, true) => 0xe84647,
                    (false, false) => 0x972731,
                };
                column[row] = match (drop.fragment, inner) {
                    (1, true) => 0x90613e,
                    (1, false) => 0x3e241e,
                    (2, true) => 0x906a46,
                    (2, false) => 0x523323,
                    (3, true) => 0xa74639,
                    (3, false) => 0x542523,
                    _ => red,
                };
            }
        }
    }

    fn draw_actors(&self, ray: Ray, column: &mut [u32], depth: &mut [f32], wall_distance: f32) {
        let Ray { x, cy, focal, .. } = ray;
        let hud = column.len() as i32;
        let dark = self.dark;
        let (ant_w_px, ant_h_px) = (288, 264);
        for (ant_x, z, ant, pose, mirror) in &self.actors {
            let (ant_x, z, mirror) = (*ant_x, *z, *mirror);
            if z >= wall_distance {
                continue;
            }
            let ant_w = focal
                * (if ant.is_regent() {
                    1.52
                } else if ant.has_shell() {
                    1.30
                } else if !ant.is_worker() {
                    1.18
                } else {
                    0.9
                })
                / z;
            if (x - ant_x).abs() >= ant_w * 0.5 {
                continue;
            }
            let ant_h = ant_w * 0.85 * pose.height;
            let bottom = cy + focal * (self.floor + 0.56 - self.map.floor(ant.pos)) / z;
            let baseline = 87.0 / 88.0;
            let top = bottom - ant_h * (baseline - pose.below_ground);
            let sx = (((x - ant_x + ant_w * 0.5) / ant_w * ant_w_px as f32) as usize).min(ant_w_px - 1);
            let sx = if mirror { ant_w_px - 1 - sx } else { sx };
            for y in top.max(0.0) as usize..bottom.min(hud as f32) as usize {
                let sy = (((y as f32 - top) / ant_h * ant_h_px as f32) as usize).min(ant_h_px - 1);
                let i = pose.sample(sx, sy);
                let sprite = pose.pixels;
                let drip = if ant.death_slime && ant.fall >= 0.33 {
                    let progress = ((ant.fall - 0.33) / 0.28).clamp(0.0, 1.0);
                    let (mouth_x, mouth_y) =
                        [(239.0, 218.0), (216.0, 224.0), (255.0, 220.0), (258.0, 224.0)][ant.species()];
                    let (mouth_x, mouth_y) = if ant.is_regent() { (101.0, 226.0) } else { (mouth_x, mouth_y) };
                    let streak = |origin_x: f32, origin_y: f32, length: f32, width: f32| {
                        let u = sx as f32 - origin_x;
                        let v = sy as f32 - origin_y;
                        let bend = (v * 0.16).sin() * 3.8 + v * 0.18;
                        let edge = (u - bend).abs();
                        (v > 0.0 && v < progress * length && edge < width * (1.0 - v / length * 0.7))
                            .then_some(slime_color(ant.remains_family(), edge < 1.6))
                    };
                    let wound_x = [135.0, 129.0, 122.0, 132.0][ant.species()];
                    if ant.is_regent() {
                        streak(165.0, 207.0, 38.0, 3.0).or_else(|| streak(mouth_x, mouth_y, 32.0, 3.5))
                    } else {
                        streak(wound_x, 167.0, 94.0, 4.0).or_else(|| streak(mouth_x, mouth_y, 58.0, 3.8))
                    }
                } else {
                    None
                };
                if (drip.is_some() || sprite[i + 3] >= pose.cutoff) && z <= depth[y] {
                    let (r, g, b) = if let Some(color) = drip {
                        ((color >> 16) & 255, (color >> 8) & 255, color & 255)
                    } else {
                        (sprite[i + 2] as u32, sprite[i + 1] as u32, sprite[i] as u32)
                    };
                    let shell = if ant.has_shell() {
                        if ant.shell_braced() {
                            rgb(r, g, b)
                        } else {
                            rgb(r * 5 / 6, g * 4 / 5, b * 5 / 6)
                        }
                    } else if ant.is_spitter() {
                        let signal = if ant.spit_target.is_some() && (118..170).contains(&sx) && (56..101).contains(&sy)
                        {
                            23
                        } else {
                            0
                        };
                        rgb((r + signal / 2).min(255), (g + signal).min(255), b)
                    } else if !ant.is_worker() {
                        rgb(r * 9 / 10, g * 9 / 10, (b + 13).min(255))
                    } else {
                        rgb((r + 9).min(255), g, b)
                    };
                    let color = if dark {
                        let under = ray.shade_at(shell, ant.pos, z * 0.23, false);
                        let mix = |shift: u32| ((shell >> shift) & 255) * 3 / 5 + ((under >> shift) & 255) * 2 / 5;
                        rgb(mix(16), mix(8), mix(0))
                    } else {
                        shell
                    };
                    column[y] = color;
                    depth[y] = z;
                }
            }
        }
    }

    fn draw_burrows(&self, ray: Ray, column: &mut [u32], depth: &mut [f32], wall_distance: f32) {
        let Ray { x, cy, focal, eye, .. } = ray;
        let hud = column.len() as i32;
        let dark = self.dark;
        for &(pos, center, z, phase) in &self.burrows {
            const SOIL: &[u8; 192 * 80 * 4 * 4] = include_bytes!("../../assets/burrow-emergence.bgra");
            if z >= wall_distance {
                continue;
            }
            let width = focal * 0.846 / z;
            let u = (x - center) / width + 0.5;
            if !(0.0..1.0).contains(&u) {
                continue;
            }
            let height = width * 80.0 / 192.0;
            let bottom = cy + focal * (eye - self.map.floor(pos)) / z;
            let top = bottom - height * 0.96;
            let sx = (u * 192.0) as usize;
            for y in top.max(0.0).ceil() as usize..bottom.min(hud as f32) as usize {
                if z > depth[y] {
                    continue;
                }
                let sy = (((y as f32 - top) / height) * 80.0) as usize;
                let offset = ((phase * 80 + sy.min(79)) * 192 + sx.min(191)) * 4;
                if SOIL[offset + 3] < 128 {
                    continue;
                }
                let soil = rgb(SOIL[offset + 2] as u32, SOIL[offset + 1] as u32, SOIL[offset] as u32);
                column[y] = if dark { ray.shade_at(soil, pos, z * 0.35, false) } else { soil };
                depth[y] = z;
            }
        }
    }

    fn draw_acid(&self, ray: Ray, column: &mut [u32], depth: &mut [f32]) {
        let Ray { x, cy, focal, eye, .. } = ray;
        let hud = column.len() as i32;
        for (acid, center, z) in &self.acid_effects {
            let (center, z) = (*center, *z);
            let progress = if acid.splash { 1.0 - acid.time / 0.24 } else { 0.0 };
            let radius = (focal * (0.054 + progress * 0.19) / z).clamp(2.0, 65.0);
            let across = (x - center).abs() / radius;
            if across >= 1.0 {
                continue;
            }
            let extent = (1.0 - across * across).sqrt() * radius * if acid.splash { 0.55 } else { 1.0 };
            let row = cy + (eye - acid.height) * focal / z;
            for y in (row - extent).ceil().max(0.0) as usize..(row + extent).ceil().min(hud as f32) as usize {
                if z >= depth[y] {
                    continue;
                }
                let up = (row - y as f32) / radius;
                let color = if acid.splash {
                    if progress > 0.72 || ((y + x as usize / 2) % 7) > 2 {
                        continue;
                    }
                    0xacbe52
                } else if across * across + (up - 0.30).powi(2) * 2.1 < 0.17 {
                    0xf6efab
                } else if across * across + up * up < 0.55 {
                    0xb6d65d
                } else {
                    0x778d37
                };
                column[y] = color;
            }
        }
    }
}
