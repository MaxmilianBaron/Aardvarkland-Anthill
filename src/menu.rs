use super::*;
use checkpoint::Checkpoint;
use settings::{Action, Settings};
use std::path::Path;
use std::sync::OnceLock;

pub enum Start {
    Continue(Checkpoint),
    Campaign(Chapter),
    Practice(Chapter, Option<Checkpoint>),
}
pub enum Pause {
    Resume,
    Restart,
    MainMenu,
    Quit,
}

fn pick_episode(win: &mut desktop::Window, frame: &mut [u32]) -> Option<&'static linear_campaign::Episode> {
    let episodes = linear_campaign::EPISODES;
    if episodes.len() == 1 {
        return episodes.first();
    }
    let options = episodes.iter().map(|e| (e.title, true)).collect::<Vec<_>>();
    let index = choose(win, frame, "Episode", "Select an episode", &options, 0)?;
    episodes.get(index)
}

pub fn main(
    win: &mut desktop::Window,
    frame: &mut [u32],
    path: Option<&Path>,
    config: &mut Settings,
    config_path: Option<&Path>,
) -> Option<Start> {
    let save = path.map(Checkpoint::load).transpose().map(Option::flatten);
    let checkpoint = save.as_ref().ok().copied().flatten();
    let active = checkpoint.filter(|saved| !saved.is_complete());
    let options = main_options(active.is_some());
    let status = if path.is_none() {
        "SAVE FOLDER UNAVAILABLE".to_owned()
    } else if save.is_err() {
        "SAVE COULD NOT BE READ".to_owned()
    } else {
        checkpoint_status(checkpoint)
    };
    let status =
        format!("{}  |  {status}", checkpoint.map_or(linear_campaign::EPISODES[0].title, |s| s.episode_title()));
    loop {
        match choose(win, frame, "Aardvarkland", &status, &options, usize::from(active.is_none()))? {
            0 => return active.map(Start::Continue),
            1 => {
                if matches!(save, Ok(None))
                    || choose(
                        win,
                        frame,
                        "New Campaign",
                        "REPLACE THE CURRENT CHECKPOINT?",
                        &[("Keep Checkpoint", true), ("Start New Campaign", true)],
                        0,
                    ) == Some(1)
                {
                    if let Some(episode) = pick_episode(win, frame) {
                        return Some(Start::Campaign(episode.start()));
                    }
                }
            }
            2 => {
                let Some(episode) = pick_episode(win, frame) else { continue };
                let options = episode.chapters().map(|chapter| (chapter.title(), true)).collect::<Vec<_>>();
                if let Some(selected) =
                    choose(win, frame, "Select Map", "PRACTICE DOES NOT CHANGE YOUR CHECKPOINT", &options, 0)
                {
                    return episode.chapters().nth(selected).map(|chapter| Start::Practice(chapter, checkpoint));
                }
            }
            3 => keybinds(win, frame, config, config_path),
            4 => sounds(win, frame, config, config_path),
            5 => {
                let _ = std::process::Command::new(if cfg!(windows) {
                    "explorer.exe"
                } else if cfg!(target_os = "macos") {
                    "/usr/bin/open"
                } else {
                    "xdg-open"
                })
                .arg("https://github.com/MaxmilianBaron/Aardvarkland-Anthill/issues/new/choose")
                .spawn();
            }
            _ => return None,
        }
    }
}

