// Generated opaque sprites can contain a wide, dark alpha fringe.
pub(super) fn sprite_alpha(alpha: u8) -> u8 {
    (u16::from(alpha.saturating_sub(231)).min(17) * 255 / 17) as u8
}

use super::*;
pub(crate) mod instruments;
pub(crate) mod viewmodel;

pub(super) const PICKUPS: &[u8; 192 * 192 * 4 * 4] = include_bytes!("../assets/mine-pickups-finish.bgra");
pub(super) const MINE_FINISH: &[u8; 4 * 256 * 256 * 4] = include_bytes!("../assets/mine-finish-materials.bgra");
pub(super) fn mirrored_texel(value: f32) -> usize {
    let period = value - (value * 0.5).floor() * 2.0;
    ((period.min(2.0 - period) * 256.0) as usize).min(255)
}

pub(super) fn mine_material(tile: usize, u: f32, v: f32, light: f32) -> u32 {
    let panel_texel = |value: f32| ((value.clamp(0.0, 1.0) * 256.0) as usize).min(255);
    let x = if tile == 3 { panel_texel(u) } else { mirrored_texel(u) };
    let y = if tile == 3 { panel_texel(v) } else { mirrored_texel(v) };
    let i = (tile * 256 * 256 + y * 256 + x) * 4;
    let channel = |base: u8| (base as f32 * light).clamp(0.0, 255.0) as u32;
    rgb(channel(MINE_FINISH[i + 2]), channel(MINE_FINISH[i + 1]), channel(MINE_FINISH[i]))
}
#[derive(Clone, Copy)]
pub(super) struct LeverState {
    pub(super) thrown: bool,
    pub(super) open: bool,
}

impl LeverState {
    pub(super) fn new(opening: f32, powered: bool) -> Self {
        Self { thrown: powered && opening >= 0.14, open: opening >= OPEN_TIME }
    }
}

pub(super) fn control_surface(u: f32, v: f32, state: LeverState) -> u32 {
    sectors::surfaces::switch(u, v, state, sectors::surfaces::SwitchLabel::Text(b"GATE"))
}

pub(super) fn clay_door(edge: Hit, v: f32) -> u32 {
    let u = edge.along.rem_euclid(1.0);
    let jamb = !(0.11..0.89).contains(&u) || v < 0.07;
    let h = v;
    let trim = u < 0.18 || u > 0.82 || (h * 4.0).fract() < 0.055;
    let seal = (u - 0.5).abs() * 0.8 + (h - 0.32).abs() < 0.075;
    let knob = ((u - 0.72) * 1.5).powi(2) + (h - 0.61).powi(2) < 0.003;
    let shade = ((u * 113.0) as i32 * 17 + (h * 125.0) as i32 * 29).rem_euclid(13) as u32;
    if jamb {
        rgb(104 + shade, 63 + shade, 46 + shade)
    } else if knob || seal {
        0xe5a65f
    } else if trim {
        rgb(102 + shade, 56 + shade, 40 + shade)
    } else {
        mine_material(3, u, h, 1.10)
    }
}
pub(super) fn render(map: &Map, g: &Game, frame: &mut [u32], show_map: bool, dark: bool) {
    render_with_settings(map, g, frame, show_map, dark, &settings::Settings::default());
}

pub(super) fn render_with_settings(
    map: &Map,
    g: &Game,
    frame: &mut [u32],
    show_map: bool,
    dark: bool,
    settings: &settings::Settings,
) {
    if show_map && !g.finished && g.loadout.hp > 0 {
        automap::render(map, g, frame, 1);
        return;
    }
    let (cy, center_wall) = scene::render(map, g, frame, dark, settings.detail);
    let flash = if g.feedback.hurt > 0.0 {
        Some((0xab241e, g.feedback.hurt / 0.22, 0.22))
    } else {
        g.feedback.pickup_flash.map(|(color, left)| (color, left / 0.28, 0.15))
    };
    if let Some((color, phase, peak)) = flash {
        let opacity = (phase.clamp(0.0, 1.0) * peak * 256.0) as u32;
        let tint = |shift: u32| ((color >> shift) & 255) * opacity;
        let (r, g, b) = (tint(16), tint(8), tint(0));
        let retain = 256 - opacity;
        for pixel in &mut frame[..HUD as usize * WIDTH] {
            let blend = |shift: u32, tint: u32| (((*pixel >> shift) & 255) * retain + tint) >> 8;
            *pixel = rgb(blend(16, r), blend(8, g), blend(0, b));
        }
    }
    render_foreground(map, g, frame, dark, 1, cy, center_wall, settings);
}

