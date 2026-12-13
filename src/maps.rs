use super::*;
pub(super) use crate::map_progress::Door;

pub(super) use crate::linear_campaign::Chapter;
impl Chapter {
    pub fn definition(self) -> &'static MapDefinition {
        &linear_campaign::mission(self).definition
    }
    pub fn layout(self) -> Map {
        linear_campaign::layout(self)
    }
    pub fn extent(self) -> (usize, usize) {
        linear_campaign::extent(self)
    }
    pub fn foes(self) -> usize {
        self.definition().spawns.len() + self.definition().waves.iter().map(|wave| wave.count).sum::<usize>()
    }
    pub fn item_total(self) -> usize {
        self.definition().pickups.len()
    }
    pub fn lever(self) -> Option<(usize, usize)> {
        let exit = self.definition().exit;
        exit.door.panel.filter(|_| exit.lever)
    }

    pub fn begin(self, previous: Option<&Game>) -> Game {
        let mut game = Game::at_entry(self);
        if let Some(old) = previous.filter(|old| self.same_episode(old.chapter)) {
            game.loadout = old.loadout;
            game.loadout.ammo = game.loadout.ammo.max(self.definition().carry_min_cells);
            game.episode_time = old.episode_time + old.time;
        } else if let Some((cells, rivets)) = self.spec().practice_kit {
            game.loadout.grant(Tool::Resonator);
            game.loadout.tool = Tool::Resonator;
            game.loadout.ammo = cells;
            game.loadout.rivets = rivets;
        }
        game
    }
}

pub(super) struct RadioCue {
    pub speaker: &'static str,
    pub message: &'static str,
}

// Each transmission stays on screen for three times the original 4.5-second cue.
pub(super) const RADIO_LINE_SECONDS: f32 = 13.5;

pub(super) fn transmission(age: f32, lines: &[(&'static str, &'static str)]) -> Option<RadioCue> {
    if age < 0.0 {
        return None;
    }
    let &(speaker, message) = lines.get((age / RADIO_LINE_SECONDS) as usize)?;
    Some(RadioCue { speaker, message })
}

#[cfg(test)]
mod radio_tests {
    use super::*;

    #[test]
    fn each_opening_is_readable_for_a_full_line_then_expires() {
        for chapter in Chapter::all() {
            let mut game = chapter.begin(None);
            let first = chapter.radio(&game).unwrap().message;
            game.time = RADIO_LINE_SECONDS - 0.01;
            assert_eq!(chapter.radio(&game).unwrap().message, first);
            game.time = RADIO_LINE_SECONDS;
            assert!(!first.is_empty() && first.len() <= 68);
            assert!(chapter.radio(&game).is_none());
        }
    }

    #[test]
    fn opening_a_gate_starts_a_timed_message_even_after_its_animation_ends() {
        for chapter in Chapter::all() {
            let mut game = chapter.begin(None);
            let started = 120.0;
            game.time = started + RADIO_LINE_SECONDS - 0.1;
            game.map_progress.exit_opened_at = Some(started);
            game.map_progress.door = OPEN_TIME;
            assert!(chapter.radio(&game).is_some());
            game.time = started + 2.0 * RADIO_LINE_SECONDS;
            assert!(chapter.radio(&game).is_none());
        }
    }
}

#[cfg(test)]
mod placement_tests {
    use super::*;

    #[test]
    fn no_campaign_supply_unlocks_a_workshop_weapon() {
        use PickupKind::*;
        for chapter in Chapter::all() {
            let mut game = chapter.begin(None);
            game.loadout = crate::weapons::PlayerLoadout::new();
            for supply in &chapter.definition().pickups {
                assert!(!matches!(supply.kind, Riveter(_) | Repeater(_)), "{}", chapter.title());
                if matches!(supply.kind, Rivets(_) | Cells(_) | Backpack) {
                    supply.kind.collect(&mut game);
                }
            }
            assert!(!game.owns_tool(Tool::Riveter) && !game.owns_tool(Tool::Repeater));
            assert_eq!(game.loadout.tool, Tool::Tongue);
        }
        let mut game = Chapter::Burrow.begin(None);
        game.loadout = crate::weapons::PlayerLoadout::new();
        Rivets(8).collect(&mut game);
        Cells(21).collect(&mut game);
        assert_eq!((game.loadout.rivets, game.loadout.ammo), (10, 42));
        Rivets(6).collect(&mut game);
        assert!(!game.owns_tool(Tool::Riveter));
    }

