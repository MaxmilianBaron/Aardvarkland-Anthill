mod changelog;
mod combat;
#[cfg(windows)]
mod desktop_error;
mod enemy_ai;
mod file_store;
mod profile_store;
mod settings;
mod simulation;
#[cfg(unix)]
mod unix_update;
mod update_notes;
mod weapons;
#[cfg(unix)]
mod desktop_error {
    pub fn show_error(error: &std::io::Error) {
        eprintln!("Aardvarkland: Anthill: {error}");
    }
}
mod ancient_burrow;
mod ant_models;
mod checkpoint;
mod lost_survey;
mod maps;
mod menu;
mod relay;
#[allow(dead_code)]
mod release_paths;
mod signal_vault;
mod spillway;

mod burrow;
mod linear_campaign;
mod sectors;
use maps::*;
mod ant_animation;
mod audio;
mod automap;
#[cfg(windows)]
#[path = "win32.rs"]
mod desktop;
#[cfg(unix)]
#[path = "unix_desktop.rs"]
mod desktop;
mod foundry;
mod lighting;
mod mipmap;
mod music;
mod roots;
mod scene;
mod torches;
mod weapon_animation;
use audio::{AntSound, AntVoice, Sound};
use desktop::{HEIGHT, WIDTH};
use std::f32::consts::FRAC_PI_2;
use std::time::Instant;

mod world;
use combat::{
    Acid, Blood, Tool, PLAYER_HP, PULSE_DAMAGE, PULSE_TIME, RIVETER_COOLDOWN_TIME, RIVETER_RELOAD_TIME, SWAP_IN,
    SWAP_OUT, SWAP_TIME, TONGUE_DAMAGE,
};
use enemy_ai::{Ant, AntKind, GUARD_BITE, GUARD_HP, WORKER_BITE, WORKER_HP};
use world::{
    body_blocks, clear, distance, point, route, solid, tile, trace, visible, walk, walk_blocked, Geometry, Hit, Map,
    Point, H, PLAYER_RADIUS, W,
};

mod aardvark_mono;
mod diagnostics;
mod game;
mod hud;
mod map_progress;
mod render;
mod rest;
use diagnostics::write_preview;
use game::*;
use hud::*;
use render::*;

