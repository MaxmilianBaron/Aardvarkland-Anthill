use super::*;

pub(super) enum Plane {
    Counter(Chapter, linear_campaign::Facade),
    Portal { swap_axes: bool },
    Room(sectors::Style),
    Lift,
    Burrow,
    Spillway,
    Stone(fn(f32, f32, bool, f32) -> u32),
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
                Chapter::Burrow => Self::Stone(|x, y, roof, depth| ancient_burrow::paving(Chapter::BURROW, x, y, roof, depth)),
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
            Self::Counter(chapter, cabinet) => {
                let (dx,dy) = (cabinet.face.0 as f32,cabinet.face.1 as f32);
                let (px,py) = (x-cabinet.wall.0 as f32-0.5,y-cabinet.wall.1 as f32-0.5);
                let u = (dx*py-dy*px+2.5)/cabinet.width as f32;
                let depth = (0.5-dx*px-dy*py).clamp(0.0,1.0);
                linear_campaign::workshop::worktop(chapter,u,depth)
            }
            Self::Burrow => plane_color(x, y, depth, roof, true),
            Self::Spillway => spillway::surfaces::plane(x, y, roof, time, depth),
            Self::Stone(sampler) => sampler(x, y, roof, depth),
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
                       ancient_burrow::paving(Chapter::BURROW, x, y, true, 4.0));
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
    Facade(linear_campaign::Feature, f32),
    Cabinet(f32),
    Console(usize),
    Pier(usize),
    Plaque,
    Relief { tag: u8, u: f32 },
    HiddenHandle,
    VaultPump(signal_vault::surfaces::PumpFace),
    Hearth,
    Chapter(WallSampler),
    Lever(LeverState),
    SurveyReceiver(LeverState, usize),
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
        if !linear_campaign::reference_fixtures() {
            if tag==linear_campaign::PIER {return Self::Pier(linear_campaign::district(scene.chapter));}
            if tag==linear_campaign::JAMB {return Self::Pier(7);}
            if scene.chapter==Chapter::Relay && tag==linear_campaign::transmitter::MATERIAL {return Self::Console(3);}
            if scene.chapter==Chapter::Survey && (b'a'..=b'c').contains(&tag) && tag-b'a'>=scene.survey_markers {return Self::Console(2);}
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
                Self::SurveyReceiver(LeverState::new(progress, true), usize::from(tag-b'a'))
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
            Self::Pier(panel)=>linear_campaign::pier_texture(panel, facing_u, v),
            Self::Cabinet(u)=>{
                let top=linear_campaign::workshop::TOP;
                linear_campaign::workshop::texture(scene.chapter,u,top+(1.0-top)*v)
            },
            Self::Console(index) if (0.03..0.97).contains(&facing_u) && (0.06..0.90).contains(&hardware_v) =>
                linear_campaign::instrument(index,(facing_u-0.03)/0.94,(hardware_v-0.06)/0.84),
            Self::Console(_) => ancient_burrow::masonry(scene.chapter, along,z,true, edge.distance),
            Self::Facade(kind,u) => match kind {
                linear_campaign::Feature::Origin => ancient_burrow::origin_gate(
                    ancient_burrow::ORIGIN_LEFT as f32 + 3.0*u,
                    z * ancient_burrow::ORIGIN_ROOF / scene.map.ceiling_at(face.edge.x-1,face.edge.y)),
                linear_campaign::Feature::Vista => linear_campaign::vista(scene.chapter,u,v),
                linear_campaign::Feature::Workshop => linear_campaign::workshop::texture(scene.chapter,u,v*linear_campaign::workshop::TOP),
                linear_campaign::Feature::Kiln => foundry::surfaces::fire_texture(u,v,scene.time),
                linear_campaign::Feature::Breach => ancient_burrow::breach_normalized(u,v),
            },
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
            Self::Plaque => ancient_burrow::masonry(scene.chapter, along, z, false, edge.distance),
            Self::Relief { tag, u } => ancient_burrow::wall(tag, u, v),
            Self::HiddenHandle => sectors::surfaces::hidden_panel(scene.chapter, facing_u, v),
            Self::VaultPump(pump) => {
                let color = pump.sample(v);
                if scene.pressure_alarm.is_some_and(|p| (p.x-edge.x as f32-0.5).abs()<=1.0 && p.y.floor() as i32==edge.y) {
                    (color >> 1) & 0x7f7f7f
                } else { color }
            },
            Self::Hearth => burrow::hearth::fireplace(along,z,scene.hearth_time)
                .unwrap_or_else(|| ancient_burrow::masonry(scene.chapter, along,z,false, edge.distance)),
            Self::Chapter(texture) => texture(face, v),
            Self::SurveyReceiver(state, index) => {
                let name=if linear_campaign::reference_fixtures() {[b"ECHO",b"VENT",b"DRIP"][index]} else {b"DONE"};
                sectors::surfaces::switch(facing_u, hardware_v, state, sectors::surfaces::SwitchLabel::Text(name))
            }
            Self::Lever(state) => control_surface(facing_u, hardware_v, state),
            Self::Window if face.full_window => 0x6a4839,
            Self::Window => mine_material(1, along * 0.72, v, 0.98),
            Self::Metal => mine_material(0, u, v, 0.9),
            Self::Masonry { dressed } => ancient_burrow::masonry(scene.chapter, along, z, dressed, edge.distance),
        }
    }
}

fn chapter_wall(chapter: Chapter, material: u8) -> Option<WallSampler> {
    Some(match (chapter, material) {
        (Chapter::Roots, b'j') => |face, v| roots::surfaces::wall(face.u, v, true),
        (Chapter::Foundry, b'M') => |face, v| foundry::storage_wall(face.u, v),
        (Chapter::Relay, linear_campaign::transmitter::MATERIAL) => |face, v| relay::surfaces::gate(face.facing_u, v),
        (Chapter::Relay, b'k') => |face, v| relay::surfaces::mast(face.edge, v, face.scene.time),
        (Chapter::Foundry, b'X') => |face, v| foundry::surfaces::kiln(face.edge, v, face.scene.time),
        (_, b'X') => |face, v| foundry::surfaces::fire_texture(face.facing_u, v, face.scene.time),
        (Chapter::Foundry, b'J' | b'K' | b'Y') | (_, foundry::SUPPLY_SIGN_TILE | forward_route::WAY_SIGN) => {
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
