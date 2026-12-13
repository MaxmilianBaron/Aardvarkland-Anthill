use crate::weapons::Tool;
use std::{
    io,
    path::{Path, PathBuf},
};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Forward,
    Backward,
    Left,
    Right,
    TurnLeft,
    TurnRight,
    Sprint,
    Interact,
    Map,
    Restart,
    Tongue,
    Resonator,
    Riveter,
    Music,
    Repeater,
}

impl Action {
    pub const ALL: [Self; 15] = [
        Self::Forward,
        Self::Backward,
        Self::Left,
        Self::Right,
        Self::TurnLeft,
        Self::TurnRight,
        Self::Sprint,
        Self::Interact,
        Self::Map,
        Self::Restart,
        Self::Tongue,
        Self::Resonator,
        Self::Riveter,
        Self::Music,
        Self::Repeater,
    ];
    pub const WEAPONS: &[Self] = &Tool::bindings();

    pub fn label(self) -> &'static str {
        [
            "Move forward",
            "Move backward",
            "Strafe left",
            "Strafe right",
            "Turn left",
            "Turn right",
            "Sprint",
            "Interact",
            "Automap",
            "Restart map",
            "Equip tongue",
            "Equip Resonator",
            "Equip Riveter",
            "Toggle music",
            "Equip Repeater",
        ][self as usize]
    }
    fn id(self) -> &'static str {
        [
            "forward",
            "backward",
            "left",
            "right",
            "turn-left",
            "turn-right",
            "sprint",
            "interact",
            "map",
            "restart",
            "tongue",
            "resonator",
            "riveter",
            "music-toggle",
            "repeater",
        ][self as usize]
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Detail {
    Fast,
    Full,
    Fine,
}

impl Detail {
    pub fn cycle(self, previous: bool) -> Self {
        use Detail::*;
        match (self, previous) {
            (Fast, false) | (Fine, true) => Full,
            (Full, false) | (Fast, true) => Fine,
            (Fine, false) | (Full, true) => Fast,
        }
    }
}

#[derive(Clone, Copy)]
pub struct Settings {
    keys: [u8; Action::ALL.len()],
    pub master: u8,
    pub music: u8,
    pub detail: Detail,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            keys: [b'W', b'S', b'A', b'D', 37, 39, 16, 32, 9, b'R', b'1', b'2', b'3', 119, b'4'],
            master: 100,
            music: 100,
            detail: Detail::Full,
        }
    }
}

impl Settings {
    pub fn path() -> Option<PathBuf> {
        crate::checkpoint::Checkpoint::path().ok().map(|path| path.with_file_name("settings-v2.txt"))
    }

    pub fn load(path: Option<&Path>) -> Self {
        path.and_then(|path| {
            crate::profile_store::load(path, Self::parse).ok().flatten().or_else(|| {
                crate::profile_store::load(&path.with_file_name("settings-v1.txt"), Self::parse_v1).ok().flatten()
            })
        })
        .unwrap_or_default()
    }

    fn parse(text: &str) -> Option<Self> {
        let mut lines = text.lines();
        if lines.next()? != "anthill-settings-2" {
            return None;
        }
        let mut settings = Self::default();
        let mut bindings = [None; Action::ALL.len()];
        let mut supersample = false;
        let mut seen_master = false;
        let mut seen_music = false;
        for line in lines {
            let (id, value) = line.split_once('=')?;
            if id == "full-detail" {
                settings.detail = if value.parse().ok()? { Detail::Full } else { Detail::Fast };
            } else if id == "supersample" {
                supersample = value.parse().ok()?;
            } else if id == "master-volume" || id == "music-volume" {
                let (volume, seen) = if id == "master-volume" {
                    (&mut settings.master, &mut seen_master)
                } else {
                    (&mut settings.music, &mut seen_music)
                };
                *volume = value.parse().ok()?;
                if *volume > 100 || *seen {
                    return None;
                }
                *seen = true;
            } else if let Some(action) = Action::ALL.into_iter().find(|action| action.id() == id) {
                let code = value.parse().ok()?;
                if !valid_key(code) || bindings.contains(&Some(code)) || bindings[action as usize].is_some() {
                    return None;
                }
                bindings[action as usize] = Some(code);
            }
        }
        if supersample && settings.detail == Detail::Full {
            settings.detail = Detail::Fine;
        }
        for (action, code) in Action::ALL.into_iter().zip(bindings) {
            if let Some(code) = code {
                settings.rebind(action, code);
            }
        }
        Some(settings)
    }

    fn parse_v1(text: &str) -> Option<Self> {
        let mut values = text.split_ascii_whitespace();
        if values.next()? != "anthill-settings-1" {
            return None;
        }
        let mut settings = Self::default();
        for index in 0..14 {
            let code = values.next()?.parse().ok()?;
            if !valid_key(code) || settings.keys[..index].contains(&code) {
                return None;
            }
            settings.keys[index] = code;
        }
        settings.master = values.next()?.parse().ok()?;
        settings.music = values.next()?.parse().ok()?;
        if settings.master > 100 || settings.music > 100 || values.next().is_some() {
            return None;
        }
        Some(settings)
    }