    #[test]
    fn an_empty_player_can_restock_cells_before_the_first_sector_gate() {
        for chapter in Chapter::all() {
            let mut game = chapter.begin(None);
            let level = game.level(&chapter.layout());
            let supply = chapter
                .definition()
                .pickups
                .iter()
                .find(|pickup| {
                    if !matches!(pickup.kind, PickupKind::Cells(_) | PickupKind::Resonator(_)) {
                        return false;
                    }
                    let path = world::route(&level, game.pos, pickup.pos, false);
                    !path.is_empty()
                        && sectors::at(sectors::zones(chapter), pickup.pos.x as i32, pickup.pos.y as i32) == 0
                })
                .unwrap_or_else(|| panic!("{} has no early public cells", chapter.title()));
            game.loadout.ammo = 0;
            game.pos = supply.pos;
            game.objective();
            assert!(
                game.owns_tool(Tool::Resonator) && game.loadout.ammo > 0,
                "{} did not supply a usable weapon",
                chapter.title()
            );
        }
    }
}

impl Chapter {
    pub fn radio(self, game: &Game) -> Option<RadioCue> {
        if game.finished || game.loadout.hp == 0 {
            return None;
        }
        linear_campaign::radio(game)
    }
}

pub(super) struct MapDefinition {
    pub map_extent: (usize, usize),
    pub landmarks: Box<[Landmark]>,
    pub geometry: &'static Geometry,
    pub entry: Point,
    pub angle: f32,
    pub carry_min_cells: u16,
    pub spawns: Box<[Spawn]>,
    pub waves: Box<[Wave]>,
    pub pickups: Box<[Pickup]>,
    pub exit: Exit,
    pub secrets: Box<[Secret]>,
}

pub(super) struct Landmark {
    pub tile: (i32, i32),
    pub label: &'static str,
}

pub(super) struct Secret {
    pub name: &'static str,
    pub door: Door,
    pub discovery: &'static [Point],
}

#[derive(Clone, Copy)]
pub(super) struct Exit {
    pub door: Door,
    pub lever: bool,
    pub requires: Activation,
    pub required_label: &'static str,
    pub status: &'static str,
    pub results: &'static str,
}
impl Exit {
    pub fn ready(self, game: &Game) -> bool {
        self.requires.met(game)
    }
}

#[derive(Clone, Copy)]
pub(super) enum Activation {
    Always,
    Nearby,
    Buried,
    Objective,
    LockkeeperDown,
}

pub(super) struct ActivationState {
    objective: bool,
    lockkeeper_down: bool,
}
impl ActivationState {
    pub fn from_game(game: &Game) -> Self {
        Self {
            objective: game.core,
            lockkeeper_down: matches!(game.chapter.spec().requires, Activation::LockkeeperDown)
                && linear_campaign::regent(game).hp == 0,
        }
    }
    pub fn met(&self, requirement: Activation) -> bool {
        match requirement {
            Activation::Always => true,
            Activation::Nearby | Activation::Buried => false,
            Activation::Objective => self.objective,
            Activation::LockkeeperDown => self.lockkeeper_down,
        }
    }
}
impl Activation {
    pub fn met(self, game: &Game) -> bool {
        ActivationState::from_game(game).met(self)
    }
}

pub(super) struct Wave {
    pub stand: Point,
    pub vents: Box<[Point]>,
    pub count: usize,
    pub requires: Activation,
}

impl Wave {
    pub fn spawn(&self, index: usize) -> Ant {
        let pos = self.vents[index % self.vents.len()];
        let mut ant = match index % 4 {
            1 => Ant::new(pos, AntKind::Worker),
            2 => Ant::new(pos, AntKind::Guard),
            _ => Ant::new(pos, AntKind::Spitter),
        };
        ant.active = false;
        // Reinforcement waves use their own lighter HP budget.
        ant.hp = enemy_ai::tougher(if !ant.is_worker() && !ant.is_spitter() { 42 } else { 28 });
        ant
    }
}

#[derive(Clone, Copy)]
pub(super) struct Spawn {
    pub pos: Point,
    kind: AntKind,
    pub when: Activation,
}
impl Spawn {
    pub const fn worker(pos: Point, when: Activation) -> Self {
        Self { pos, kind: AntKind::Worker, when }
    }
    pub const fn guard(pos: Point, when: Activation) -> Self {
        Self { pos, kind: AntKind::Guard, when }
    }
    pub const fn spitter(pos: Point, when: Activation) -> Self {
        Self { pos, kind: AntKind::Spitter, when }
    }
    pub const fn warden(pos: Point, when: Activation) -> Self {
        Self { pos, kind: AntKind::Warden, when }
    }
    pub const fn lockkeeper(pos: Point, when: Activation) -> Self {
        Self { pos, kind: AntKind::Regent, when }
    }

