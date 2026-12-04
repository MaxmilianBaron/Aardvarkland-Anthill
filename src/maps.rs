use super::*;
use super::enemy_ai::EnemyTactics;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Chapter { Burrow, Foundry, Roots, Relay, Vault, Spillway, Survey }

impl Chapter {
    pub const BURROW: Self = Self::Burrow;
    pub const FOUNDRY: Self = Self::Foundry;
    pub const ROOTS: Self = Self::Roots;
    pub const RELAY: Self = Self::Relay;
    pub const VAULT: Self = Self::Vault;
    pub const SPILLWAY: Self = Self::Spillway;
    pub const SURVEY: Self = Self::Survey;

    const ORDER: [Self; 7] = [Self::BURROW, Self::FOUNDRY, Self::ROOTS, Self::RELAY,
        Self::VAULT, Self::SPILLWAY, Self::SURVEY];

    pub fn all() -> impl ExactSizeIterator<Item = Self> { Self::ORDER.into_iter() }
    pub fn main_route() -> impl Iterator<Item = Self> { Self::all().filter(|&chapter|chapter!=Self::SURVEY) }
    pub fn index(self) -> usize { Self::all().position(|chapter|chapter==self).expect("chapter in map order") }
    pub fn definition(self) -> &'static MapDefinition {
        match self {
            Self::Burrow => &burrow::DEFINITION,
            Self::Foundry => &foundry::DEFINITION,
            Self::Roots => &roots::DEFINITION,
            Self::Relay => &relay::DEFINITION,
            Self::Vault => &signal_vault::DEFINITION,
            Self::Spillway => &spillway::DEFINITION,
            Self::Survey => &lost_survey::DEFINITION,
        }
    }
    pub fn save_id(self) -> &'static str { self.definition().save_id }
    pub fn from_save_id(id: &str) -> Option<Self> { Self::all().find(|chapter|chapter.save_id()==id) }
    pub fn title(self) -> &'static str { self.definition().title }
    pub fn score(self) -> music::Track { self.definition().score }
    pub fn par(self) -> u32 { self.definition().par }
    pub fn layout(self) -> Map {
        let definition=self.definition();
        Map::new((definition.tiles)(), definition.geometry)
    }
    pub fn foes(self) -> usize { self.definition().spawns.len()+self.definition().waves.iter().map(|wave|wave.count).sum::<usize>() }
    pub fn item_total(self) -> usize { self.definition().pickups.len() }
    pub fn next(self) -> Option<Self> {
        if self==Self::SURVEY { Some(Self::RELAY) }
        else { Self::main_route().skip_while(|&chapter|chapter!=self).nth(1) }
    }
    pub fn lever(self) -> Option<(usize, usize)> {
        let exit = self.definition().exit;
        exit.lever.then_some(exit.control)
    }

    pub fn begin(self, previous: Option<&Game>) -> Game {
        let mut game = Game::at_entry(self);
        (self.definition().loadout)(&mut game);
        if let Some(old) = previous {
            game.hp=old.hp;
            game.armor=old.armor;
            game.owned=old.owned;
            game.riveter=old.riveter;
            game.repeater=old.repeater;
            game.ammo=old.ammo.max(self.definition().carry_min_cells);
            game.rivets=old.rivets;
            game.tool=old.tool;
            game.episode_time=old.episode_time+old.time;
        }
        game
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum PortraitCue { None, Concern, Relief }

pub(super) struct RadioCue {
    pub speaker: &'static str,
    pub message: &'static str,
    pub portrait: PortraitCue,
}

impl Chapter {
    pub fn radio(self, game: &Game) -> Option<RadioCue> {
        if game.finished || game.hp == 0 { return None; }
        self.definition().radio.and_then(|radio| radio(game))
    }
}

pub(super) struct MapDefinition {
    pub title: &'static str,
    // Released IDs are part of the save format and must remain stable.
    pub save_id: &'static str,
    pub score: music::Track,
    pub par: u32,
    pub tiles: fn() -> world::Tiles,
    pub map_extent: (usize, usize),
    pub geometry: &'static Geometry,
    pub entry: Point,
    pub angle: f32,
    pub loadout: fn(&mut Game),
    pub carry_min_cells:u8,
    pub radio: Option<fn(&Game)->Option<RadioCue>>,
    pub spawns: &'static [Spawn],
    pub waves: &'static [Wave],
    pub enemy_tactics: EnemyTactics,
    pub pickups: &'static [Pickup],
    pub exit: Exit,
    pub update: Option<fn(&mut Game)>,
    pub secret_total: usize,
    pub secrets: &'static [Secret],
    pub burrow_mechanisms: bool,
    pub shade: fn(u32, Point, f32, bool) -> u32,
}

pub(super) struct Secret {
    pub name: &'static str,
    pub material: u8,
    pub doors: &'static [(usize,usize)],
    pub discovery: &'static [Point],
}

#[derive(Clone, Copy)]
pub(super) struct Exit {
    pub control: (usize,usize),
    pub tiles: &'static [(usize,usize)],
    pub lever: bool,
    pub requires: Activation,
    pub reached: fn(Point) -> bool,
    pub required_label: &'static str,
    pub status: &'static str,
    pub results: &'static str,
}
impl Exit {
    pub fn ready(self, game: &Game) -> bool { self.requires.met(game) }
}

#[derive(Clone, Copy)]
pub(super) enum Activation { Always, Nearby, Buried, Objective, ExitOpen, ArmoryOpen, CacheOpen, LockkeeperDown }

pub(super) struct ActivationState {
    objective: bool,
    exit: bool,
    armory: bool,
    cache: bool,
    lockkeeper_down: bool,
}
impl ActivationState {
    pub fn from_game(game: &Game) -> Self {
        Self { objective:game.core, exit:game.door_open(), armory:game.armory_open(), cache:game.cache_open(),
            lockkeeper_down:game.chapter==Chapter::SPILLWAY && game.ants[spillway::LOCKKEEPER].hp==0 }
    }
    pub fn met(&self, requirement: Activation) -> bool {
        match requirement {
            Activation::Always => true,
            Activation::Nearby | Activation::Buried => false,
            Activation::Objective => self.objective,
            Activation::ExitOpen => self.exit,
            Activation::ArmoryOpen => self.armory,
            Activation::CacheOpen => self.cache,
            Activation::LockkeeperDown => self.lockkeeper_down,
        }
    }
}
impl Activation {
    pub fn met(self, game: &Game) -> bool { ActivationState::from_game(game).met(self) }
}

pub(super) struct Wave {
    pub stand: Point,
    pub vents: &'static [Point],
    pub count: usize,
}

impl Wave {
    pub fn spawn(&self, index: usize) -> Ant {
        let pos=self.vents[index%self.vents.len()];
        let mut ant=Ant::new(pos,index%9==8);
        ant.hp=if ant.guard {42} else {28};
        ant
    }
}

#[derive(Clone, Copy)]
enum AntKind { Worker, Guard, Spitter, Warden, Lockkeeper }

pub(super) struct Spawn { pub pos: Point, kind: AntKind, pub when: Activation }
impl Spawn {
    pub const fn worker(pos: Point, when: Activation) -> Self { Self {pos,kind:AntKind::Worker,when} }
    pub const fn guard(pos: Point, when: Activation) -> Self { Self {pos,kind:AntKind::Guard,when} }
    pub const fn spitter(pos: Point, when: Activation) -> Self { Self {pos,kind:AntKind::Spitter,when} }
    pub const fn warden(pos:Point,when:Activation)->Self { Self {pos,kind:AntKind::Warden,when} }
    pub const fn lockkeeper(pos:Point,when:Activation)->Self { Self {pos,kind:AntKind::Lockkeeper,when} }
    pub fn create(&self) -> Ant {
        let mut ant=match self.kind {
            AntKind::Worker => Ant::new(self.pos,false),
            AntKind::Guard => Ant::new(self.pos,true),
            AntKind::Spitter => Ant::spitter(self.pos),
            AntKind::Warden => Ant::warden(self.pos),
            AntKind::Lockkeeper => Ant::lockkeeper(self.pos),
        };
        if matches!(self.when,Activation::Nearby | Activation::Buried) {
            ant.patrol=true;
            ant.dormant=matches!(self.when,Activation::Nearby);
            if !ant.warden && !ant.spitter { ant.hp=if ant.guard {42} else {28}; }
        }
        ant
    }
}

#[derive(Clone, Copy)]
pub(super) enum PickupKind {
    Armor(u8), Vest(u8), Aid(u8), FirstAid(u8), Cells(u8), Cache(u8), Rivets(u8),
    RiveterAmmo(u8), Resonator(u8), Riveter(u8), Repeater(u8), ObjectiveItem,
}
impl PickupKind {
    pub fn collect(self, game: &mut Game) -> bool {
        match self {
            Self::Armor(_) if game.armor==PLAYER_HP => return false,
            Self::Aid(_) if game.hp==PLAYER_HP => return false,
            Self::Riveter(_) if game.riveter => return false,
            Self::Resonator(_) if game.owned => return false,
            Self::Armor(amount) => game.armor=game.armor.saturating_add(amount).min(PLAYER_HP),
            Self::Vest(amount) => game.armor=game.armor.max(amount),
            Self::Aid(amount)|Self::FirstAid(amount) => game.hp=game.hp.saturating_add(amount).min(PLAYER_HP),
            Self::Cells(amount)|Self::Cache(amount)|Self::Resonator(amount) => {
                game.ammo=game.ammo.saturating_add(amount);
                if matches!(self,Self::Cache(_)) { game.cache=true; }
                if matches!(self,Self::Resonator(_)) {
                    game.owned=true;
                    game.equip(Tool::Resonator);
                }
            }
            Self::Rivets(amount)|Self::RiveterAmmo(amount)|Self::Riveter(amount) => {
                game.rivets=game.rivets.saturating_add(amount);
                if !matches!(self,Self::Rivets(_)) { game.riveter=true; }
                if matches!(self,Self::Riveter(_)) { game.equip(Tool::Riveter); }
            }
            Self::Repeater(amount) => {
                game.ammo=game.ammo.saturating_add(amount);
                if !game.repeater {
                    game.repeater=true;
                    game.equip(Tool::Repeater);
                }
            }
            Self::ObjectiveItem => {
                if game.core { return false; }
                game.core=true;
                game.objective_at=Some(game.time);
                game.sound=Some(Sound::Mechanism);
            }
        }
        let color=match self {
            Self::Aid(_)|Self::FirstAid(_)=>Some(0x35a04f),
            Self::Armor(_)|Self::Vest(_)=>Some(0x3c7fce),
            _=>None,
        };
        if let Some(color)=color { game.pickup_flash=Some((color,0.28)); }
        true
    }

    pub fn sprite(self) -> (&'static [u8], usize, usize, f32) {
        use PickupKind::*;
        // Texture, atlas tile, bounds cache slot, and world draw scale.
        match self {
            Armor(_)|Vest(_) => (VEST_SPRITE,0,0,0.65),
            Aid(_)|FirstAid(_) => (MEDKIT_SPRITE,0,1,0.66),
            Cells(_) => (ant_models::AMMO,0,2,0.61),
            Cache(_) => (PICKUPS,2,3,0.66),
            ObjectiveItem => (PICKUPS,3,4,0.77),
            Rivets(_)|RiveterAmmo(_) => (ant_models::AMMO,1,5,0.61),
            Resonator(_) => (RESONATOR_STAND,0,6,0.75),
            Riveter(_) => (RIVETER_PICKUP,0,7,0.66),
            Repeater(_) => (include_bytes!("../assets/repeater-pickup.bgra"),0,8,0.88),
        }
    }
}

pub(super) struct Pickup {
    pub pos: Point, pub kind: PickupKind, pub size: f32, pub radius: f32, pub when: Activation,
}
impl Pickup {
    pub const fn new(pos: Point, kind: PickupKind, size: f32, radius: f32) -> Self {
        Self { pos, kind, size, radius, when: Activation::Always }
    }
    pub const fn after(mut self, condition: Activation) -> Self {
        self.when=condition;
        self
    }
}
