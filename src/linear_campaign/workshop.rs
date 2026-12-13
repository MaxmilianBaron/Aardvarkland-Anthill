use super::{center, itineraries::Room, Builder, Cell, Chapter, Game, Hit, Point, Sound, Tool};

mod task;
pub(crate) use task::Task;

pub const REACH: f32 = 4.25;
pub(super) const FIRST_BATCH: u8 = 6;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Station {
    Vise,
    Press,
}

impl Station {
    pub const ALL: [Self; 2] = [Self::Vise, Self::Press];
    fn duration(self) -> f32 {
        match self {
            Self::Vise => 1.15,
            Self::Press => 0.85,
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) struct Bench(pub(super) super::Facade);

impl Bench {
    pub(super) fn install(b: &mut Builder, room: Room, floor: f32) -> Self {
        use super::itineraries::SetPiece::*;
        let (l, t, r, bt) = room.bounds();
        let (x, y) = room.center;
        // Put the recess on the uninterrupted side of each hall, clear of the main aisle.
        let (wall, face) = match room.set_piece {
            AmberWorkbench => ((r + 2, y), (1, 0)),
            RootWorkshop | SurveyWorkshop => ((x, bt + 2), (0, 1)),
            RelayWorkshop => ((x, t - 2), (0, -1)),
            VaultWorkshop => ((l - 2, y), (-1, 0)),
            _ => unreachable!(),
        };
        let bay = Self(super::Facade {
            wall,
            face,
            kind: super::Feature::Workshop,
            width: 4,
        });
        for u in -3..=2 {
            for depth in 0..=5 {
                let (x, y) = bay.0.tile(u, depth);
                let cell = (x, y, x, y);
                let post = u == -3 || u == 2;
                if depth == 0 || (post && depth < 3) {
                    assert!(
                        depth > 1 || matches!(b.tiles[y][x], b'#' | b'I'),
                        "Workshop over the aisle in {}",
                        room.name
                    );
                    b.tiles[y][x] = match (room.set_piece, post, depth) {
                        (_, false, _) => b'M',
                        (AmberWorkbench, _, 1) => b'I',
                        (AmberWorkbench, ..) => super::JAMB,
                        (_, _, 2) => super::PIER,
                        (RootWorkshop | VaultWorkshop | RelayWorkshop, _, 1) => b'J',
                        (SurveyWorkshop, _, 1) => b'#',
                        _ => super::JAMB,
                    };
                } else {
                    // Keep the hall's own stairs and floor pitch right up to the recess.
                    // A standing strip at depth 2 stays flush with the threshold.
                    let roof = match (room.set_piece, depth) {
                        (_, 1) => 1.94,
                        (RootWorkshop, 2 | 3) => 2.08,
                        (SurveyWorkshop, 2) => 2.50,
                        (SurveyWorkshop, _) => 3.70,
                        (RelayWorkshop, _) if (-1..=0).contains(&u) => 2.75,
                        (RelayWorkshop, _) => 2.05,
                        (VaultWorkshop, 2 | 4) => 1.88,
                        (VaultWorkshop, _) => 2.80,
                        (_, 2) => 1.94,
                        (_, 3) => 2.12,
                        _ => 2.42,
                    };
                    let new_floor = b.tiles[y][x] != b'.';
                    b.room(cell, floor + roof);
                    if new_floor || depth <= 2 {
                        b.geometry
                            .set_floor(cell, if depth == 1 { floor + 0.50 } else { floor });
                    }
                }
            }
        }
        bay
    }

    pub fn cabinet(self) -> super::Facade {
        super::Facade {
            wall: self.0.tile(0, 1),
            ..self.0
        }
    }

    pub(super) fn delivery(self) -> Cell {
        self.0.tile(-1, 5)
    }
    pub(crate) fn panel(self, station: Station) -> Cell {
        self.0
            .tile(if station == Station::Vise { -1 } else { 1 }, 0)
    }
    pub(crate) fn approach(self, station: Station) -> Point {
        center(
            self.0
                .tile(if station == Station::Vise { -1 } else { 1 }, 3),
        )
    }
    pub(crate) fn angle(self) -> f32 {
        (self.0.face.1 as f32).atan2(self.0.face.0 as f32)
    }
}

pub(crate) fn facing(game: &Game, hit: Hit) -> Option<Station> {
    if super::reference_fixtures() || hit.distance > REACH {
        return None;
    }
    let bench = super::mission(game.chapter).workshop?;
    let u = bench
        .0
        .coordinate(hit, game.angle.cos(), game.angle.sin())?;
    // At the midpoint, open the next unfinished operation.
    let ready = game.map_progress.workshop.completed(Station::Vise);
    let divide = if ready { 0.40 } else { 0.60 };
    Some(if u < divide {
        Station::Vise
    } else {
        Station::Press
    })
}

// Each sheet has a 328-row tool wall, then the front edge and cabinet.
pub(crate) const TOP: f32 = 328.0 / 512.0;

pub(crate) fn texture(chapter: Chapter, u: f32, v: f32) -> u32 {
    let pixels: &[u8; 1024 * 512 * 3] = match chapter {
        Chapter::Burrow => include_bytes!("../../assets/lampmakers-bench.rgb"),
        Chapter::Roots => include_bytes!("../../assets/barkwrights-bench.rgb"),
        Chapter::Survey => include_bytes!("../../assets/survey-bench.rgb"),
        Chapter::Relay => include_bytes!("../../assets/optics-bench.rgb"),
        Chapter::Vault => include_bytes!("../../assets/hydraulic-bench.rgb"),
        _ => unreachable!("No workbench in this chapter"),
    };
    let col = ((u * 1024.0) as usize).min(1023);
    let row = ((v * 512.0) as usize).min(511);
    let i = (row * 1024 + col) * 3;
    u32::from_be_bytes([0, pixels[i], pixels[i + 1], pixels[i + 2]])
}

// The work surface is a horizontal plane, independent of the vertical cabinet.
pub(crate) fn worktop(chapter: Chapter, u: f32, depth: f32) -> u32 {
    const WIDTH: usize = 768;
    const ROWS: usize = WIDTH / 4;
    const PIXELS: &[u8; WIDTH * ROWS * 4 * 3] = include_bytes!("../../assets/workshop-tops.rgb");
    let surface = match chapter {
        Chapter::Burrow | Chapter::Roots => 0,
        Chapter::Survey => 1,
        Chapter::Relay => 2,
        Chapter::Vault => 3,
        _ => unreachable!("No workbench in this chapter"),
    };
    let x = ((u * WIDTH as f32) as usize).min(WIDTH - 1);
    let y = ((depth * ROWS as f32) as usize).min(ROWS - 1);
    let i = ((surface * ROWS + y) * WIDTH + x) * 3;
    u32::from_be_bytes([0, PIXELS[i], PIXELS[i + 1], PIXELS[i + 2]])
}

#[derive(Clone, Copy, Default, PartialEq)]
enum Stage {
    #[default]
    AwaitingStock,
    Stocked,
    Working(Station),
    Assembled,
    Complete,
}

#[derive(Clone, Copy, Default)]
pub(crate) struct Progress {
    stage: Stage,
    since: f32,
    pub selected: Option<Station>,
    pub task: Option<Task>,
    wheel: super::Selector,
}

impl Progress {
    fn enter(&mut self, stage: Stage, now: f32) {
        self.stage = stage;
        self.since = now;
    }

    pub(crate) fn unpack(&mut self, now: f32) -> bool {
        if self.stage != Stage::AwaitingStock {
            return false;
        }
        self.enter(Stage::Stocked, now);
        true
    }

    pub(crate) fn completed(self, station: Station) -> bool {
        self.stage == Stage::Complete
            || (station == Station::Vise
                && matches!(
                    self.stage,
                    Stage::Assembled | Stage::Working(Station::Press)
                ))
    }

    pub(crate) fn fraction(self, now: f32) -> Option<f32> {
        let Stage::Working(station) = self.stage else {
            return None;
        };
        Some(((now - self.since) / station.duration()).clamp(0.0, 1.0))
    }

    pub fn settled(self, now: f32) -> bool {
        now - self.since >= 1.25
    }
    pub fn stocked(self) -> bool {
        self.stage != Stage::AwaitingStock
    }
    pub fn working(self) -> bool {
        matches!(self.stage, Stage::Working(_))
    }
    pub fn close(&mut self) {
        self.selected = None;
        self.task = None;
        self.wheel = super::Selector::default();
    }
    pub fn choose(&mut self, axis: f32, mouse: f32) {
        if self.working() {
            return;
        }
        let step = self.wheel.poll(axis, mouse);
        if let Some(task) = &mut self.task {
            task.move_pair(step);
            return;
        }
        match step {
            -1 => self.selected = Some(Station::Vise),
            1 => self.selected = Some(Station::Press),
            _ => {}
        }
    }

    pub fn prompt(
        self,
        station: Option<Station>,
        now: f32,
        chapter: Chapter,
    ) -> Option<(&'static str, &'static str)> {
        let recipe = Recipe::for_chapter(chapter)?;
        if self.stage == Stage::Complete && (station.is_some() || now - self.since < 3.0) {
            return Some((recipe.title, recipe.benefit));
        }
        if station.is_some() {
            return Some((recipe.title, "SPACE - VIEW WORK ORDER"));
        }
        if self.stage == Stage::Stocked && now - self.since < 3.0 {
            return Some((recipe.stock, recipe.destination));
        }
        None
    }
}

pub struct Recipe {
    pub room: &'static str,
    pub stations: [&'static str; 2],
    pub title: &'static str,
    pub stock: &'static str,
    pub destination: &'static str,
    pub missing: &'static str,
    pub steps: [&'static str; 2],
    pub benefit: &'static str,
    pub item: crate::maps::PickupKind,
}
impl Recipe {
    pub fn for_chapter(ch: Chapter) -> Option<Self> {
        use crate::maps::PickupKind::*;
        Some(match ch {
            Chapter::Burrow => Self {
                room: "Amber Workshop",
                stations: ["VISE", "PRESS"],
                title: "RIVETER",
                stock: "FRAME + BLANK STRIP",
                destination: "TAKE THE KIT TO THE AMBER WORKSHOP",
                missing: "TAKE THE KIT FROM THE DELIVERY CRATE",
                steps: ["FIT THE FRAME", "STAMP SIX RIVETS"],
                benefit: "RIVETER + 6 RIVETS",
                item: Riveter(0),
            },
            Chapter::Roots => Self {
                room: "Barkwrights",
                stations: ["CRADLE", "WINDER"],
                title: "REPEATER",
                stock: "FRAME + AMBER COIL",
                destination: "FIND THE BARKWRIGHTS' WORKSHOP",
                missing: "TAKE THE KIT FROM THE DELIVERY CRATE",
                steps: ["SEAT THE FRAME", "TUNE THE COIL"],
                benefit: "REPEATER + 24 CELLS",
                item: Repeater(0),
            },
            Chapter::Survey => Self {
                room: "Observatory",
                stations: ["ORRERY", "FORKS"],
                title: "REPEATER FOCUS COIL",
                stock: "THREE BEARINGS",
                destination: "FOLLOW THE SIGNAL TO THE WORKSHOP",
                missing: "LOG ALL THREE SURVEY BEARINGS",
                steps: ["MATCH BEARINGS", "SEAT FOCUS COIL"],
                benefit: "DAMAGE PER CELL  13 TO 17",
                item: Repeater(0),
            },
            Chapter::Relay => Self {
                room: "Optics Lab",
                stations: ["LENS", "PRISM"],
                title: "RESONATOR LENS",
                stock: "CARRIER SIGNAL",
                destination: "TAKE THE SIGNAL TO THE OPTICS BENCH",
                missing: "TUNE THE TRANSMITTER IN CARRIER HALL",
                steps: ["ALIGN THE LENS", "SEAT THE LENS"],
                benefit: "PULSE RANGE  11 TO 16 TILES",
                item: Resonator(0),
            },
            Chapter::Vault => Self {
                room: "Hydraulics",
                stations: ["GAUGE", "RAM"],
                title: "RIVETER GUIDE",
                stock: "4 LITRES METERED",
                destination: "HYDRAULIC PRESS ONLINE",
                missing: "METER FOUR LITRES AT THE PUMP",
                steps: ["CENTER THE GUIDE", "FIT THE GUIDE"],
                benefit: "35% TIGHTER SPREAD",
                item: Riveter(0),
            },
            _ => return None,
        })
    }
}

impl Game {
    pub(crate) fn free_rivet_space(&self) -> u8 {
        self.loadout
            .rivets_capacity()
            .saturating_sub(self.loadout.rivets)
    }

    pub(crate) fn missing_upgrade_tool(&self) -> Option<&'static str> {
        match self.chapter {
            Chapter::Vault if !self.owns_tool(Tool::Riveter) => Some("RIVETER FROM AMBER RUN REQUIRED"),
            Chapter::Relay if !self.owns_tool(Tool::Resonator) => Some("RESONATOR REQUIRED"),
            Chapter::Survey if !self.owns_tool(Tool::Repeater) => Some("REPEATER FROM ROOTS REQUIRED"),
            _ => None,
        }
    }

    pub fn workshop_blocker(&self, station: Station) -> Option<&'static str> {
        let p = self.map_progress.workshop;
        if !p.stocked() {
            return Some(Recipe::for_chapter(self.chapter)?.missing);
        }
        if let Some(reason) = self.missing_upgrade_tool() {
            return Some(reason);
        }
        if p.working() {
            return Some("WORKING");
        }
        if p.completed(station) {
            return Some("STEP COMPLETE");
        }
        if station == Station::Press {
            if !p.completed(Station::Vise) {
                return Some("FINISH STEP 01 FIRST");
            }
            if self.chapter == Chapter::Burrow && self.free_rivet_space() < FIRST_BATCH {
                return Some("MAKE ROOM FOR SIX RIVETS");
            }
        }
        None
    }

    pub fn workshop_input(&mut self, aimed: Station) {
        let Some(station) = self.map_progress.workshop.selected else {
            self.map_progress.workshop.selected = Some(aimed);
            self.sound = Some(Sound::Click);
            return;
        };
        if self.map_progress.workshop.completed(Station::Press) {
            self.map_progress.workshop.close();
        } else if self.workshop_blocker(station).is_none() {
            let p = &mut self.map_progress.workshop;
            if station == Station::Press {
                if let Some(task) = &mut p.task {
                    if !task.confirm(self.time) {
                        self.sound = Some(match *task {
                            Task::Wind { contacts, .. } => {
                                Sound::SurveyTone((contacts.count_ones() / 2) as u8)
                            }
                            Task::Stamp { retry_at, .. } if retry_at > self.time => Sound::Click,
                            Task::Stamp { .. } => Sound::Mechanism,
                        });
                        return;
                    }
                    p.task = None;
                } else if let Some(task) = Task::start(self.chapter, self.time) {
                    p.task = Some(task);
                    self.sound = Some(Sound::Click);
                    return;
                }
            }
            p.enter(Stage::Working(station), self.time);
            self.sound = Some(Sound::Mechanism);
        } else {
            self.sound = Some(Sound::Click);
        }
    }

    pub(crate) fn finish_workshop_job(&mut self) {
        let Stage::Working(station) = self.map_progress.workshop.stage else {
            return;
        };
        if self.time - self.map_progress.workshop.since < station.duration() {
            return;
        }
        if self.chapter == Chapter::Burrow
            && station == Station::Press
            && self.free_rivet_space() < FIRST_BATCH
        {
            self.map_progress
                .workshop
                .enter(Stage::Assembled, self.time);
            return;
        }
        let progress = &mut self.map_progress.workshop;
        match station {
            Station::Vise => {
                progress.enter(Stage::Assembled, self.time);
                if progress.selected.is_some() {
                    progress.selected = Some(Station::Press);
                }
                if self.chapter == Chapter::Burrow {
                    self.loadout.grant(Tool::Riveter);
                }
            }
            Station::Press => {
                progress.enter(Stage::Complete, self.time);
                if self.chapter == Chapter::Vault {
                    self.loadout.guided_riveter = true;
                    self.equip(Tool::Riveter);
                } else if self.chapter == Chapter::Relay {
                    self.loadout.focused_resonator = true;
                    self.equip(Tool::Resonator);
                } else if self.chapter == Chapter::Survey {
                    self.loadout.tuned_repeater = true;
                    self.equip(Tool::Repeater);
                } else if self.chapter == Chapter::Roots {
                    self.loadout.grant(Tool::Repeater);
                    self.loadout.add_cells(24);
                    self.equip(Tool::Repeater);
                } else {
                    self.loadout.add_rivets(FIRST_BATCH);
                    self.equip(Tool::Riveter);
                }
            }
        }
        self.sound = Some(Sound::RivetRack);
    }
}

pub(super) fn try_station(
    game: &mut Game,
    map: &crate::world::Map,
    bench: Bench,
    station: Station,
    interact: bool,
) {
    use crate::simulation::{InputFrame, STEP};
    game.pos = bench.approach(station);
    game.angle = bench.angle();
    if interact {
        let use_key = || InputFrame {
            interact: true,
            ..Default::default()
        };
        game.step_player(map, use_key());
        game.step_player(map, InputFrame::default());
        game.step_player(map, use_key());
        // Use the ordinary controls for the two interactive orders. This intentionally
        // does not query the success window or the current polarity.
        match game.map_progress.workshop.task {
            Some(Task::Stamp { .. }) => {
                for delay in [0.58, 1.10, 0.80] {
                    for _ in 1..(delay / STEP).round() as usize {
                        game.step_player(map, InputFrame::default());
                    }
                    game.step_player(map, use_key());
                }
            }
            Some(Task::Wind { .. }) => {
                for i in 0..5 {
                    if i != 0 {
                        game.step_player(
                            map,
                            InputFrame {
                                strafe: 1.0,
                                ..Default::default()
                            },
                        );
                    }
                    game.step_player(map, InputFrame::default());
                    if i != 2 {
                        game.step_player(map, use_key());
                    }
                }
            }
            None => (),
        }
    }
    for _ in 0..(2.0 / STEP) as usize {
        game.step_player(map, InputFrame::default());
    }
    game.step_player(
        map,
        InputFrame {
            forward: -1.0,
            ..Default::default()
        },
    );
}

pub(crate) fn check() -> Result<(), String> {
    use crate::simulation::InputFrame;
    let chapter = Chapter::Burrow;
    let base = chapter.layout();
    let mut game = chapter.begin(None);
    let bench = super::mission(chapter)
        .workshop
        .ok_or("Missing workbench")?;
    if game.loadout.owned_tools().count() != 1
        || game.loadout.tool != Tool::Tongue
        || game.loadout.ammo != 0
        || game.loadout.rivets != 0
    {
        return Err("Amber Run must start with the tongue and empty pockets".into());
    }
    let use_station =
        |g: &mut Game, station, interact| try_station(g, &base, bench, station, interact);
    use_station(&mut game, Station::Vise, true);
    if game.owns_tool(Tool::Riveter) {
        return Err("Empty vise granted a weapon".into());
    }
    game.pos = center(bench.delivery());
    game.step_player(&base, InputFrame::default());
    // Browsing the order while still holding forward must not start a batch.
    let mut visitor = game.clone();
    visitor.pos = bench.approach(Station::Vise);
    visitor.angle = bench.angle();
    let pos = visitor.pos;
    visitor.step_player(
        &base,
        InputFrame {
            interact: true,
            ..Default::default()
        },
    );
    for _ in 0..120 {
        visitor.step_player(
            &base,
            InputFrame {
                forward: 1.0,
                ..Default::default()
            },
        );
    }
    visitor.step_player(
        &base,
        InputFrame {
            strafe: 1.0,
            ..Default::default()
        },
    );
    if visitor.map_progress.workshop.selected != Some(Station::Press)
        || crate::distance(visitor.pos, pos) > 0.01
        || visitor.owns_tool(Tool::Riveter)
    {
        return Err("Opening an order moved the player or started assembly".into());
    }
    visitor.step_player(
        &base,
        InputFrame {
            forward: -1.0,
            ..Default::default()
        },
    );
    if visitor.map_progress.workshop.selected.is_some() || !visitor.map_progress.workshop.stocked()
    {
        return Err("Leaving the workbench consumed its stock".into());
    }
    use_station(&mut game, Station::Press, true);
    use_station(&mut game, Station::Vise, false);
    if game.owns_tool(Tool::Riveter) || game.loadout.rivets != 0 {
        return Err("Walking up or pressing out of order granted stock".into());
    }
    use_station(&mut game, Station::Vise, true);
    if !game.owns_tool(Tool::Riveter) || game.loadout.rivets != 0 {
        return Err("The vise must grant exactly one empty Riveter".into());
    }
    game.loadout.rivets = game.loadout.rivets_capacity() - 1;
    use_station(&mut game, Station::Press, true);
    if game.map_progress.workshop.completed(Station::Press) {
        return Err("The press consumed stock with insufficient space for its batch".into());
    }
    game.loadout.rivets = 0;
    for _ in 0..3 {
        game.step_player(
            &base,
            InputFrame {
                interact: true,
                ..Default::default()
            },
        );
        game.step_player(&base, InputFrame::default());
    }
    if !matches!(
        game.map_progress.workshop.task,
        Some(Task::Stamp { pairs: 0, .. })
    ) {
        return Err("An early stroke produced a rivet pair".into());
    }
    game.step_player(
        &base,
        InputFrame {
            forward: -1.0,
            ..Default::default()
        },
    );
    let p = game.map_progress.workshop;
    if p.task.is_some()
        || !p.completed(Station::Vise)
        || p.completed(Station::Press)
        || game.loadout.rivets != 0
    {
        return Err("Leaving the press changed the work order".into());
    }
    use_station(&mut game, Station::Press, true);
    if game.loadout.rivets != FIRST_BATCH || game.loadout.tool != Tool::Riveter {
        return Err("Press did not issue and equip the first batch".into());
    }
    game.loadout.rivets -= 1;
    use_station(&mut game, Station::Press, true);
    if game.loadout.rivets != FIRST_BATCH - 1 {
        return Err("Press duplicated a spent strip".into());
    }
    println!(
        "Workshop verified through player input: tongue, kit, empty assembled Riveter, six rivets once."
    );
    Ok(())
}

pub(crate) fn check_roots() -> Result<(), String> {
    use crate::{
        map_progress::OPEN_TIME,
        maps::{MissionItem, PickupKind},
        simulation::{InputFrame, STEP},
        world,
    };
    let chapter = Chapter::Roots;
    let mission = super::mission(chapter);
    let base = chapter.layout();
    let bench = mission.workshop.ok_or("Missing barkwrights' bench")?;
    let mut game = chapter.begin(None);
    if game.owns_tool(Tool::Repeater)
        || mission
            .definition
            .pickups
            .iter()
            .any(|p| matches!(p.kind, PickupKind::Repeater(_)))
    {
        return Err("The workshop must issue the first Repeater".into());
    }
    game.loadout.rivets = game.loadout.rivets_capacity();
    try_station(&mut game, &base, bench, Station::Vise, true);
    game.pos = center(bench.delivery());
    game.step_player(&base, InputFrame::default());
    try_station(&mut game, &base, bench, Station::Press, true);
    if game.map_progress.workshop.completed(Station::Vise) || game.owns_tool(Tool::Repeater) {
        return Err("The coil press accepted an unseated frame".into());
    }
    try_station(&mut game, &base, bench, Station::Vise, true);
    if game.owns_tool(Tool::Repeater) {
        return Err("Unfinished Repeater issued".into());
    }
    let before = game.loadout.ammo;
    try_station(&mut game, &base, bench, Station::Press, true);
    if !game.owns_tool(Tool::Repeater)
        || game.loadout.tool != Tool::Repeater
        || game.loadout.ammo != before + 24
    {
        return Err("Missing Repeater or cells after tuning the coil".into());
    }
    game.loadout.ammo -= 1;
    let ammo = game.loadout.ammo;
    try_station(&mut game, &base, bench, Station::Press, true);
    if game.loadout.ammo != ammo {
        return Err("Completed work order duplicated cells".into());
    }

    let (x, y) = mission.seed_gate.ok_or("Missing root passage")?;
    let near = center((x - 2, y));
    let far = center((x + 2, y));
    let closed = game.level(&base);
    let detour = crate::route(&closed, near, far, false).len();
    if detour < 20 || !world::solid(&closed, x as i32, y as i32, false) {
        return Err("The seed passage was already open, or the dry channel is missing".into());
    }
    game.pos = mission
        .definition
        .pickups
        .iter()
        .find(|p| matches!(p.kind, PickupKind::ObjectiveItem(MissionItem::RootSeed)))
        .ok_or("Missing seed")?
        .pos;
    game.step_player(&base, InputFrame::default());
    game.step_player(&base, InputFrame::default());
    if !game.core || !world::solid(&game.level(&base), x as i32, y as i32, true) {
        return Err("Root passage did not wait for its opening animation".into());
    }
    for _ in 0..=(OPEN_TIME / STEP).ceil() as usize {
        game.step_player(&base, InputFrame::default());
    }
    let direct = crate::route(&game.level(&base), near, far, true).len();
    if direct != 4 {
        return Err("The open passage did not shorten the walk".into());
    }

    game.map_progress.sector_gates = [OPEN_TIME; 3];
    game.map_progress.door = OPEN_TIME;
    game.pos = mission.plan.exit.stand;
    game.angle = 0.0;
    game.step_player(&base, InputFrame::default());
    if game.finished || game.secrets() != 0 {
        return Err("The terminal must wait for interaction".into());
    }
    game.step_player(
        &base,
        InputFrame {
            interact: true,
            ..InputFrame::default()
        },
    );
    if !game.finished
        || game.map_progress.secret_exit
        || game.next_chapter() != Some(Chapter::Survey)
        || Chapter::Survey.next() != Some(Chapter::Relay)
    {
        return Err("Normal Roots exit must lead to Survey without opening any secret".into());
    }
    println!("Barkwrights' work order, single issue and normal Survey exit verified. Seed crossing: {detour} steps closed, {direct} open.");
    Ok(())
}