    pub fn create(&self) -> Ant {
        let mut ant = Ant::new(self.pos, self.kind);
        ant.active = matches!(self.when, Activation::Always | Activation::Nearby);
        if matches!(self.when, Activation::Nearby | Activation::Buried) {
            ant.patrol = true;
            ant.dormant = matches!(self.when, Activation::Nearby);
            match self.kind {
                AntKind::Worker => ant.hp = enemy_ai::tougher(28),
                AntKind::Guard => ant.hp = enemy_ai::tougher(42),
                _ => {}
            }
        }
        ant
    }
}

#[derive(Clone, Copy)]
pub(super) enum MissionItem {
    RootSeed,
    RelayLedger,
    SurveyNotebook,
    SignalCore,
    AmberCore,
}

#[derive(Clone, Copy)]
pub(super) enum PickupKind {
    RelayCrystal,
    VestLiner,
    WorkshopStock,
    Backpack,
    Armor(u8),
    Vest(u8),
    Aid(u8),
    FirstAid(u8),
    Cells(u8),
    Rivets(u8),
    Resonator(u8),
    Riveter(u8),
    Repeater(u8),
    ObjectiveItem(MissionItem),
}

#[derive(Clone, Copy)]
pub(super) struct PickupSprite {
    pub pixels: &'static [u8],
    pub edge: usize,
    pub bounds_slot: usize,
    pub scale: f32,
}

impl PickupSprite {
    fn display(pixels: &'static [u8; 384 * 384 * 4], bounds_slot: usize, scale: f32) -> Self {
        Self { pixels, edge: 384, bounds_slot, scale }
    }

    fn atlas(atlas: &'static [u8], tile: usize, bounds_slot: usize, scale: f32) -> Self {
        const EDGE: usize = 192;
        const TILE_BYTES: usize = EDGE * EDGE * 4;
        Self { pixels: &atlas[tile * TILE_BYTES..(tile + 1) * TILE_BYTES], edge: EDGE, bounds_slot, scale }
    }
}

impl PickupKind {
    pub fn collect(self, game: &mut Game) -> bool {
        match self {
            Self::Aid(_) if game.loadout.hp == PLAYER_HP => return false,
            Self::Resonator(_) if game.owns_tool(Tool::Resonator) => return false,
            Self::RelayCrystal => {
                if game.map_progress.relay_crystal_at.is_some() {
                    return false;
                }
                game.map_progress.relay_crystal_at = Some(game.time);
                game.sounds.sound = Some(Sound::Mechanism);
            }
            Self::VestLiner => {
                if !game.map_progress.vest_job.unpack(game.time) {
                    return false;
                }
            }
            Self::WorkshopStock => {
                if !game.map_progress.workshop.unpack(game.time) {
                    return false;
                }
            }
            Self::Backpack => {
                game.loadout.backpack = true;
                game.loadout.add_cells(24);
                game.loadout.add_rivets(8);
            }
            Self::Armor(amount) | Self::Vest(amount) => {
                game.loadout.armor = game.loadout.armor.saturating_add(amount).min(PLAYER_HP)
            }
            Self::Aid(amount) | Self::FirstAid(amount) => {
                game.loadout.hp = game.loadout.hp.saturating_add(amount).min(PLAYER_HP)
            }
            Self::Cells(amount) | Self::Resonator(amount) => {
                let amount = if matches!(self, Self::Resonator(_)) { u16::from(amount) } else { u16::from(amount) * 2 };
                game.loadout.add_cells(amount);
                if matches!(self, Self::Resonator(_)) {
                    game.loadout.grant(Tool::Resonator);
                    game.equip(Tool::Resonator);
                }
            }
            Self::Rivets(amount) | Self::Riveter(amount) => {
                let amount =
                    if matches!(self, Self::Riveter(_)) { amount } else { amount.saturating_add(amount.div_ceil(4)) };
                game.loadout.add_rivets(amount);
            }
            Self::Repeater(amount) => {
                game.loadout.add_cells(u16::from(amount));
            }
            Self::ObjectiveItem(_) => {
                if game.core {
                    return false;
                }
                game.core = true;
                game.objective_at = Some(game.time);
                game.sounds.sound = Some(Sound::Mechanism);
            }
        }
        let color = match self {
            Self::Aid(_) | Self::FirstAid(_) => Some(0x35a04f),
            Self::Armor(_) | Self::Vest(_) => Some(0x3c7fce),
            _ => None,
        };
        if let Some(color) = color {
            game.feedback.pickup_flash = Some((color, 0.28));
        }
        true
    }