fn main_options(has_checkpoint: bool) -> [(&'static str, bool); 7] {
    [
        ("Continue", has_checkpoint),
        ("New Campaign", true),
        ("Select Map", true),
        ("Keybinds", true),
        ("Audio / Video", true),
        ("Feedback", true),
        ("Quit", true),
    ]
}

fn checkpoint_status(checkpoint: Option<Checkpoint>) -> String {
    match checkpoint {
        Some(saved) if saved.is_complete() => {
            let seconds = saved.time() as u32;
            format!("Campaign Complete  |  {:02}:{:02}", seconds / 60, seconds % 60)
        }
        Some(saved) => saved.title().to_owned(),
        None => "No Campaign Checkpoint".to_owned(),
    }
}

pub fn preview(path: Option<&Path>) -> Result<(), String> {
    let checkpoint = path.map(Checkpoint::load).transpose().map_err(|error| error.to_string())?.flatten();
    let active = checkpoint.is_some_and(|saved| !saved.is_complete());
    let mut frame = vec![0; WIDTH * HEIGHT];
    let status = format!(
        "{}  |  {}",
        checkpoint.map_or(linear_campaign::EPISODES[0].title, |s| s.episode_title()),
        checkpoint_status(checkpoint)
    );
    draw(&mut frame, "Aardvarkland", &status, &main_options(active), usize::from(!active));
    write_preview("Aardvarkland-Main-Menu.bmp", frame).map_err(|error| error.to_string())
}

pub fn pause(
    win: &mut desktop::Window,
    frame: &mut [u32],
    chapter: Chapter,
    config: &mut Settings,
    config_path: Option<&Path>,
) -> Pause {
    loop {
        match choose(
            win,
            frame,
            "Paused",
            chapter.title(),
            &[
                ("Resume", true),
                ("Restart Map", true),
                ("Keybinds", true),
                ("Audio / Video", true),
                ("Main Menu", true),
                ("Quit", true),
            ],
            0,
        ) {
            Some(1) => return Pause::Restart,
            Some(2) => keybinds(win, frame, config, config_path),
            Some(3) => sounds(win, frame, config, config_path),
            Some(4) => return Pause::MainMenu,
            Some(5) => return Pause::Quit,
            None if !win.focused() => return Pause::MainMenu,
            _ => return Pause::Resume,
        }
    }
}

const SETTINGS_ROW_LEFT: i32 = 238;
const SETTINGS_ROW_RIGHT: i32 = 818;
const SETTINGS_ROW_TOP: i32 = 201;
const SETTINGS_ROW_STRIDE: i32 = 34;
const SETTINGS_BUTTONS_Y: i32 = 450;

fn bounds(x0: i32, x1: i32, y0: i32, y1: i32, (x, y): (i32, i32)) -> bool {
    (x0..x1).contains(&x) && (y0..y1).contains(&y)
}

fn settings_button(frame: &mut [u32], x: i32, w: i32, text: &str, hover: bool) {
    ui_rect(frame, 1, x, SETTINGS_BUTTONS_Y, w, 41, if hover { 0x784c35 } else { 0x493026 });
    ui_center(frame, 1, x + w / 2, SETTINGS_BUTTONS_Y + 13, text, 2, 0xffdfad);
}

fn save_settings(config: &Settings, path: Option<&Path>, status: &mut &'static str) {
    *status = if config.save(path).is_ok() { "Saved" } else { "Could not save settings" };
}

const BASIC_KEYS: [(&str, &[Action]); 2] = [
    (
        "Movement",
        &[
            Action::Forward,
            Action::Backward,
            Action::Left,
            Action::Right,
            Action::TurnLeft,
            Action::TurnRight,
            Action::Sprint,
        ],
    ),
    ("Actions", &[Action::Interact, Action::Map, Action::Restart, Action::Music]),
];

const WEAPON_ROWS: usize = 7;
const KEY_PAGE_COUNT: usize = BASIC_KEYS.len() + Action::WEAPONS.len().div_ceil(WEAPON_ROWS);

fn key_page(index: usize) -> (&'static str, &'static [Action]) {
    if let Some(&page) = BASIC_KEYS.get(index) {
        return page;
    }
    let start = (index - BASIC_KEYS.len()) * WEAPON_ROWS;
    ("Weapons", &Action::WEAPONS[start..(start + WEAPON_ROWS).min(Action::WEAPONS.len())])
}

fn keybinds(win: &mut desktop::Window, frame: &mut [u32], config: &mut Settings, path: Option<&Path>) {
    let mut pacer = desktop::FramePacer::new();
    win.aim(false);
    let mut page = 0;
    let mut row = 0;
    let mut waiting = false;
    let mut status = "";
    while win.poll() {
        let click = win.primary_click_in_frame();
        let cursor = win.cursor_in_frame();
        let over_button = |point, x0, x1| bounds(x0, x1, SETTINGS_BUTTONS_Y, SETTINGS_BUTTONS_Y + 41, point);
        if waiting {
            if win.pressed(27) {
                waiting = false;
                status = "";
            } else if let Some(key) = (0u8..=255).find(|key| settings::valid_key(*key) && win.pressed(*key as usize)) {
                config.rebind(key_page(page).1[row], key);
                save_settings(config, path, &mut status);
                waiting = false;
            }
        } else {
            if win.pressed(27) || click.is_some_and(|p| over_button(p, 642, 804)) {
                break;
            }
            if win.pressed(37) || win.pressed(39) || click.is_some_and(|p| over_button(p, 252, 414)) {
                page = (page + if win.pressed(37) { KEY_PAGE_COUNT - 1 } else { 1 }) % KEY_PAGE_COUNT;
                row = 0;
                status = "";
            } else if click.is_some_and(|p| over_button(p, 447, 609)) {
                config.reset_keys();
                save_settings(config, path, &mut status);
            } else if let Some((_, y)) = click.filter(|p| {
                bounds(
                    SETTINGS_ROW_LEFT,
                    SETTINGS_ROW_RIGHT,
                    SETTINGS_ROW_TOP,
                    SETTINGS_ROW_TOP + key_page(page).1.len() as i32 * SETTINGS_ROW_STRIDE,
                    *p,
                )
            }) {
                row = ((y - SETTINGS_ROW_TOP) / SETTINGS_ROW_STRIDE) as usize;
                waiting = true;
            } else if win.pressed(38) {
                row = (row + key_page(page).1.len() - 1) % key_page(page).1.len();
            } else if win.pressed(40) {
                row = (row + 1) % key_page(page).1.len();
            } else if win.pressed(13) {
                waiting = true;
            }
        }
        draw_keybinds(frame, config, page, row, waiting, status);
        for (x, w, label) in [(252, 162, "Next page"), (447, 162, "Reset keys"), (642, 162, "Back")] {
            settings_button(frame, x, w, label, !waiting && cursor.is_some_and(|p| over_button(p, x, x + w)));
        }
        win.present(frame, WIDTH, HEIGHT);
        pacer.wait();
    }
}

fn draw_keybinds(frame: &mut [u32], config: &Settings, page: usize, selected: usize, waiting: bool, status: &str) {
    let (label, actions) = key_page(page);
    draw_panel(frame, "Keybinds", &format!("{label}   {} / {}", page + 1, KEY_PAGE_COUNT));
    for (row, &action) in actions.iter().enumerate() {
        let y = SETTINGS_ROW_TOP + row as i32 * SETTINGS_ROW_STRIDE;
        let key = if waiting && row == selected {
            "Press a key...".to_owned()
        } else {
            settings::key_name(config.key(action))
        };
        ui_rect(frame, 1, SETTINGS_ROW_LEFT, y, 580, 29, if row == selected { 0x63402f } else { 0x30231f });
        ui_label(frame, 1, 249, y + 6, action.label(), 2, 0xe4c3a7);
        ui_label(frame, 1, 802 - key.len() as i32 * 12, y + 6, &key, 2, 0xffd0a0);
    }
    let footer = if waiting {
        "Esc cancels"
    } else if !status.is_empty() {
        status
    } else {
        "Click or Enter to rebind   Esc to go back"
    };
    ui_center(frame, 1, 528, 503, footer, 2, 0xa78a79);
}

pub fn preview_keybinds() -> Result<(), String> {
    let mut frame = vec![0; WIDTH * HEIGHT];
    draw_keybinds(&mut frame, &Settings::default(), 2, 0, false, "");
    settings_button(&mut frame, 252, 162, "Next page", false);
    settings_button(&mut frame, 447, 162, "Reset keys", false);
    settings_button(&mut frame, 642, 162, "Back", false);
    write_preview("Aardvarkland-Keybinds.bmp", frame).map_err(|error| error.to_string())
}

fn sounds(win: &mut desktop::Window, frame: &mut [u32], config: &mut Settings, path: Option<&Path>) {
    const SLIDER_LEFT: i32 = 293;
    const SLIDER_WIDTH: i32 = 470;
    let mut pacer = desktop::FramePacer::new();
    win.aim(false);
    let mut selected = 0;
    let mut drag = None;
    let mut dirty = false;
    let mut status = "";
    while win.poll() {
        let click = win.primary_click_in_frame();
        if win.pressed(27) || win.pressed(13) || click.is_some_and(|p| bounds(642, 804, 450, 491, p)) {
            break;
        }
        if win.pressed(38) {
            selected = (selected + 2) % 3;
        }
        if win.pressed(40) {
            selected = (selected + 1) % 3;
        }
        if let Some((x, y)) = click.filter(|p| bounds(SLIDER_LEFT - 6, SLIDER_LEFT + SLIDER_WIDTH + 7, 255, 387, *p)) {
            selected = usize::from(y >= 330);
            drag = Some((selected, x));
        }
        if !win.held(1) && click.is_none() {
            if drag.take().is_some() && dirty {
                save_settings(config, path, &mut status);
                dirty = false;
            }
        }
        if let Some((row, x)) = drag {
            let x = win.cursor_in_frame().map_or(x, |(x, _)| x);
            let value = ((x - SLIDER_LEFT) * 100 / SLIDER_WIDTH).clamp(0, 100) as u8;
            let target = if row == 0 { &mut config.master } else { &mut config.music };
            dirty |= *target != value;
            *target = value;
        }
        let step = if win.pressed(37) {
            -5
        } else if win.pressed(39) {
            5
        } else {
            0
        };
        if click.is_some_and(|p| bounds(277, 779, 386, 431, p)) || (selected == 2 && (step != 0 || win.pressed(32))) {
            selected = 2;
            config.detail = config.detail.cycle(step < 0);
            save_settings(config, path, &mut status);
        } else if step != 0 {
            let value = if selected == 0 { &mut config.master } else { &mut config.music };
            *value = (i32::from(*value) + step).clamp(0, 100) as u8;
            save_settings(config, path, &mut status);
        }
        if click.is_some_and(|p| bounds(252, 414, 450, 491, p)) {
            config.master = 100;
            config.music = 100;
            save_settings(config, path, &mut status);
        }
        audio::set_volumes(config.master, config.music);
        draw_sounds(frame, config, selected, status);
        win.present(frame, WIDTH, HEIGHT);
        pacer.wait();
    }
    if dirty {
        let _ = config.save(path);
    }
}

fn draw_sounds(frame: &mut [u32], config: &Settings, selected: usize, status: &str) {
    const SLIDER_LEFT: i32 = 293;
    const SLIDER_WIDTH: i32 = 470;
    draw_panel(frame, "Audio / Video", "Volume and scene detail");
    for (row, (label, value)) in
        [("Game volume", config.master), ("Music volume", config.music)].into_iter().enumerate()
    {
        let y = 226 + row as i32 * 81;
        ui_label(frame, 1, SLIDER_LEFT, y, label, 3, if selected == row { 0xffdfad } else { 0xe4c3a7 });
        let percentage = format!("{value}%");
        ui_label(frame, 1, SLIDER_LEFT + SLIDER_WIDTH - percentage.len() as i32 * 18, y, &percentage, 3, 0xffdfad);
        ui_rect(frame, 1, SLIDER_LEFT, y + 38, SLIDER_WIDTH, 9, 0x493026);
        let filled = SLIDER_WIDTH * i32::from(value) / 100;
        if filled > 0 {
            ui_rect(frame, 1, SLIDER_LEFT, y + 38, filled, 9, 0xcb8d5c);
        }
        ui_rect(frame, 1, SLIDER_LEFT + filled - 4, y + 33, 8, 19, 0xffdfad);
    }
    ui_rect(frame, 1, 277, 386, 502, 45, if selected == 2 { 0x784c35 } else { 0x33231f });
    ui_label(frame, 1, 293, 399, "Scene detail", 3, 0xffdfad);
    let quality = match config.detail {
        settings::Detail::Fast => "Fast   528",
        settings::Detail::Full => "Full  1056",
        settings::Detail::Fine => "Fine  2112",
    };
    ui_label(frame, 1, 583, 399, quality, 3, 0xaac7b7);
    settings_button(frame, 252, 162, "Reset volumes", false);
    settings_button(frame, 642, 162, "Back", false);
    ui_center(
        frame,
        1,
        528,
        503,
        if !status.is_empty() {
            status
        } else if selected == 2 {
            "Click or use arrows to change rays per frame"
        } else {
            "Drag a slider or use arrow keys"
        },
        2,
        0xa78a79,
    );
}

pub fn preview_sounds() -> Result<(), String> {
    let mut frame = vec![0; WIDTH * HEIGHT];
    draw_sounds(&mut frame, &Settings::default(), 0, "");
    write_preview("Aardvarkland-Sounds.bmp", frame).map_err(|error| error.to_string())
}

const ROW_LEFT: i32 = 288;
const ROW_TOP: i32 = 202;
const ROW_WIDTH: i32 = 480;
const ROW_HEIGHT: i32 = 33;
const ROW_STRIDE: i32 = 39;
const VISIBLE_ROWS: usize = 7;

fn option_at(options: &[(&str, bool)], selected: usize, (x, y): (i32, i32)) -> Option<usize> {
    let offset = y - ROW_TOP;
    if !(ROW_LEFT..ROW_LEFT + ROW_WIDTH).contains(&x) || offset < 0 || offset % ROW_STRIDE >= ROW_HEIGHT {
        return None;
    }
    let row = (offset / ROW_STRIDE) as usize;
    let index = selected.saturating_sub(VISIBLE_ROWS - 1) + row;
    (row < VISIBLE_ROWS && options.get(index).is_some_and(|(_, enabled)| *enabled)).then_some(index)
}

fn choose(
    win: &mut desktop::Window,
    frame: &mut [u32],
    title: &str,
    subtitle: &str,
    options: &[(&str, bool)],
    mut selected: usize,
) -> Option<usize> {
    let mut pacer = desktop::FramePacer::new();
    win.aim(false);
    let mut previous_cursor = None;
    while win.poll() {
        if win.pressed(27) {
            return None;
        }
        if let Some(index) = win.primary_click_in_frame().and_then(|point| option_at(options, selected, point)) {
            return Some(index);
        }
        let cursor = win.cursor_in_frame();
        if cursor != previous_cursor {
            if let Some(index) = cursor.and_then(|point| option_at(options, selected, point)) {
                selected = index;
            }
            previous_cursor = cursor;
        }
        let step = if win.pressed(38) {
            options.len() - 1
        } else if win.pressed(40) {
            1
        } else {
            0
        };
        if step != 0 {
            loop {
                selected = (selected + step) % options.len();
                if options[selected].1 {
                    break;
                }
            }
        }
        if win.pressed(13) && options[selected].1 {
            return Some(selected);
        }
        draw(frame, title, subtitle, options, selected);
        win.present(frame, WIDTH, HEIGHT);
        pacer.wait();
    }
    None
}

fn draw_panel(frame: &mut [u32], title: &str, subtitle: &str) {
    static BACKDROP: OnceLock<Vec<u32>> = OnceLock::new();
    let texture = BACKDROP.get_or_init(|| {
        (0..WIDTH * HEIGHT)
            .map(|p| {
                let x = (p % WIDTH) as f32 / WIDTH as f32;
                let y = (p / WIDTH) as f32 / HEIGHT as f32;
                let light = (0.44 - ((x - 0.50).abs() * 0.42 + (y - 0.30).abs() * 0.24)).max(0.13);
                mine_material(0, x * 2.7, y * 1.6, light)
            })
            .collect()
    });
    frame.copy_from_slice(texture);
    let cx = WIDTH as i32 / 2;
    ui_rect(frame, 1, 216, 65, 624, 464, 0x684431);
    ui_rect(frame, 1, 219, 68, 618, 458, 0x201817);
    ui_rect(frame, 1, 267, 186, 522, 2, 0x79523a);
    ui_center(frame, 1, cx, 105, title, 5, 0xffd0a0);
    ui_center(frame, 1, cx, 157, subtitle, 2, 0xaac7b7);
}

fn draw(frame: &mut [u32], title: &str, subtitle: &str, options: &[(&str, bool)], selected: usize) {
    draw_panel(frame, title, subtitle);
    let cx = WIDTH as i32 / 2;
    let first = selected.saturating_sub(VISIBLE_ROWS - 1);
    for (row, &(label, enabled)) in options.iter().skip(first).take(VISIBLE_ROWS).enumerate() {
        let y = ROW_TOP + row as i32 * ROW_STRIDE;
        let active = row + first == selected;
        ui_rect(frame, 1, ROW_LEFT, y, ROW_WIDTH, ROW_HEIGHT, if active { 0x784c35 } else { 0x33231f });
        ui_rect(frame, 1, ROW_LEFT, y, 3, ROW_HEIGHT, if active { 0xe8a45e } else { 0x533a2e });
        ui_center(
            frame,
            1,
            cx,
            y + 8,
            label,
            3,
            if active {
                0xffdfad
            } else if enabled {
                0xe4c3a7
            } else {
                0x9e8b81
            },
        );
    }
    ui_center(frame, 1, cx, 484, "Mouse Or Arrows    Click Or Enter    Esc Back", 2, 0xa78a79);
}

const NOTES_ROWS: usize = 11;
const NOTES_TRACK: (i32, i32, i32, i32) = (791, 204, 803, 421);

fn notes_scrollbar(total: usize, offset: usize) -> Option<(i32, i32)> {
    if total <= NOTES_ROWS {
        return None;
    }
    let (_, top, _, bottom) = NOTES_TRACK;
    let track = bottom - top;
    let height = (track * NOTES_ROWS as i32 / total as i32).max(22);
    let y = top + (track - height) * offset.min(total - NOTES_ROWS) as i32 / (total - NOTES_ROWS) as i32;
    Some((y, height))
}

fn update_lines(notes: &str) -> Vec<(String, bool)> {
    let mut lines = Vec::new();
    for source in notes.lines() {
        let source: String = source.trim().chars().filter(|c| c.is_ascii() && !c.is_control()).collect();
        let heading = changelog::version(&source).is_some();
        let mut line = String::new();
        for word in source.split_whitespace() {
            for chunk in word.as_bytes().chunks(43) {
                if !line.is_empty() && line.len() + chunk.len() >= 44 {
                    lines.push((std::mem::take(&mut line), heading));
                }
                if !line.is_empty() {
                    line.push(' ');
                }
                line.push_str(std::str::from_utf8(chunk).expect("ASCII text"));
            }
        }
        lines.push((line, heading));
    }
    if lines.is_empty() {
        lines.push(("Release notes are unavailable.".into(), false));
    }
    lines
}

fn draw_update(
    frame: &mut [u32],
    subtitle: &str,
    rows: &[(String, bool)],
    offset: usize,
    offer: bool,
    selected: usize,
) {
    draw_panel(frame, if offer { "Update Available" } else { "What's New" }, subtitle);
    for (i, (line, heading)) in rows.iter().skip(offset).take(NOTES_ROWS).enumerate() {
        ui_label(frame, 1, 266, 205 + i as i32 * 20, line, 2, if *heading { 0xffcf8f } else { 0xe4c3a7 });
    }
    if let Some((y, height)) = notes_scrollbar(rows.len(), offset) {
        let (left, top, right, bottom) = NOTES_TRACK;
        ui_rect(frame, 1, left, top, right - left, bottom - top, 0x382820);
        ui_rect(frame, 1, left + 2, y, right - left - 4, height, 0xbb8b59);
    }
    if offer {
        for (i, (x, w, label)) in [(266, 186, "Update"), (466, 324, "Continue Without Update")].into_iter().enumerate()
        {
            ui_rect(frame, 1, x, 459, w, 39, if selected == i { 0x784c35 } else { 0x493026 });
            ui_center(frame, 1, x + w / 2, 470, label, 2, 0xffdfad);
        }
    } else {
        ui_rect(frame, 1, 406, 459, 244, 39, 0x784c35);
        ui_center(frame, 1, 528, 470, "Continue", 2, 0xffdfad);
    }
}

pub fn update_screen(win: &mut desktop::Window, frame: &mut [u32], subtitle: &str, notes: &str, offer: bool) -> bool {
    win.aim(false);
    let rows = update_lines(notes);
    let last = rows.len().saturating_sub(NOTES_ROWS);
    let mut offset = 0usize;
    let mut selected = 1;
    let mut cursor = None;
    let mut pacer = desktop::FramePacer::new();
    let button = |point| {
        if bounds(266, 452, 459, 498, point) {
            Some(0)
        } else if bounds(466, 790, 459, 498, point) {
            Some(1)
        } else {
            None
        }
    };
    while win.poll() {
        let page = if win.pressed(33) {
            -10
        } else if win.pressed(34) {
            10
        } else {
            0
        };
        let step = if win.pressed(38) {
            -1
        } else if win.pressed(40) {
            1
        } else {
            0
        };
        offset = offset.saturating_add_signed(page + step - 3 * win.wheel_steps() as isize).min(last);
        let (left, top, right, bottom) = NOTES_TRACK;
        if let Some((_, height)) = notes_scrollbar(rows.len(), offset) {
            if let Some((_, y)) =
                win.primary_click_in_frame().filter(|&point| bounds(left - 3, top, right + 3, bottom, point))
            {
                let travel = bottom - top - height;
                let position = (y - top - height / 2).clamp(0, travel);
                offset = (position as usize * last + travel as usize / 2) / travel as usize;
                continue;
            }
        }

        if offer {
            let next = win.cursor_in_frame();
            if next != cursor {
                if let Some(item) = next.and_then(button) {
                    selected = item;
                }
                cursor = next;
            }
            if win.pressed(37) || win.pressed(39) || win.pressed(9) {
                selected = 1 - selected;
            }
            if win.pressed(27) {
                return false;
            }
            if win.pressed(13) {
                return selected == 0;
            }
            if let Some(item) = win.primary_click_in_frame().and_then(button) {
                return item == 0;
            }
        } else if win.primary_click_in_frame().is_some_and(|point| bounds(406, 650, 459, 498, point))
            || (8..256).any(|key| !matches!(key, 33 | 34 | 38 | 40) && win.pressed(key))
        {
            return true;
        }
        draw_update(frame, subtitle, &rows, offset, offer, selected);
        win.present(frame, WIDTH, HEIGHT);
        pacer.wait();
    }
    false
}

#[cfg(unix)]
pub fn update_progress(frame: &mut [u32], label: &str, skip: bool, ms: u128) {
    draw_panel(frame, "Anthill", label);
    let step = ((ms / 4) % 704) as i32;
    ui_rect(frame, 1, 304, 298, 448, 8, 0x493026);
    ui_rect(frame, 1, 304 + 352 - (352 - step).abs(), 298, 96, 8, 0xffcf8f);
    ui_center(frame, 1, 528, 455, if skip { "Esc - Skip" } else { "Checking files before restart" }, 2, 0xe4c3a7);
}

#[cfg(unix)]
pub fn update_failure(win: &mut desktop::Window, frame: &mut [u32]) -> bool {
    draw_panel(frame, "Update paused", "The installed game is still available");
    ui_center(frame, 1, 528, 276, "Could not install this update.", 2, 0xe4c3a7);
    ui_center(frame, 1, 528, 310, "Try again next time you start Anthill.", 2, 0xe4c3a7);
    ui_center(frame, 1, 528, 455, "Space - Continue", 2, 0xffcf8f);
    let mut pacer = desktop::FramePacer::new();
    while win.poll() {
        if win.pressed(32) || win.pressed(13) || win.pressed(27) || win.primary_click_in_frame().is_some() {
            return true;
        }
        win.present(frame, WIDTH, HEIGHT);
        pacer.wait();
    }
    false
}

pub fn preview_update() -> Result<(), String> {
    let mut frame = vec![0; WIDTH * HEIGHT];
    let sample = changelog::notes(include_str!("../CHANGELOG.md"), [0, 1, 14], [0, 1, 15]);
    let rows = update_lines(&sample);
    draw_update(&mut frame, "v0.1.14 -> v0.1.15", &rows, 0, true, 1);
    write_preview("Anthill-Update-Preview.bmp", frame.clone()).map_err(|error| error.to_string())?;
    let extended = changelog::notes(include_str!("../CHANGELOG.md"), [0, 1, 12], [0, 1, 15]);
    let extended_rows = update_lines(&extended);
    draw_update(
        &mut frame,
        "v0.1.12 -> v0.1.15",
        &extended_rows,
        extended_rows.len().saturating_sub(NOTES_ROWS),
        true,
        1,
    );
    write_preview("Anthill-Update-Scrollbar.bmp", frame).map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn menu_hit_test_matches_drawn_buttons() {
        let options = main_options(false);
        assert_eq!(option_at(&options, 1, (ROW_LEFT, ROW_TOP)), None);
        assert_eq!(option_at(&options, 1, (ROW_LEFT, ROW_TOP + ROW_STRIDE)), Some(1));
        assert_eq!(option_at(&options, 1, (ROW_LEFT, ROW_TOP + ROW_STRIDE + ROW_HEIGHT)), None);
        assert_eq!(option_at(&options, 1, (ROW_LEFT + ROW_WIDTH, ROW_TOP + ROW_STRIDE)), None);
        assert_eq!(option_at(&options, 1, (ROW_LEFT, ROW_TOP + 4 * ROW_STRIDE)), Some(4));
        assert_eq!(option_at(&options, 1, (ROW_LEFT, ROW_TOP + 5 * ROW_STRIDE)), Some(5));
        assert_eq!(option_at(&options, 1, (ROW_LEFT, ROW_TOP + 6 * ROW_STRIDE)), Some(6));
    }
}
