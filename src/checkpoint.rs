use super::*;
use crate::weapons::PlayerLoadout;
use std::io;
use std::path::{Path, PathBuf};

const LEGACY_WEAPONS: [Tool; 3] = [Tool::Resonator, Tool::Riveter, Tool::Repeater];

fn completion(status: &str) -> Option<bool> {
    match status {
        "active" => Some(false),
        "complete" => Some(true),
        _ => None,
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Checkpoint {
    chapter: Chapter,
    loadout: PlayerLoadout,
    time: f32,
    complete: bool,
}

impl Checkpoint {
    pub fn from_entry(g: &Game) -> Self {
        Self { chapter: g.chapter, loadout: g.loadout, time: g.episode_time, complete: false }
    }
    pub fn after_exit(finished: &Game, next: Option<&Game>) -> Self {
        debug_assert!(finished.finished);
        if let Some(entry) = next {
            return Self::from_entry(entry);
        }
        Self { time: finished.episode_time + finished.time, complete: true, ..Self::from_entry(finished) }
    }
    pub fn is_complete(self) -> bool {
        self.complete
    }
    pub fn time(self) -> f32 {
        self.time
    }
    pub fn episode_title(self) -> &'static str {
        self.chapter.episode().title
    }
    pub fn title(self) -> &'static str {
        self.chapter.title()
    }
    pub fn resume(self) -> Option<Game> {
        if self.complete {
            return None;
        }
        let mut g = self.chapter.begin(None);
        g.loadout = self.loadout;
        g.episode_time = self.time;
        Some(g)
    }
    pub fn practice(chapter: Chapter, saved: Option<Self>) -> Game {
        let mut game = chapter.begin(None);
        if let Some(checkpoint) = saved.filter(|s| chapter.same_episode(s.chapter)) {
            // Map selection must neither bypass a workshop nor require replaying
            // a finished campaign to try an upgrade on a later map.
            for earlier in chapter.episode().chapters().take_while(|&m| m != chapter) {
                let Some(tool) = earlier.spec().unlock else {
                    continue;
                };
                if checkpoint.loadout.owns(tool) {
                    game.loadout.grant(tool);
                }
            }
        }
        game
    }
    pub fn path() -> io::Result<PathBuf> {
        let folder = std::env::var_os("AARDVARKLAND_SAVE_DIR")
            .map(PathBuf::from)
            .or_else(crate::profile_store::default_directory)
            .ok_or_else(|| io::Error::other("Local application data path unavailable"))?;
        Ok(folder.join("campaign-v1.txt"))
    }
    pub fn load(path: &Path) -> io::Result<Option<Self>> {
        crate::profile_store::load(path, Self::parse)
    }
    fn parse(text: &str) -> Option<Self> {
        let parts = text.split_ascii_whitespace().collect::<Vec<_>>();
        match parts.as_slice() {
            ["aardvarkland-3", chapter, hp, armor, ammo, rivets, tool, time, status, owned, extra @ ..] => {
                let mut loadout = PlayerLoadout::new();
                for &item in extra {
                    match item {
                        "backpack" if !loadout.backpack => loadout.backpack = true,
                        "rivet-guide" if !loadout.guided_riveter => loadout.guided_riveter = true,
                        "relay-lens" if !loadout.focused_resonator => loadout.focused_resonator = true,
                        "tuned-coil" if !loadout.tuned_repeater => loadout.tuned_repeater = true,
                        "plate" if !loadout.repair_plate => loadout.repair_plate = true,
                        _ => return None,
                    }
                }
                if *owned != "-" {
                    for id in owned.split(',') {
                        if !loadout.grant(Tool::from_save_id(id.parse().ok()?)?) {
                            return None;
                        }
                    }
                }
                Self::from_fields([chapter, hp, armor, ammo, rivets, tool, time], loadout, completion(status)?)
            }
            [version, chapter, hp, armor, resonator, riveter, ammo, rivets, tool, time, extra @ ..] => {
                let (repeater, complete) = match (*version, extra) {
                    ("aardvarkland-1", []) => ("0", false),
                    ("aardvarkland-1", [repeater]) => (*repeater, false),
                    ("aardvarkland-2", [repeater, status]) => (*repeater, completion(status)?),
                    _ => return None,
                };
                let mut loadout = PlayerLoadout::new();
                for (weapon, flag) in LEGACY_WEAPONS.into_iter().zip([*resonator, *riveter, repeater]) {
                    match flag {
                        "1" => {
                            loadout.grant(weapon);
                        }
                        "0" => {}
                        _ => return None,
                    }
                }
                Self::from_fields([chapter, hp, armor, ammo, rivets, tool, time], loadout, complete)
            }
            _ => None,
        }
    }

    fn from_fields(
        [chapter, hp, armor, ammo, rivets, tool, time]: [&str; 7],
        mut loadout: PlayerLoadout,
        complete: bool,
    ) -> Option<Self> {
        let chapter = Chapter::from_save_id(chapter)?;
        loadout.hp = hp.parse().ok()?;
        loadout.armor = armor.parse().ok()?;
        loadout.ammo = ammo.parse().ok()?;
        loadout.rivets = rivets.parse().ok()?;
        loadout.tool = Tool::from_save_id(tool.parse().ok()?)?;
        let time: f32 = time.parse().ok()?;
        if loadout.hp == 0
            || loadout.hp > PLAYER_HP
            || loadout.armor > 100
            || !loadout.owns(loadout.tool)
            || (loadout.guided_riveter && !loadout.owns(Tool::Riveter))
            || (loadout.focused_resonator && !loadout.owns(Tool::Resonator))
            || (loadout.tuned_repeater && !loadout.owns(Tool::Repeater))
            || loadout.ammo > PlayerLoadout::MAX_SAVED_CELLS
            || !time.is_finite()
            || time < 0.0
        {
            return None;
        }
        Some(Self { chapter, loadout, time, complete })
    }
    pub fn write(self, path: &Path) -> io::Result<()> {
        crate::profile_store::save(path, self.encode().as_bytes(), Self::parse)
    }

    fn status(self) -> &'static str {
        if self.complete {
            "complete"
        } else {
            "active"
        }
    }

    fn encode(self) -> String {
        let loadout = self.loadout;
        // Keep saves usable by released builds until an acquired weapon needs the ID list.
        if loadout.guided_riveter
            || loadout.focused_resonator
            || loadout.backpack
            || loadout.repair_plate
            || loadout.tuned_repeater
            || loadout.owned_tools().any(|tool| tool != Tool::Tongue && !LEGACY_WEAPONS.contains(&tool))
        {
            return self.encode_ids();
        }
        let [resonator, riveter, repeater] = LEGACY_WEAPONS.map(|tool| u8::from(loadout.owns(tool)));
        format!(
            "aardvarkland-2 {} {} {} {resonator} {riveter} {} {} {} {} {repeater} {}\n",
            self.chapter.save_id(),
            loadout.hp,
            loadout.armor,
            loadout.ammo,
            loadout.rivets,
            loadout.tool.save_id(),
            self.time,
            self.status()
        )
    }

    fn encode_ids(self) -> String {
        let loadout = self.loadout;
        let ids = loadout
            .owned_tools()
            .filter(|&tool| tool != Tool::Tongue)
            .map(|tool| tool.save_id().to_string())
            .collect::<Vec<_>>()
            .join(",");
        let owned = if ids.is_empty() { "-" } else { &ids };
        let backpack = if loadout.backpack { " backpack" } else { "" };
        let guide = if loadout.guided_riveter { " rivet-guide" } else { "" };
        let lens = if loadout.focused_resonator { " relay-lens" } else { "" };
        let coil = if loadout.tuned_repeater { " tuned-coil" } else { "" };
        let plate = if loadout.repair_plate { " plate" } else { "" };
        format!(
            "aardvarkland-3 {} {} {} {} {} {} {} {} {owned}{backpack}{plate}{coil}{lens}{guide}\n",
            self.chapter.save_id(),
            loadout.hp,
            loadout.armor,
            loadout.ammo,
            loadout.rivets,
            loadout.tool.save_id(),
            self.time,
            self.status()
        )
    }
}

