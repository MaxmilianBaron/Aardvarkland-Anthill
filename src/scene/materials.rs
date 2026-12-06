use super::*;

pub(super) enum Plane {
    Portal { swap_axes: bool },
    Room(sectors::Style),
    Lift,
    Burrow,
    Spillway,
    Stone(fn(f32, f32, bool) -> u32),
}

impl Plane {
    pub fn select(
        chapter: Chapter, room: Option<sectors::Style>, portal: Option<bool>,
        on_lift: bool, burrow_mechanisms: bool,
    ) -> Self {
        if let Some(swap_axes) = portal {
            Self::Portal { swap_axes }
        } else if let Some(style) = room {
            Self::Room(style)
        } else if on_lift {
            Self::Lift
        } else if burrow_mechanisms {
            Self::Burrow
        } else {
            match chapter {
                Chapter::Burrow => Self::Stone(|x, y, roof| ancient_burrow::paving(Chapter::BURROW, x, y, roof)),
                Chapter::Foundry => Self::Stone(foundry::surfaces::plane),
                Chapter::Roots => Self::Stone(roots::surfaces::plane),
                Chapter::Relay => Self::Stone(relay::surfaces::plane),
                Chapter::Vault => Self::Stone(signal_vault::surfaces::plane),
                Chapter::Spillway => Self::Spillway,
                Chapter::Survey => Self::Stone(lost_survey::surfaces::plane),
            }
        }
    }