    pub fn sprite(self) -> PickupSprite {
        use PickupKind::*;
        const OBJECTIVES: &[u8; 192 * 192 * 4 * 4] = include_bytes!("../assets/ancient-burrow-objectives.bgra");
        const SUPPLIES: &[u8; 192 * 192 * 4 * 5] = include_bytes!("../assets/ancient-burrow-supplies.bgra");
        const AMMO_EDGE: usize = 384;
        const CELLS: &[u8; AMMO_EDGE * AMMO_EDGE * 4] = include_bytes!("../assets/cells-pickup-hd.bgra");
        const RIVETS: &[u8; AMMO_EDGE * AMMO_EDGE * 4] = include_bytes!("../assets/rivets-pickup-hd.bgra");
        match self {
            Backpack => PickupSprite::atlas(include_bytes!("../assets/military-backpack.bgra"), 0, 13, 0.70),
            Armor(_) | Vest(_) => PickupSprite::atlas(SUPPLIES, 3, 0, 1.04),
            Aid(_) | FirstAid(_) => PickupSprite::atlas(SUPPLIES, 2, 1, 0.66),
            Cells(_) => PickupSprite { pixels: CELLS, edge: AMMO_EDGE, bounds_slot: 2, scale: 0.61 },
            VestLiner | WorkshopStock => PickupSprite::atlas(SUPPLIES, 4, 3, 0.66),
            RelayCrystal | ObjectiveItem(MissionItem::AmberCore) => PickupSprite::atlas(PICKUPS, 3, 4, 0.77),
            ObjectiveItem(item) => {
                let tile = item as usize;
                PickupSprite::atlas(OBJECTIVES, tile, 9 + tile, 0.77)
            }
            Rivets(_) => PickupSprite { pixels: RIVETS, edge: AMMO_EDGE, bounds_slot: 5, scale: 0.61 },
            Resonator(_) => PickupSprite::display(include_bytes!("../assets/resonator-display.bgra"), 6, 0.80),
            Riveter(_) => PickupSprite::display(include_bytes!("../assets/riveter-case.bgra"), 7, 0.94),
            Repeater(_) => PickupSprite::display(include_bytes!("../assets/repeater-profile.bgra"), 8, 1.04),
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct Pickup {
    pub pos: Point,
    pub kind: PickupKind,
    pub size: f32,
    pub radius: f32,
}
impl Pickup {
    pub const fn new(pos: Point, kind: PickupKind, size: f32, radius: f32) -> Self {
        Self { pos, kind, size, radius }
    }
}

#[cfg(test)]
mod encounter_tests {
    use super::*;

    #[test]
    fn live_patrols_and_buried_waves_match_the_map() {
        for chapter in Chapter::all() {
            let game = chapter.begin(None);
            let def = chapter.definition();
            let ants = &game.encounter.ants;
            assert_eq!(ants.len(), chapter.spec().enemies, "{chapter:?}");
            let (placed, waves) = ants.split_at(def.spawns.len());
            for (ant, spawn) in placed.iter().zip(&def.spawns) {
                assert_eq!(ant.active, matches!(spawn.when, Activation::Always | Activation::Nearby));
                assert_eq!(distance(ant.pos, spawn.pos), 0.0);
            }
            assert!(waves.iter().all(|ant| !ant.active));
            for wave in &def.waves {
                assert!(wave.count > 0 && wave.count <= 5 * wave.vents.len());
                for (i, &vent) in wave.vents.iter().enumerate() {
                    assert!(
                        wave.vents[..i].iter().all(|&other| distance(vent, other) >= 1.8),
                        "{chapter:?} has overlapping burrows"
                    );
                }
            }
        }
    }

    #[test]
    fn only_the_regent_unlocks_the_spillway() {
        let mut game = Chapter::Spillway.begin(None);
        let exit = game.chapter.definition().exit;
        game.encounter.ants.reverse();
        assert_eq!(game.encounter.ants.iter().filter(|a| a.is_regent()).count(), 1);
        for ant in &mut game.encounter.ants {
            if !ant.is_regent() {
                ant.hp = 0;
            }
        }
        assert!(!exit.ready(&game));
        game.encounter.ants.iter_mut().find(|a| a.is_regent()).unwrap().hp = 0;
        assert!(exit.ready(&game));
    }

    #[test]
    fn hidden_doors_do_not_share_a_material_with_the_exit() {
        for chapter in Chapter::all() {
            let def = chapter.definition();
            let mut used = std::collections::HashSet::from([def.exit.door.material]);
            for secret in &def.secrets {
                assert!(used.insert(secret.door.material), "{chapter:?}: {}", secret.name);
            }
        }
    }
}
