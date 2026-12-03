use super::*;
use super::enemy_ai::EnemyTactics;

const MAPS: &[MapDefinition] = &[burrow::DEFINITION, foundry::DEFINITION, roots::DEFINITION, relay::DEFINITION];

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct Chapter(usize);

impl Chapter {
    pub const BURROW: Self = Self(0);
    pub const FOUNDRY: Self = Self(1);
    pub const ROOTS: Self = Self(2);
    pub const RELAY: Self = Self(3);

    pub fn all() -> impl ExactSizeIterator<Item = Self> { (0..MAPS.len()).map(Self) }
    pub fn index(self) -> usize { self.0 }
    pub fn definition(self) -> &'static MapDefinition { &MAPS[self.0] }
    pub fn title(self) -> &'static str { self.definition().title }
    pub fn score(self) -> music::Track { self.definition().score }
    pub fn par(self) -> u32 { self.definition().par }
    pub fn layout(self) -> Map {
        let definition=self.definition();
        Map::new((definition.tiles)(), definition.geometry)
    }
    pub fn foes(self) -> usize { self.definition().spawns.len() }
    pub fn item_total(self) -> usize { self.definition().pickups.len() }
    pub fn next(self) -> Option<Self> { Self::all().nth(self.0+1) }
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
            game.ammo=old.ammo.max(self.definition().carry_min_cells);
            game.rivets=old.rivets;
            game.tool=old.tool;
            game.episode_time=old.episode_time+old.time;
        }
        game
    }
}

pub(super) struct MapDefinition {
    pub title: &'static str,
    pub save_id: &'static str,
    pub score: music::Track,
    pub par: u32,
    pub tiles: fn() -> world::Tiles,
    pub geometry: &'static Geometry,
    pub entry: Point,
    pub angle: f32,
    pub loadout: fn(&mut Game),
    pub carry_min_cells:u8,
    pub radio: Option<fn(&Game)->Option<(&'static str,&'static str)>>,
    pub spawns: &'static [Spawn],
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
pub(super) enum Activation { Always, Nearby, Objective, ExitOpen, ArmoryOpen, CacheOpen }

pub(super) struct ActivationState {
    objective: bool,
    exit: bool,
    armory: bool,
    cache: bool,
}
impl ActivationState {
    pub fn from_game(game: &Game) -> Self {
        Self { objective:game.core, exit:game.door_open(), armory:game.armory_open(), cache:game.cache_open() }
    }
    pub fn met(&self, requirement: Activation) -> bool {
        match requirement {
            Activation::Always => true,
            Activation::Nearby => false,
            Activation::Objective => self.objective,
            Activation::ExitOpen => self.exit,
            Activation::ArmoryOpen => self.armory,
            Activation::CacheOpen => self.cache,
        }
    }
}
impl Activation {
    pub fn met(self, game: &Game) -> bool { ActivationState::from_game(game).met(self) }
}

#[derive(Clone, Copy)]
enum AntKind { Worker, Guard, Spitter, Warden }

pub(super) struct Spawn { pos: Point, kind: AntKind, pub when: Activation }
impl Spawn {
    pub const fn worker(pos: Point, when: Activation) -> Self { Self {pos,kind:AntKind::Worker,when} }
    pub const fn guard(pos: Point, when: Activation) -> Self { Self {pos,kind:AntKind::Guard,when} }
    pub const fn spitter(pos: Point, when: Activation) -> Self { Self {pos,kind:AntKind::Spitter,when} }
    pub const fn warden(pos:Point,when:Activation)->Self { Self {pos,kind:AntKind::Warden,when} }
    pub fn create(&self) -> Ant {
        let mut ant=match self.kind {
            AntKind::Worker => Ant::new(self.pos,false),
            AntKind::Guard => Ant::new(self.pos,true),
            AntKind::Spitter => Ant::spitter(self.pos),
            AntKind::Warden => Ant::warden(self.pos),
        };
        if matches!(self.when,Activation::Nearby) {
            ant.patrol=true;
            if !ant.warden && !ant.spitter { ant.hp=if ant.guard {42} else {28}; }
        }
        ant
    }
}

#[derive(Clone, Copy)]
pub(super) enum PickupKind {
    Armor(u8), Vest(u8), Aid(u8), FirstAid(u8), Cells(u8), Cache(u8), Rivets(u8),
    RiveterAmmo(u8), Resonator(u8), Riveter(u8), ObjectiveItem,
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