    #[inline]
    pub fn sample(&self, x: f32, y: f32, depth: f32, roof: bool, time: f32) -> u32 {
        match *self {
            Self::Portal { swap_axes } => {
                let (u, v) = if swap_axes { (y, x) } else { (x, y) };
                sectors::surfaces::portal_plane(u.rem_euclid(1.0), v.rem_euclid(1.0), roof)
            }
            Self::Room(style) => sectors::surfaces::room_plane(style, x, y, roof),
            Self::Lift => {
                let u = x.rem_euclid(1.0);
                if !(0.10..=0.90).contains(&u) { 0x8e6335 }
                else { mine_material(0, u, y.rem_euclid(1.0), 1.04) }
            }
            Self::Burrow => plane_color(x, y, depth, roof, true),
            Self::Spillway => spillway::surfaces::plane(x, y, roof, time),
            Self::Stone(sampler) => sampler(x, y, roof),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn amber_run_ceilings_use_stone_at_former_lamp_locations() {
        let plane = Plane::select(Chapter::BURROW, None, None, false, true);
        for (x, y) in [(1.5, 23.5), (27.5, 6.5)] {
            assert_eq!(plane.sample(x, y, 4.0, true, 0.0),
                       ancient_burrow::paving(Chapter::BURROW, x, y, true));
        }
    }
}

pub(super) struct WallFace<'a> {
    pub scene: &'a Scene,
    pub edge: Hit,
    pub u: f32,
    pub facing_u: f32,
    pub material: u8,
    pub depth: f32,
    pub room_style: Option<sectors::Style>,
    pub direction: Point,
    pub full_window: bool,
    pub hidden_handle: bool,
}

type WallSampler = fn(&WallFace<'_>, f32) -> u32;

#[derive(Clone, Copy)]
pub(super) enum Wall<'a> {
    Exit,
    Origin,
    SurveyHatch,
    Portal(f32),
    SectorGate { index: usize, face: &'a sectors::GateFace },
    SectorLever { index: usize, state: LeverState },
    Room(sectors::Style),
    ClayDoor,
    CacheDoor,
    ArmoryDoor,
    Breach,
    Plaque,
    Relief { tag: u8, u: f32 },
    HiddenHandle,
    VaultPump(signal_vault::surfaces::PumpFace),
    Hearth,
    Chapter(WallSampler),
    Lever(LeverState),
    Window,
    Metal,
    Masonry { dressed: bool },
}

impl<'a> Wall<'a> {
    pub fn for_tile(face: &WallFace<'_>, tag: u8, plan: &sectors::Plan) -> Self {
        let scene = face.scene;
        if scene.chapter == Chapter::Vault && tag == b'k' {
            return Self::VaultPump(signal_vault::surfaces::PumpFace::new(&scene.map, face.edge, face.direction));
        }
        if scene.chapter == Chapter::Burrow && tag == b'X' {
            return if burrow::hearth::faces_fireplace(face.edge, face.direction.x) {
                Self::Hearth
            } else {
                Self::Masonry { dressed: false }
            };
        }
        if let Some(texture) = chapter_wall(scene.chapter, tag) {
            return Self::Chapter(texture);
        }
        match tag {
            b'+' | b'=' | b'*' => {
                let index = sectors::panel_index(tag).expect("sector panel material");
                if plan.links[index].faces_panel(face.edge, face.direction.x, face.direction.y) {
                    Self::SectorLever { index, state: scene.sector_levers[index] }
                } else {
                    Self::Masonry { dressed: true }
                }
            }
            b'/' => Self::Room(plan.room.style),
            b'R' | b'Z' | b'#' if face.room_style.is_some() => Self::Room(plan.room.style),
            b'D' => Self::ClayDoor,
            b'C' => Self::CacheDoor,
            b'A' => Self::ArmoryDoor,
            b's' if !face.edge.side && face.direction.y > 0.0 => Self::Breach,
            b'm' => Self::Plaque,
            b'1'..=b'4' | b'n' if face.hidden_handle => Self::HiddenHandle,
            b'1'..=b'4' | b'n' => Self::Chapter(secret_panel(scene.chapter)),
            b'7' | b'8' => Self::Lever(scene.spillway_levers[usize::from(tag - b'7')]),
            b'a'..=b'c' => {
                let progress = if tag - b'a' < scene.survey_markers { OPEN_TIME } else { 0.0 };
                Self::Lever(LeverState::new(progress, true))
            }
            b'T' => Self::Lever(scene.exit_lever),
            b'S' => Self::Lever(scene.armory_lever),
            b'B' => Self::Lever(scene.lift_lever),
            b'W' => Self::Window,
            b'L' | b'U' | b'G' | b'Q' | b'F' | b'5' | b'6' => Self::Metal,
            _ => Self::Masonry { dressed: face.material == b'M' },
        }
    }

    #[inline]
    pub fn sample(&self, face: &WallFace<'_>, v: f32, hardware_v: f32, z: f32) -> u32 {
        let WallFace { scene, edge, u, facing_u, material, .. } = *face;
        let along = edge.along;
        match *self {
            Self::Exit => sectors::surfaces::exit(facing_u, v),
            Self::Origin => ancient_burrow::origin_gate(along, z),
            Self::SurveyHatch if hardware_v >= 0.0 => sectors::surfaces::survey_hatch(facing_u, hardware_v),
            Self::SurveyHatch => roots::surfaces::wall(facing_u, v, false),
            Self::Portal(u) => sectors::surfaces::portal_wall(u, v),
            Self::SectorGate { index, face } => sectors::surfaces::gate(face, v, index),
            Self::SectorLever { index, state } => sectors::surfaces::lever(facing_u, hardware_v, state, index),
            Self::Room(style) => sectors::surfaces::room_wall(style, along, v),
            Self::ClayDoor => clay_door(edge, v),
            Self::CacheDoor if u < 0.025 || u > 0.975 => 0x825c40,
            Self::CacheDoor => mine_material(1, along * 0.72, v, 0.93),
            Self::ArmoryDoor if (u - 0.77).abs() < 0.038 && (v - 0.59).abs() < 0.07 => 0xa66c3c,
            Self::ArmoryDoor => clay_door(edge, v),
            Self::Breach => ancient_burrow::breach(along, v),
            Self::Plaque if hardware_v >= 0.0 => ancient_burrow::wall(material, facing_u, hardware_v),
            Self::Plaque => ancient_burrow::masonry(scene.chapter, along, z, false),
            Self::Relief { tag, u } => ancient_burrow::wall(tag, u, v),
            Self::HiddenHandle => sectors::surfaces::hidden_panel(scene.chapter, facing_u, v),
            Self::VaultPump(pump) => pump.sample(v),
            Self::Hearth => burrow::hearth::fireplace(along,z,scene.hearth_time)
                .unwrap_or_else(|| ancient_burrow::masonry(scene.chapter,along,z,false)),
            Self::Chapter(texture) => texture(face, v),
            Self::Lever(state) => control_surface(facing_u, hardware_v, state),
            Self::Window if face.full_window => 0x6a4839,
            Self::Window => mine_material(1, along * 0.72, v, 0.98),
            Self::Metal => mine_material(0, u, v, 0.9),
            Self::Masonry { dressed } => ancient_burrow::masonry(scene.chapter, along, z, dressed),
        }
    }
}

fn chapter_wall(chapter: Chapter, material: u8) -> Option<WallSampler> {
    Some(match (chapter, material) {
        (Chapter::Roots, b'j') => |face, v| roots::surfaces::wall(face.u, v, true),
        (Chapter::Foundry, b'M') => |face, v| foundry::storage_wall(face.u, v),
        (Chapter::Relay, b'k') => |face, v| relay::surfaces::mast(face.edge, v, face.scene.time),
        (Chapter::Foundry, b'X') => |face, v| foundry::surfaces::kiln(face.edge, v, face.scene.time),
        (_, b'X') => |face, v| foundry::surfaces::fire_texture(face.facing_u, v, face.scene.time),
        (Chapter::Foundry, b'J' | b'K' | b'Y' | foundry::SUPPLY_SIGN_TILE) => {
            |face, v| foundry::route_plate(face.material, face.facing_u, v)
        }
        (Chapter::Roots, b'J' | b'K' | b'Y') => |face, v| roots::surfaces::wall(face.edge.along, v, false),
        (Chapter::Relay, b'J' | b'K' | b'Y') => |face, v| relay::surfaces::wall(face.edge.along, v),
        (Chapter::Vault, b'J' | b'K' | b'Y') => |face, v| signal_vault::surfaces::wall(face.edge.along, v),
        (Chapter::Spillway, b'J' | b'K' | b'Y') => |face, v| spillway::surfaces::wall(face.edge.along, v),
        (Chapter::Roots, b'e') => |face, v| roots::surfaces::panel(face.material, face.edge.along, v),
        (Chapter::Survey, b'd' | b'G' | b'Q' | b'F') => |face, v| lost_survey::surfaces::gate(face.edge.along, v),
        (_, b'd' | b'e') => |face, v| roots::secret_bark(b'2', face.u, v, face.depth),
        (Chapter::Roots, b'G' | b'Q' | b'F') => |face, v| roots::surfaces::wall(face.edge.along, v, true),
        (Chapter::Relay, b'G' | b'Q' | b'F') => |face, v| relay::surfaces::gate(face.edge.along, v),
        (Chapter::Vault, b'G' | b'Q' | b'F') => |face, v| signal_vault::surfaces::gate(face.edge.along, v),
        (Chapter::Spillway, b'5' | b'6' | b'F') => |face, v| spillway::surfaces::gate(face.edge.along, v),
        _ => return None,
    })
}

fn secret_panel(chapter: Chapter) -> WallSampler {
    match chapter {
        Chapter::Roots => |face, v| roots::surfaces::wall(face.u, v, false),
        Chapter::Survey => |face, v| lost_survey::surfaces::panel(face.edge.along, v),
        Chapter::Relay => |face, v| relay::surfaces::panel(face.edge.along, v),
        Chapter::Vault => |face, v| signal_vault::surfaces::panel(face.edge.along, v),
        Chapter::Spillway => |face, v| spillway::surfaces::panel(face.edge.along, v),
        Chapter::Burrow | Chapter::Foundry => |face, v| foundry::secret_panel(face.material, face.u, v),
    }
}