fn play(start: Option<Chapter>) -> Result<(), String> {
    use checkpoint::Checkpoint;
    use menu::{Pause, Start};
    use settings::{Action, Settings};
    use simulation::{InputFrame, SimClock};
    let path = Checkpoint::path();
    let _profile = match path
        .as_ref()
        .map_err(|error| std::io::Error::other(error.to_string()))
        .and_then(|file| profile_store::lock(file))
    {
        Ok(lock) => lock,
        Err(failure) => {
            desktop_error::show_error(&failure);
            return Err(failure.to_string());
        }
    };
    #[cfg(unix)]
    let channel = path.as_ref().ok().and_then(|path| path.parent()).and_then(unix_update::prepare);
    desktop::detach_console();
    let mut win = desktop::Window::new()?;
    let mut frame = vec![0; WIDTH * HEIGHT];
    #[cfg(unix)]
    if let Some(channel) = channel {
        if !unix_update::startup(channel, &mut win, &mut frame) {
            return Ok(());
        }
    }
    if !update_notes::show_pending(&mut win, &mut frame) {
        return Ok(());
    }
    let mut direct = start.map(|chapter| Start::Practice(chapter, None));
    audio::select_music(music::Track::Burrow);
    audio::play(std::iter::empty());
    let config_path = Settings::path();
    let mut config = Settings::load(config_path.as_deref());
    audio::set_volumes(config.master, config.music);

    'menu: loop {
        audio::set_resting(false);
        let Some(start) = direct
            .take()
            .or_else(|| menu::main(&mut win, &mut frame, path.as_deref().ok(), &mut config, config_path.as_deref()))
        else {
            return Ok(());
        };
        let (mut g, campaign, mut save_error) = match start {
            Start::Continue(saved) => {
                let Some(entry) = saved.resume() else {
                    continue 'menu;
                };
                (entry, true, false)
            }
            Start::Campaign(first) => {
                let entry = first.begin(None);
                let failed = save_checkpoint(&path, Checkpoint::from_entry(&entry));
                (entry, true, failed)
            }
            Start::Practice(chapter, saved) => (Checkpoint::practice(chapter, saved), false, false),
        };
        let mut entry = g.clone();
        let mut next_entry = None;
        audio::select_music(g.chapter.score());
        let mut automap_open = false;
        let mut map_view = automap::View::default();
        let mut block_primary = true;
        let mut queued_wheel = 0i32;
        let mut clock = SimClock::default();
        let mut pending = InputFrame::default();
        let mut last = Instant::now();
        let mut pacer = desktop::FramePacer::new();
        while win.poll() {
            let now = Instant::now();
            let elapsed = now - last;
            let dt = elapsed.as_secs_f32().min(0.1);
            last = now;
            let continue_results = g.finished && win.pressed(0x20);
            let restart = if win.pressed(27) {
                block_primary = true;
                queued_wheel = 0;
                match menu::pause(&mut win, &mut frame, g.chapter, &mut config, config_path.as_deref()) {
                    Pause::Resume => {
                        clock = SimClock::default();
                        pending = InputFrame::default();
                        last = Instant::now();
                        continue;
                    }
                    Pause::Restart => true,
                    Pause::MainMenu => continue 'menu,
                    Pause::Quit => return Ok(()),
                }
            } else {
                !g.is_resting() && !continue_results && win.pressed(config.key(Action::Restart))
            };
            if restart {
                g = entry.clone();
                queued_wheel = 0;
                clock = SimClock::default();
                pending = InputFrame::default();
                next_entry = None;
                automap_open = false;
            }
            if g.finished {
                g.results_age = (g.results_age + dt).min(1.0);
                if continue_results {
                    if g.results_age < 0.85 {
                        g.results_age = 1.0;
                    } else if let Some(next) = next_entry.take() {
                        g = next;
                        entry = g.clone();
                        audio::select_music(g.chapter.score());
                        automap_open = false;
                        continue;
                    } else {
                        continue 'menu;
                    }
                }
            }
            let map = &linear_campaign::mission(g.chapter).map;
            if !g.is_resting() && win.pressed(config.key(Action::Map)) {
                automap_open = !automap_open;
                queued_wheel = 0;
            }
            if win.pressed(config.key(Action::Music)) {
                audio::toggle_music();
            }
            let primary = win.held(1);
            let fire_pressed = !block_primary && win.primary_click_in_frame().is_some();
            let fire_held = !block_primary && primary;
            if !primary {
                block_primary = false;
            }
            let was_finished = g.finished;
            let active = !g.finished && g.loadout.hp > 0 && win.focused();
            let mouse = win.aim(active);
            if active {
                let axis = |a, b| i32::from(win.held(config.key(a))) as f32 - i32::from(win.held(config.key(b))) as f32;
                pending.forward = axis(Action::Forward, Action::Backward);
                pending.strafe = axis(Action::Right, Action::Left);
                pending.turn = axis(Action::TurnRight, Action::TurnLeft);
                pending.sprint = win.held(config.key(Action::Sprint));
                pending.mouse_turn += mouse as f32 * 0.0024;
                pending.fire_press |= fire_pressed;
                pending.fire_hold = fire_held;
                pending.interact |= win.pressed(config.key(Action::Interact));
                if automap_open {
                    map_view.scroll(win.wheel_steps());
                } else {
                    queued_wheel = (queued_wheel - win.wheel_steps()).clamp(-12, 12);
                }
                let direct_tool = Tool::ALL.into_iter().find(|tool| win.pressed(config.key(tool.definition().binding)));
                if let Some(tool) = direct_tool {
                    queued_wheel = 0;
                    pending.equip = Some(tool);
                }
                for _ in 0..clock.advance(elapsed) {
                    if pending.equip.is_none() && g.actions.swap <= 0.0 && queued_wheel != 0 {
                        pending.equip = g.cycled_tool(std::mem::take(&mut queued_wheel));
                    }
                    let was_resting = g.is_resting();
                    g.step_player(map, pending.take_tick());
                    if was_resting != g.is_resting() {
                        automap_open = false;
                        queued_wheel = 0;
                        pending = InputFrame::default();
                        block_primary = primary;
                    }
                    audio::play(g.take_sounds().into_iter().flatten());
                    if g.finished || g.loadout.hp == 0 {
                        break;
                    }
                }
            } else {
                clock = SimClock::default();
                pending = InputFrame::default();
                if !win.focused() {
                    queued_wheel = 0;
                }
            }
            audio::set_resting(g.is_resting());
            if !was_finished && g.finished {
                next_entry = g.next_chapter().map(|chapter| chapter.begin(Some(&g)));
                if campaign {
                    save_error = save_checkpoint(&path, Checkpoint::after_exit(&g, next_entry.as_ref()));
                }
            }
            if g.loadout.hp == 0 {
                g.feedback.death_age = (g.feedback.death_age + dt).min(1.0);
            }
            let level = g.level(map);
            if automap_open && !g.finished && g.loadout.hp > 0 {
                automap::render_view(&level, &g, &mut frame, 1, map_view, &settings::key_name(config.key(Action::Map)));
            } else {
                render::render_with_settings(&level, &g, &mut frame, false, true, &config);
            }
            if save_error && !g.is_resting() && (g.finished || g.time < 4.0) {
                ui_rect(&mut frame, 1, 332, 26, 392, 30, 0x42241b);
                ui_center(&mut frame, 1, WIDTH as i32 / 2, 36, "CHECKPOINT COULD NOT BE SAVED", 2, 0xffad81);
            } else if campaign && g.finished {
                ui_rect(&mut frame, 1, 332, 26, 392, 30, 0x263630);
                let label =
                    if next_entry.is_some() { "NEXT MAP CHECKPOINT SAVED" } else { "CAMPAIGN COMPLETION SAVED" };
                ui_center(&mut frame, 1, WIDTH as i32 / 2, 36, label, 2, 0xabe1bf);
            }
            win.present(&frame, WIDTH, HEIGHT);
            pacer.wait();
        }
        return Ok(());
    }
}
fn save_checkpoint(path: &std::io::Result<std::path::PathBuf>, checkpoint: checkpoint::Checkpoint) -> bool {
    let saved = match path {
        Ok(path) => checkpoint.write(path),
        Err(error) => Err(std::io::Error::other(error.to_string())),
    };
    if let Err(error) = saved {
        eprintln!("Checkpoint: {error}");
        return true;
    }
    false
}
fn main() -> Result<(), String> {
    #[cfg(unix)]
    if std::env::args_os().nth(1).is_some_and(|arg| arg == "--check-installed-version") {
        return if option_env!("ANTHILL_DESKTOP_UPDATES") == Some("1")
            && std::env::args_os().nth(2).is_some_and(|tag| tag == concat!("v", env!("CARGO_PKG_VERSION")))
        {
            Ok(())
        } else {
            Err("Unexpected installed version".into())
        };
    }
    if std::env::args_os().nth(1).is_some_and(|arg| arg == "--offer-update") {
        let title =
            std::env::var("ANTHILL_OFFER_VERSION").ok().filter(|s| s.len() <= 64).ok_or("Missing update version")?;
        let notes = std::env::var("ANTHILL_OFFER_NOTES")
            .ok()
            .filter(|s| s.len() <= changelog::MAX_NOTES_BYTES as usize)
            .unwrap_or_default();
        desktop::detach_console();
        let mut win = desktop::Window::new()?;
        let mut frame = vec![0; WIDTH * HEIGHT];
        let accepted = menu::update_screen(&mut win, &mut frame, &title, &notes, true);
        std::process::exit(if accepted { changelog::ACCEPT } else { changelog::SKIP });
    }
    diagnostics::run()
}