pub(super) fn render_foreground(
    map: &Map,
    g: &Game,
    frame: &mut [u32],
    dark: bool,
    factor: usize,
    cy: i32,
    center_wall: f32,
    settings: &settings::Settings,
) {
    let interact = settings::key_name(settings.key(settings::Action::Interact));
    if g.is_resting() {
        render_rest_status(frame, g, factor, &interact);
        return;
    }
    let at_forge = g.chapter == Chapter::Foundry
        && center_wall <= linear_campaign::vest_foundry::REACH
        && linear_campaign::vest_foundry::facing(
            g,
            trace(map, g.pos, g.angle.cos(), g.angle.sin(), g.core, |_, _, _| {}),
        );
    if !g.finished && g.loadout.hp > 0 && instruments::draw(frame, factor, g, settings, at_forge) {
        render_status(frame, g, dark, factor, settings);
        return;
    }
    let phase = g.motion.stride * std::f32::consts::TAU / 1.52;
    let cx = (WIDTH / 2) as i32;
    if g.loadout.hp > 0 {
        viewmodel::draw(frame, g, factor, phase);
    }
    if g.loadout.hp > 0 && g.actions.tongue > 0.0 {
        let length = weapon_animation::tongue(g.actions.tongue);
        let base = HUD;
        let stop = cy + ((2.65 - center_wall).max(0.0) * 25.0) as i32;
        for y in (base - ((base - stop) as f32 * length) as i32)..base {
            let width = (2 + (y - cy) / 40).max(2);
            ui_rect(frame, factor, cx - width, y, width * 2, 1, 0xed8d9d);
        }
    }
    render_status(frame, g, dark, factor, settings);
    let interact_upper = interact.to_ascii_uppercase();
    let control_hint = |hint: &str| hint.replace("SPACE", &interact_upper);
    if matches!(g.chapter, Chapter::Burrow | Chapter::Roots | Chapter::Survey | Chapter::Relay | Chapter::Vault)
        && !g.finished
        && g.loadout.hp > 0
    {
        let station = if center_wall <= linear_campaign::workshop::REACH {
            let hit = trace(map, g.pos, g.angle.cos(), g.angle.sin(), g.core, |_, _, _| {});
            linear_campaign::workshop::facing(g, hit)
        } else {
            None
        };
        if let Some((title, hint)) = g.map_progress.workshop.prompt(station, g.time, g.chapter) {
            let width = ((title.len().max(hint.len()) as i32 * 12) + 32).max(270);
            ui_rect(frame, factor, cx - width / 2, HUD - 90, width, 44, 0x302320);
            ui_center(frame, factor, cx, HUD - 85, title, 2, 0xffcb82);
            ui_center(frame, factor, cx, HUD - 65, &control_hint(hint), 2, 0xe8dbc3);
            if let Some(fraction) = g.map_progress.workshop.fraction(g.time) {
                ui_rect(frame, factor, cx - width / 2, HUD - 47, (width as f32 * fraction) as i32, 3, 0xe6a348);
            }
        }
    }
    if g.chapter == Chapter::Vault && !g.finished && g.loadout.hp > 0 {
        use linear_campaign::pumps::{self, Bank};
        let circuit = g.map_progress.pumps;
        if center_wall <= 3.3 && !circuit.online {
            let hit = trace(map, g.pos, g.angle.cos(), g.angle.sin(), g.core, |_, _, _| {});
            if let Some(bank) = pumps::facing(g, hit) {
                let cue = match (bank, circuit.primed) {
                    (Bank::Intake, false) => "SPACE - PRIME THE INTAKE",
                    (Bank::Intake, true) => "INTAKE LIVE - FOLLOW THE HEADER",
                    (Bank::Meter, false) => "PRIME THE INTAKE FIRST",
                    (Bank::Meter, true) => "SPACE - OPEN METERING VALVES",
                };
                ui_rect(frame, factor, cx - 205, HUD - 78, 410, 34, 0x18272a);
                ui_center(frame, factor, cx, HUD - 70, &control_hint(cue), 2, 0xffcb82);
            }
        }
    }
    if g.chapter == Chapter::Relay && !g.finished && g.loadout.hp > 0 {
        use linear_campaign::transmitter::{Band, MATERIAL};
        let tuner = g.map_progress.tuner;
        if center_wall <= linear_campaign::INSTRUMENT_REACH {
            let hit = trace(map, g.pos, g.angle.cos(), g.angle.sin(), g.core, |_, _, _| {});
            if hit.distance <= linear_campaign::INSTRUMENT_REACH && map[hit.y as usize][hit.x as usize] == MATERIAL {
                let label = if tuner.band == Band::Locked {
                    "TRANSMITTER LOCKED".to_owned()
                } else {
                    control_hint("SPACE - TUNE TRANSMITTER")
                };
                ui_rect(frame, factor, cx - 168, HUD - 74, 336, 32, 0x18272a);
                ui_center(frame, factor, cx, HUD - 67, &label, 2, 0xd4e8df);
            }
        }
        if g.map_progress.relay_crystal_at.is_some_and(|at| g.time - at < 3.0) {
            ui_rect(frame, factor, cx - 196, HUD - 83, 392, 49, 0x232b30);
            ui_center(frame, factor, cx, HUD - 78, "RELAY CRYSTAL RECOVERED", 2, 0xffcb82);
            ui_center(frame, factor, cx, HUD - 58, "SERVICE BRIDGE LOWERING", 2, 0xd4e8df);
        }
    }
    if g.map_progress.survey_markers < 3
        && !g.finished
        && g.loadout.hp > 0
        && g.map_progress.bearing_logged_at.is_some_and(|at| g.time - at < 2.0)
    {
        ui_rect(frame, factor, cx - 145, HUD - 86, 290, 31, 0x211d30);
        ui_center(
            frame,
            factor,
            cx,
            HUD - 78,
            &format!("BEARING LOGGED  {}/3", g.map_progress.survey_markers),
            2,
            0xb5e1c4,
        );
    }
    if g.map_progress.reading.is_none()
        && matches!(g.chapter, Chapter::Roots | Chapter::Survey)
        && !g.finished
        && g.loadout.hp > 0
        && center_wall <= linear_campaign::INSTRUMENT_REACH
    {
        let edge = trace(map, g.pos, g.angle.cos(), g.angle.sin(), g.core, |_, _, _| {});
        if let Some((name, hint)) = lost_survey::control_hint(g, (edge.x as usize, edge.y as usize)) {
            ui_rect(frame, factor, cx - 196, cy + 18, 392, 46, 0x29233c);
            ui_center(frame, factor, cx, cy + 22, name, 2, 0xd1c4f6);
            ui_center(frame, factor, cx, cy + 43, &control_hint(hint), 2, 0xe2d6c3);
        }
    }
    if g.chapter == Chapter::Foundry && !g.finished && g.loadout.hp > 0 {
        let job = g.map_progress.vest_job;
        if let Some((title, action)) = job.hint(at_forge, g.time) {
            let hint = control_hint(action);
            let half = ((title.len().max(hint.len()) as i32 * 12 + 30) / 2).max(170);
            ui_rect(frame, factor, cx - half, HUD - 109, half * 2, 62, 0x2d211b);
            ui_center(frame, factor, cx, HUD - 105, title, 2, 0xffcf83);
            ui_center(frame, factor, cx, HUD - 67, &hint, 2, 0xe8dbc3);
        }
    }
    if g.chapter == Chapter::Spillway && !g.finished && g.loadout.hp > 0 && center_wall <= 1.40 {
        let edge = trace(map, g.pos, g.angle.cos(), g.angle.sin(), g.core, |_, _, _| {});
        if let Some(index) = spillway::panel_index((edge.x as usize, edge.y as usize)) {
            instruments::crossing(frame, factor, settings, index, g.map_progress.spillway_gate[index] > 0.0);
        }
    }
    if let Some(lever) = g.chapter.lever().filter(|_| !g.finished && g.map_progress.door == 0.0) {
        let control = trace(map, g.pos, g.angle.cos(), g.angle.sin(), g.core, |_, _, _| {});
        if control.distance <= 1.40 && (control.x as usize, control.y as usize) == lever {
            ui_rect(frame, factor, cx - 131, cy + 18, 262, 24, 0x38241e);
            let label = if !g.chapter.definition().exit.ready(g) {
                g.chapter.definition().exit.required_label
            } else {
                "SPACE TO RELEASE"
            };
            ui_center(frame, factor, cx, cy + 22, &control_hint(label), 2, 0xffd3a4);
        }
    }
    if !g.finished && g.loadout.hp > 0 && g.facing_exit(map) {
        let label = if g.chapter.definition().exit.ready(g) {
            "SPACE TO OPEN"
        } else {
            g.chapter.definition().exit.required_label
        };
        ui_rect(frame, factor, cx - 131, cy + 18, 262, 24, 0x38241e);
        ui_center(frame, factor, cx, cy + 22, &control_hint(label), 2, 0xffd3a4);
    }
    if !g.finished && g.loadout.hp > 0 && center_wall <= 2.2 {
        let (dx, dy) = (g.angle.cos(), g.angle.sin());
        let edge = trace(map, g.pos, dx, dy, g.core, |_, _, _| {});
        let material = tile(map, edge.x, edge.y);
        let plan = sectors::plan(g.chapter);
        if let Some((name, description)) = ancient_burrow::relief_on_face(g.chapter, edge, dx, dy)
            .and_then(|(tag, _)| ancient_burrow::inscription(tag))
        {
            let width = (description.len().max(name.len()) as i32 * 12 + 30).max(240);
            ui_rect(frame, factor, cx - width / 2, HUD - 115, width, 44, 0x272326);
            ui_center(frame, factor, cx, HUD - 109, name, 2, 0xecc88d);
            ui_center(frame, factor, cx, HUD - 90, description, 2, 0xe0ded2);
        } else if center_wall <= 1.40 && plan.exit.faces_panel(edge, dx, dy) {
            ui_rect(frame, factor, cx - 142, HUD - 105, 284, 26, 0x38241e);
            let ready = g.can_depart();
            if ready {
                let unfinished = match g.chapter {
                    Chapter::Burrow if !g.owns_tool(Tool::Riveter) => Some("RIVETER NOT BUILT  /  AMBER WORKSHOP"),
                    Chapter::Roots if !g.owns_tool(Tool::Repeater) => Some("REPEATER NOT BUILT  /  BARKWRIGHTS"),
                    _ => None,
                };
                if let Some(message) = unfinished {
                    ui_rect(frame, factor, cx - 238, HUD - 134, 476, 26, 0x38241e);
                    ui_center(frame, factor, cx, HUD - 128, message, 2, 0xffbd63);
                }
            }
            let hint = if ready { "SPACE TO EXIT" } else { "EXIT LOCKED" };
            ui_center(frame, factor, cx, HUD - 99, &control_hint(hint), 2, 0xfac8b5);
        } else if let Some(index) = sectors::panel_index(material)
            .filter(|&index| center_wall <= 1.40 && plan.links[index].faces_panel(edge, dx, dy))
        {
            let hint = match sectors::gate_state(g.map_progress.sector_gates, index) {
                sectors::GateState::Locked => format!("Open gate {} first", sectors::IDENTIFIERS[index - 1]),
                sectors::GateState::Ready
                    if g.chapter == Chapter::Survey && usize::from(g.map_progress.survey_markers) <= index =>
                {
                    "Log the field bearing first".to_owned()
                }
                sectors::GateState::Ready => format!("{interact} - Open gate"),
                sectors::GateState::Opening => "Gate opening".to_owned(),
                sectors::GateState::Open => "Gate open".to_owned(),
            };
            render_gate_hint(frame, factor, index, plan.links[index].destination, &hint);
        } else if let Some(index) = sectors::gate_index(material) {
            let hint = if sectors::gate_state(g.map_progress.sector_gates, index) == sectors::GateState::Opening {
                "Gate opening"
            } else {
                "Find the matching lever"
            };
            render_gate_hint(frame, factor, index, plan.links[index].destination, hint);
        } else if g.chapter == Chapter::Roots && matches!(material, b'G' | b'Q') {
            let hint = if g.core { "Opening" } else { "Root Seed Required" };
            ui_rect(frame, factor, 28, HUD - 117, 250, 44, 0x272326);
            ui_label(frame, factor, 40, HUD - 111, "Seed Shortcut", 2, 0xb2d9be);
            ui_label(frame, factor, 40, HUD - 92, hint, 2, 0xe2d6c3);
        }
    }
    if let Some((index, _)) =
        g.map_progress.sector_notice.filter(|(_, until)| g.time < *until && !g.finished && g.loadout.hp > 0)
    {
        let destination = sectors::plan(g.chapter).links[index].destination;
        let motion = if g.map_progress.sector_gates[index] >= OPEN_TIME { "open" } else { "opening" };
        let notice = format!("Gate {} {motion}", sectors::IDENTIFIERS[index]);
        ui_rect(frame, factor, 20, 50, (destination.len().max(notice.len()) as i32 * 12 + 24).max(194), 43, 0x272326);
        ui_label(frame, factor, 32, 55, destination, 2, sectors::COLORS[index + 1]);
        ui_label(frame, factor, 32, 74, &notice, 2, 0xe2d6c3);
    }
    if let Some(cue) = g.chapter.radio(g) {
        // Keep the subtitle below discovery notices and above the aiming area.
        let top = 108;
        ui_rect(frame, factor, cx - 336, top, 672, 49, 0x211c23);
        ui_center(frame, factor, cx, top + 5, cue.speaker, 2, 0xecc88d);
        ui_center(frame, factor, cx, top + 25, cue.message, 2, 0xe0ded2);
    }
    if let Some((name, _)) = g.map_progress.secret_notice.filter(|(_, until)| g.time < *until) {
        ui_rect(frame, factor, cx - 151, 52, 302, 47, 0x38241e);
        ui_center(frame, factor, cx, 59, "SECRET FOUND", 2, 0xffd3a4);
        ui_center(frame, factor, cx, 78, name, 2, 0xe2d6c3);
    }
    if g.facing_hearth_chair(map) {
        ui_rect(frame, factor, cx - 93, HUD - 193, 186, 26, 0x38241e);
        ui_center(frame, factor, cx, HUD - 187, &format!("{interact} - Sit"), 2, 0xffd3a4);
    } else if g.finished {
        render_results(frame, g, factor);
    } else if g.loadout.hp == 0 && g.feedback.death_age >= 0.68 {
        ui_rect(frame, factor, cx - 177, cy - 50, 354, 100, 0x18131a);
        ui_label(frame, factor, cx - 90, cy - 27, "THE COLONY WINS", 2, 0xf7ba7b);
        ui_label(frame, factor, cx - 72, cy + 10, "R TO RESTART", 2, 0xf3ddc1);
    }
}

fn render_gate_hint(frame: &mut [u32], factor: usize, index: usize, destination: &str, hint: &str) {
    let title = format!("{}  {destination}", sectors::IDENTIFIERS[index]);
    let width = (title.len().max(hint.len()) as i32 * 12 + 24).max(218);
    ui_rect(frame, factor, 28, HUD - 117, width, 44, 0x272326);
    ui_label(frame, factor, 40, HUD - 111, &title, 2, sectors::COLORS[index + 1]);
    ui_label(frame, factor, 40, HUD - 92, hint, 2, 0xe2d6c3);
}