pub fn verify_new_process(expected: Checkpoint) -> Result<(), String> {
    let output = std::process::Command::new(std::env::current_exe().map_err(|e| e.to_string())?)
        .arg("--probe-checkpoint")
        .output()
        .map_err(|e| e.to_string())?;
    if !output.status.success() || String::from_utf8_lossy(&output.stdout).trim() != format!("{expected:?}") {
        return Err(format!(
            "New process did not restore the expected checkpoint: {:?} {}",
            output.status,
            String::from_utf8_lossy(&output.stderr)
        ));
    }
    Ok(())
}

pub fn check() -> Result<(), String> {
    let path = Checkpoint::path().map_err(|error| error.to_string())?;

    let mut earned = Chapter::Spillway.begin(None);
    earned.loadout.grant(Tool::Riveter);
    earned.loadout.grant(Tool::Repeater);
    let saved = Checkpoint::from_entry(&earned);
    let mut available = (false, false);
    for chapter in earned.chapter.episode().chapters() {
        let tools = |g: Game| (g.owns_tool(Tool::Riveter), g.owns_tool(Tool::Repeater));
        if tools(Checkpoint::practice(chapter, None)) != (false, false)
            || tools(Checkpoint::practice(chapter, Some(saved))) != available
        {
            return Err(format!("Incorrect workshop access on {}", chapter.title()));
        }
        if chapter == Chapter::Burrow {
            available.0 = true;
        }
        if chapter == Chapter::Roots {
            available.1 = true;
        }
    }

    let mut previous = Chapter::Roots.begin(None);
    previous.loadout.grant(Tool::Riveter);
    previous.loadout.hp = 47;
    previous.loadout.armor = 31;
    previous.loadout.ammo = 19;
    previous.loadout.rivets = 6;
    previous.loadout.tool = Tool::Riveter;
    previous.episode_time = 226.25;
    previous.time = 43.5;
    let entry = Chapter::Relay.begin(Some(&previous));
    let data = Checkpoint::from_entry(&entry);
    std::fs::create_dir_all(path.parent().ok_or("Missing checkpoint folder")?).map_err(|error| error.to_string())?;
    std::fs::write(&path, b"aardvarkland-1 roots 47 31 1 1 19 6 2 226.25\n").map_err(|error| error.to_string())?;
    verify_new_process(Checkpoint::from_entry(&previous))?;
    data.write(&path).map_err(|error| error.to_string())?;
    verify_new_process(data)?;
    let restored = Checkpoint::load(&path)
        .map_err(|e| e.to_string())?
        .and_then(Checkpoint::resume)
        .ok_or("Missing active checkpoint")?;
    if Checkpoint::from_entry(&restored) != data
        || restored.pos != entry.pos
        || restored.items() != 0
        || restored.secrets() != 0
    {
        return Err("Restored checkpoint does not match the new map entry".into());
    }
    std::fs::write(&path, b"incomplete save").map_err(|e| e.to_string())?;
    verify_new_process(Checkpoint::from_entry(&previous))?;
    data.write(&path).map_err(|e| e.to_string())?;
    verify_new_process(data)?;
    println!("Cold-process resume, replacement and backup passed: {}. HP {}, armor {}, cells {}, rivets {}, both weapons, selected Riveter.",
        data.title(),restored.loadout.hp,restored.loadout.armor,restored.loadout.ammo,restored.loadout.rivets);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rivet_guide_is_carried_to_spillway_and_requires_a_riveter() {
        let mut vault = Chapter::Vault.begin(None);
        vault.loadout.grant(Tool::Riveter);
        vault.loadout.guided_riveter = true;
        let spillway = Chapter::Spillway.begin(Some(&vault));
        let save = Checkpoint::from_entry(&spillway).encode();
        assert_eq!(Checkpoint::parse(&save).unwrap().resume().unwrap().loadout, spillway.loadout);
        assert!(Checkpoint::parse(&save.replace("rivet-guide", "rivet-guide rivet-guide")).is_none());
        assert!(Checkpoint::parse("aardvarkland-3 spillway 90 5 20 1 1 12 active 1 rivet-guide").is_none());
        assert!(!Checkpoint::parse(&save.replace(" rivet-guide", "")).unwrap().loadout.guided_riveter);
    }

    #[test]
    fn relay_lens_crosses_the_vault_checkpoint_only_with_a_resonator() {
        let mut relay = Chapter::Relay.begin(None);
        relay.loadout.grant(Tool::Resonator);
        relay.loadout.focused_resonator = true;
        let vault = Chapter::Vault.begin(Some(&relay));
        let save = Checkpoint::from_entry(&vault).encode();
        assert_eq!(Checkpoint::parse(&save).unwrap().resume().unwrap().loadout, relay.loadout);
        assert!(Checkpoint::parse(&save.replace("relay-lens", "relay-lens relay-lens")).is_none());
        assert!(Checkpoint::parse("aardvarkland-3 relay 90 5 20 1 1 12 active - relay-lens").is_none());
        assert!(!Checkpoint::parse(&save.replace(" relay-lens", "")).unwrap().loadout.focused_resonator);
    }

    #[test]
    fn survey_coil_crosses_the_relay_checkpoint_and_requires_a_repeater() {
        let mut game = Chapter::Survey.begin(None);
        game.loadout.grant(Tool::Repeater);
        game.loadout.tuned_repeater = true;
        let relay = Chapter::Relay.begin(Some(&game));
        let save = Checkpoint::from_entry(&relay);
        let text = save.encode();
        assert_eq!(Checkpoint::parse(&text).unwrap().resume().unwrap().loadout, game.loadout);
        assert!(Checkpoint::parse(&text.replace("tuned-coil", "tuned-coil tuned-coil")).is_none());
        assert!(Checkpoint::parse("aardvarkland-3 relay 90 5 20 1 1 12 active 1,2 tuned-coil").is_none());
        assert!(!Checkpoint::parse("aardvarkland-3 relay 90 5 20 1 1 12 active 1,2,3").unwrap().loadout.tuned_repeater);
    }

    #[test]
    fn spare_plate_is_carried_and_saved_independently_of_the_backpack() {
        for backpack in [false, true] {
            let mut foundry = Chapter::Foundry.begin(None);
            foundry.loadout.armor = 21;
            foundry.loadout.backpack = backpack;
            foundry.loadout.repair_plate = true;
            let next = Chapter::Roots.begin(Some(&foundry));
            let saved = Checkpoint::from_entry(&next);
            let mut restored = Checkpoint::parse(&saved.encode()).unwrap().resume().unwrap();
            assert_eq!(restored.loadout, foundry.loadout);
            restored.loadout.absorb_hit(2);
            assert_eq!(restored.loadout.armor, 40);
            assert!(!restored.loadout.repair_plate);
            let spent = Checkpoint::from_entry(&restored);
            assert_eq!(Checkpoint::parse(&spent.encode()), Some(spent));
        }
        let legacy = "aardvarkland-2 foundry 85 10 1 1 40 6 2 120.5 0 active";
        assert!(!Checkpoint::parse(legacy).unwrap().resume().unwrap().loadout.repair_plate);
    }

    #[test]
    fn backpack_capacity_and_supply_survive_checkpoint_roundtrip() {
        let mut game = Chapter::Burrow.begin(None);
        game.loadout.ammo = 195;
        game.loadout.rivets = 49;
        use crate::maps::PickupKind;
        PickupKind::Cells(20).collect(&mut game);
        PickupKind::Rivets(6).collect(&mut game);
        assert_eq!((game.loadout.ammo, game.loadout.rivets), (200, 50));
        PickupKind::Backpack.collect(&mut game);
        PickupKind::Backpack.collect(&mut game);
        assert_eq!((game.loadout.ammo, game.loadout.rivets), (248, 66));
        let next = Chapter::Foundry.begin(Some(&game));
        let saved = Checkpoint::from_entry(&next);
        let mut resumed = Checkpoint::parse(&saved.encode()).unwrap().resume().unwrap();
        assert_eq!((resumed.loadout.cells_capacity(), resumed.loadout.rivets_capacity()), (400, 100));
        assert_eq!((resumed.loadout.ammo, resumed.loadout.rivets), (248, 66));
        resumed.loadout.add_cells(1000);
        resumed.loadout.add_rivets(255);
        assert_eq!((resumed.loadout.ammo, resumed.loadout.rivets), (400, 100));
    }

    #[test]
    fn old_checkpoints_and_repeater_checkpoints_both_resume() {
        let old = "aardvarkland-1 last-spillway 85 10 1 1 40 6 2 120.5";
        let new = "aardvarkland-1 last-spillway 85 10 1 1 40 6 3 120.5 1";
        assert!(!Checkpoint::parse(old).unwrap().resume().unwrap().owns_tool(Tool::Repeater));
        let resumed = Checkpoint::parse(new).unwrap().resume().unwrap();
        assert!(resumed.owns_tool(Tool::Repeater) && resumed.loadout.tool == Tool::Repeater);
        assert!(Checkpoint::parse(new.trim_end_matches(" 1")).is_none());
    }

    #[test]
    fn shipped_map_ids_keep_their_meaning_in_legacy_saves() {
        let published = [
            ("burrow", Chapter::Burrow),
            ("foundry", Chapter::Foundry),
            ("roots", Chapter::Roots),
            ("relay", Chapter::Relay),
            ("signal-vault", Chapter::Vault),
            ("last-spillway", Chapter::Spillway),
            ("elaras-survey", Chapter::Survey),
        ];
        for (id, chapter) in published {
            let old = format!("aardvarkland-1 {id} 85 10 1 1 40 6 2 120.5");
            let saved = Checkpoint::parse(&old).unwrap();
            assert_eq!(saved.chapter, chapter);
            assert_eq!(saved.resume().unwrap().chapter, chapter);
        }
    }

    #[test]
    fn completed_save_is_terminal() {
        let data = Checkpoint::parse("aardvarkland-2 last-spillway 85 10 1 1 40 6 3 120.5 1 complete").unwrap();
        assert!(data.is_complete());
        assert_eq!(data.time(), 120.5);
        assert!(data.resume().is_none());
        assert!(Checkpoint::parse("aardvarkland-2 last-spillway 85 10 1 1 40 6 3 120.5 1 unknown").is_none());
    }

    #[test]
    fn stable_weapon_id_saves_and_released_save_format_agree() {
        let legacy = "aardvarkland-2 last-spillway 85 10 1 1 40 6 3 120.5 1 complete\n";
        let checkpoint = Checkpoint::parse(legacy).unwrap();
        assert_eq!(checkpoint.encode(), legacy);
        let ids = "aardvarkland-3 last-spillway 85 10 40 6 3 120.5 complete 1,2,3\n";
        assert_eq!(checkpoint.encode_ids(), ids);
        assert_eq!(Checkpoint::parse(ids), Some(checkpoint));

        let start = Checkpoint::from_entry(&Chapter::Burrow.begin(None));
        assert_eq!(Checkpoint::parse(&start.encode_ids()), Some(start));
        for invalid in ["1,2", "1,2,3,3", "1,2,3,255", "1,2,3,0", "1,2,3,"] {
            assert!(Checkpoint::parse(&ids.replace("1,2,3", invalid)).is_none(), "{invalid}");
        }
    }
}