    fn encode(self) -> String {
        use std::fmt::Write;
        let mut text = String::from("anthill-settings-2\n");
        for action in Action::ALL {
            let _ = writeln!(text, "{}={}", action.id(), self.key(action));
        }
        let _ = writeln!(text, "full-detail={}", self.detail != Detail::Fast);
        if self.detail == Detail::Fine {
            text.push_str("supersample=true\n");
        }
        let _ = writeln!(text, "master-volume={}\nmusic-volume={}", self.master, self.music);
        text
    }

    pub fn save(self, path: Option<&Path>) -> io::Result<()> {
        let path = path.ok_or_else(|| io::Error::other("Settings folder unavailable"))?;
        crate::profile_store::save(path, self.encode().as_bytes(), Self::parse)
    }

    pub fn key(self, action: Action) -> usize {
        usize::from(self.keys[action as usize])
    }

    pub fn rebind(&mut self, action: Action, key: u8) {
        let index = action as usize;
        if let Some(other) = self.keys.iter().position(|code| *code == key) {
            self.keys.swap(index, other);
        } else {
            self.keys[index] = key;
        }
    }

    pub fn reset_keys(&mut self) {
        self.keys = Self::default().keys;
    }
}

pub fn valid_key(code: u8) -> bool {
    matches!(code,9|16..=18|32|33..=40|45..=46|b'0'..=b'9'|b'A'..=b'Z'|96..=105|112..=123)
}

pub fn key_name(code: usize) -> String {
    match code {
        9 => "Tab",
        16 => "Shift",
        17 => "Ctrl",
        18 => "Alt",
        32 => "Space",
        33 => "Page Up",
        34 => "Page Down",
        35 => "End",
        36 => "Home",
        37 => "Left",
        38 => "Up",
        39 => "Right",
        40 => "Down",
        45 => "Insert",
        46 => "Delete",
        48..=57 | 65..=90 => return (code as u8 as char).to_string(),
        96..=105 => return format!("Num {}", code - 96),
        112..=123 => return format!("F{}", code - 111),
        _ => "?",
    }
    .to_owned()
}

pub(super) fn gear_key_name(code: usize) -> String {
    match code {
        16 => "Shf",
        32 => "Spc",
        33 => "PgUp",
        34 => "PgDn",
        37 => "Left",
        39 => "Rght",
        45 => "Ins",
        46 => "Del",
        96..=105 => return format!("N{}", code - 96),
        _ => return key_name(code),
    }
    .to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn settings_round_trip_and_rebinding_swaps_conflicts() {
        let mut config = Settings::default();
        config.rebind(Action::Interact, b'W');
        assert_eq!(config.key(Action::Forward), 32);
        assert_eq!(Settings::parse("anthill-settings-2\nmusic-volume=72\n").unwrap().detail, Detail::Full);
        for detail in [Detail::Fast, Detail::Full, Detail::Fine] {
            config.detail = detail;
            assert_eq!(detail.cycle(true).cycle(false), detail);
            assert_eq!(Settings::parse(&config.encode()).unwrap().detail, detail);
        }
        config.detail = Detail::Fast;
        config.music = 42;
        let decoded = Settings::parse(&config.encode()).unwrap();
        assert_eq!(decoded.key(Action::Interact), b'W' as usize);
        assert_eq!(decoded.music, 42);
        assert_eq!(decoded.detail, Detail::Fast);
        assert!(Settings::parse("invalid").is_none());
    }

    #[test]
    fn each_weapon_binding_round_trips() {
        let mut settings = Settings::default();
        for (&action, key) in Action::WEAPONS.iter().zip([b'J', b'K', b'L', b'M']) {
            settings.rebind(action, key);
        }
        let decoded = Settings::parse(&settings.encode()).unwrap();
        for (&action, key) in Action::WEAPONS.iter().zip([b'J', b'K', b'L', b'M']) {
            assert_eq!(decoded.key(action), usize::from(key));
        }
    }

    #[test]
    fn named_settings_can_be_extended_and_legacy_settings_are_readable() {
        let legacy = Settings::parse_v1("anthill-settings-1 87 83 65 68 37 39 16 32 9 82 49 50 51 119 92 44").unwrap();
        assert_eq!((legacy.master, legacy.music), (92, 44));
        let text = "anthill-settings-2\nnew-feature=foo\nmusic-volume=44\ninteract=87\n";
        let extended = Settings::parse(text).unwrap();
        assert_eq!((extended.key(Action::Interact), extended.key(Action::Forward)), (87, 32));
        assert_eq!(extended.music, 44);
        assert!(Settings::parse("anthill-settings-2\nforward=88\nleft=88\n").is_none());
    }
}
