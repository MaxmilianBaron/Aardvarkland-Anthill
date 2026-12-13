use super::*;
use std::sync::OnceLock;
mod chambers;
mod itineraries;
pub(crate) use itineraries::{QUENCH_SUMP, RELAY_GALLERY, SOUNDING_CHAMBER, FLOODWAY, REGENT_BASIN, PUMP_CENTERS, ROOT_TRAIL_END, ROOT_TRAIL_START};
mod furnishings;
pub(crate) mod floodway;
mod passages;
mod architecture;
pub(super) use architecture::{vista, PIER, JAMB, pier_texture, district};

pub(crate) fn instrument(index:usize,u:f32,v:f32)->u32 {
    const PIXELS:&[u8;320*320*3*4]=include_bytes!("../assets/burrow-instruments.rgb");
    let x=((u*320.) as usize).min(319);
    let y=((v*320.) as usize).min(319);
    let i=((index*320+y)*320+x)*3;
    u32::from_be_bytes([0,PIXELS[i],PIXELS[i+1],PIXELS[i+2]])
}
pub(crate) mod workshop;
pub(crate) mod survey;
pub(crate) mod pumps;
pub(crate) mod transmitter;
pub(crate) mod vest_foundry;

// A tap or a short mouse sweep moves one detent. Holding a key cannot skip over choices.
#[derive(Clone,Copy,Debug,Default,PartialEq)]
pub(crate) struct Selector {
    movement:f32,
    held:bool,
}
impl Selector {
    fn poll(&mut self,axis:f32,mouse:f32)->i32 {
        self.movement+=mouse;
        let key=axis.abs()>0.4;
        let step=if key && !self.held {axis.signum()} else if self.movement.abs()>=0.18 {self.movement.signum()} else {0.0};
        if step!=0.0 {self.movement=0.0;}
        self.held=key;
        step as i32
    }
}

// The retired layouts still exercise coordinate-specific engine fixtures.
static REFERENCE_FIXTURES: OnceLock<()> = OnceLock::new();

pub(super) fn reference_fixtures() -> bool {
    cfg!(test) || REFERENCE_FIXTURES.get().is_some()
}

pub(super) fn use_reference_fixtures() {
    REFERENCE_FIXTURES.set(()).expect("Select fixtures before building maps");
}

pub(super) const INSTRUMENT_REACH:f32=2.6;
pub(super) const COMPLETE_ORDER: [Chapter; Chapter::COUNT] = [
    Chapter::BURROW,
    Chapter::FOUNDRY,
    Chapter::ROOTS,
    Chapter::SURVEY,
    Chapter::RELAY,
    Chapter::VAULT,
    Chapter::SPILLWAY,
];

type Cell = (usize, usize);
type Area = (usize, usize, usize, usize);

#[derive(Clone, Copy)]
pub(super) enum Feature {
    Origin,
    Kiln,
    Breach,
    Workshop,
    Vista,
}

#[derive(Clone, Copy)]
pub(super) struct Facade {
    pub kind: Feature,
    pub wall: Cell,
    pub face: (isize,isize),
    pub width: usize,
}

impl Facade {
    // All coordinates are in the player's frame: across runs left to right, depth into the room.
    pub fn tile(self,across:isize,depth:isize)->Cell {
        let (dx,dy)=self.face;
        (self.wall.0.wrapping_add_signed(-depth*dx-across*dy),
         self.wall.1.wrapping_add_signed(-depth*dy+across*dx))
    }
    pub fn coordinate(self,hit:Hit,rx:f32,ry:f32) -> Option<f32> {
        let (dx,dy)=self.face;
        if hit.side != (dx != 0) || rx*dx as f32 + ry*dy as f32 <= 0.0 {return None;}
        let (x,y) = (hit.x - self.wall.0 as i32,hit.y - self.wall.1 as i32);
        if x*dx as i32+y*dy as i32 != 0 {return None;}
        let u = y*dx as i32-x*dy as i32+(self.width/2) as i32;
        if !(0..self.width as i32).contains(&u) {return None;}
        // At a tile seam the DDA can enter the previous cell while the hit
        // rounds to its far edge. Keep that edge at 1 instead of wrapping to 0.
        let along_cell = if hit.side {hit.y} else {hit.x};
        let within=(hit.along-along_cell as f32).clamp(0.0,1.0);
        let fraction = if dx-dy>0 {within} else {1.0-within};
        Some((u as f32+fraction)/self.width as f32)
    }
}

pub(super) struct Mission {
    map: Map,
    pub definition: MapDefinition,
    pub plan: sectors::Plan,
    pub transmitter_panel: Option<Cell>,
    pub inscription: Point,
    pub seed_gate: Option<Cell>,
    pub markers: [Cell; 3],
    pub receiver_stands: Vec<Cell>,
    pub facades: Vec<Facade>,
    pub workshop: Option<workshop::Bench>,
    pub drawbridge: Option<(Cell, usize)>,
    pub reliefs: Vec<ancient_burrow::ReliefPanel>,
}

pub(super) fn mission(chapter: Chapter) -> &'static Mission {
    static MAPS: [OnceLock<Mission>; Chapter::COUNT] = [const { OnceLock::new() }; Chapter::COUNT];
    MAPS[chapter.index()].get_or_init(|| build(chapter))
}

pub(super) fn layout(chapter: Chapter) -> Map {
    mission(chapter).map
}
pub(super) fn extent(chapter: Chapter) -> (usize, usize) {
    mission(chapter).definition.map_extent
}

pub(super) fn markers() -> &'static [Cell; 3] {
    if reference_fixtures() {
        &lost_survey::MARKERS
    } else {
        &mission(Chapter::SURVEY).markers
    }
}

pub(super) fn regent(game: &Game) -> &Ant {
    game.ants.iter().find(|ant| ant.is_regent()).expect("Spillway has a Regent")
}

fn center((x, y): Cell) -> Point {
    point(x as f32 + 0.5, y as f32 + 0.5)
}

struct Builder {
    tiles: world::Tiles,
    geometry: Box<Geometry>,
    spawns: Vec<Spawn>,
    pickups: Vec<Pickup>,
    waves: Vec<Wave>,
    secrets: Vec<Secret>,
    landmarks: Vec<Landmark>,
}

impl Builder {
    fn room(&mut self, bounds: Area, roof: f32) {
        let (left, top, right, bottom) = bounds;
        for row in &mut self.tiles[top..=bottom] {
            row[left..=right].fill(b'.');
        }
        self.geometry.set_ceiling(bounds, roof);
    }

    fn stock(&mut self, at: Cell, kind: PickupKind) {
        self.pickups.push(Pickup::new(center(at), kind, 0.59, 0.58));
    }

    fn encounter(&mut self, pos: Point, style: usize, buried: bool) {
        let activation = if buried { Activation::Buried } else { Activation::Nearby };
        let spawn = match style % 5 {
            0 | 3 => Spawn::spitter(pos, activation),
            1 | 4 => Spawn::worker(pos, activation),
            _ => Spawn::guard(pos, activation),
        };
        self.spawns.push(spawn);
    }

    fn boss(&mut self, pos: Point, regent: bool) {
        let spawn = if regent {
            Spawn::lockkeeper(pos, Activation::Nearby)
        } else {
            Spawn::warden(pos, Activation::Nearby)
        };
        self.spawns.push(spawn);
    }

    fn wave(&mut self, stand: Cell, requires: Activation) {
        self.waves.push(Wave { stand: center(stand), vents: &[], count: 6, requires });
    }
}

fn build(chapter: Chapter) -> Mission {
    use itineraries::SetPiece;
    use PickupKind::*;
    let old = chapter.reference_definition();
    let design = itineraries::itinerary(chapter);
    let rooms = design.rooms;
    let heights = passages::elevations(chapter);
    let zone = |i| design.boundaries.iter().filter(|&&boundary| i > boundary).count();
    let mut b = Builder {
        tiles: [[b'#'; W]; H],
        geometry: Geometry::boxed_flat(),
        spawns: Vec::new(),
        pickups: Vec::new(),
        waves: Vec::new(),
        secrets: Vec::new(),
        landmarks: Vec::new(),
    };
    let mut arrivals=vec![(0,rooms[0].center.1);rooms.len()];
    let mut crossings = Vec::new();
    let mut seed_gate = None;
    for i in 0..rooms.len() - 1 {
        let gate = design.boundaries.iter().position(|&n| n == i);
        if let Some(crossing) =
            passages::connect(&mut b, chapter, rooms, i, (heights[zone(i)], heights[zone(i + 1)]), gate,&mut arrivals[i+1])
        {
            crossings.push(crossing);
        }
    }
    if let Some(i) = rooms.iter().position(|r| r.set_piece == SetPiece::SeedVault) {
        seed_gate = Some(passages::seed_cut(&mut b, rooms[i], rooms[i + 1], heights[zone(i)]));
    }
    let mut facades = Vec::new();
    let mut workshop = None;
    for (i, &room) in rooms.iter().enumerate() {
        passages::carve_room(&mut b, room, heights[zone(i)]);
        b.landmarks.push(Landmark { tile: (room.center.0 as i32, room.center.1 as i32), label: room.name });
    }
    let (first_x, first_y) = rooms[0].center;
    let lip = first_x - rooms[0].radius.0;
    let start_x = if chapter == Chapter::Burrow { 3 } else { lip - 10 };
    let entry = center((start_x, first_y));
    b.room((start_x - 2, first_y - 1, lip + 2, first_y + 1), 1.62);
    if chapter == Chapter::Burrow {
        burrow::hearth::carve(&mut b.tiles);
        b.geometry.set_ceiling(burrow::hearth::ROOM, burrow::hearth::CEILING);
        b.secrets.push(burrow::hearth::SECRET);
        b.landmarks.push(Landmark { tile: burrow::hearth::LANDMARK, label: burrow::hearth::NAME });
    }
    for (i, &room) in rooms.iter().enumerate() {
        furnishings::furnish(&mut b, room, chapter, heights[zone(i)], &mut facades);
        if room.set_piece.has_bench() {
            let bench = workshop::Bench::install(&mut b, room, heights[zone(i)]);
            facades.push(bench.0);
            workshop = Some(bench);
        }
    }
    let final_room = *rooms.last().unwrap();
    let exit = furnishings::outlet(&mut b, final_room, chapter, heights[3], &mut facades);
    let inscription = center(rooms.iter().find(|room| matches!(room.set_piece, itineraries::SetPiece::Overlook(..)))
        .expect("A chapter needs a lookout for its field note").center);
    let mut drawbridge = None;
    let wave_count = match chapter {
        Chapter::Vault | Chapter::Spillway => 3,
        Chapter::Burrow => 0,
        _ => 1,
    };
    let original_foes = old.spawns.len() + old.waves.iter().map(|w| w.count).sum::<usize>();
    let bosses = usize::from(matches!(chapter, Chapter::Relay | Chapter::Spillway));
    let patrols = original_foes - bosses - 6 * wave_count;
    let beats: Vec<_> =
        rooms.iter().enumerate().map(|(i, _)| chambers::pressure(chapter, zone(i), i)).collect();
    let mass = beats.iter().sum::<usize>();
    let mut spent = 0;
    let mut first_store = None;
    let mut markers = [(0, 0); 3];
    let mut receiver_stands = Vec::new();
    let mut transmitter_panel = None;
    for (i, &room) in rooms.iter().enumerate() {
        let stage = zone(i);
        let (x, y) = room.center;
        let floor = heights[stage];
        let first_in_zone = i == 0 || design.boundaries.contains(&(i - 1));
        if i == 0 {
            match chapter {
                Chapter::Burrow => {
                    // The gate is a safe introduction. Healing starts beyond the watch patrol.
                    b.stock((lip + 2, first_y), Resonator(38));
                }
                Chapter::Foundry => b.stock((start_x + 7, first_y), VestLiner),
                _ => b.stock((start_x + 6, first_y), Cells(45)),
            }
        }
        if room.provisions || first_in_zone {
            let store = furnishings::provision(&mut b, room, floor, chapter, stage, first_in_zone);
            first_store.get_or_insert(store);
        }
        if room.set_piece.has_bench() {
            let bench = workshop.expect("Workshop geometry must precede its recipe");
            if matches!(room.set_piece, SetPiece::AmberWorkbench | SetPiece::RootWorkshop) { b.stock(bench.delivery(), WorkshopStock); }
        }
        if room.set_piece == SetPiece::Transmitter {
            let (stand, panel) = furnishings::instrument_panel(&mut b, room, transmitter::MATERIAL, "Carrier and phase controls");
            receiver_stands.push(stand);
            transmitter_panel = Some(panel);
        }
        if i == design.boundaries[0] + 2 && chapter != Chapter::Burrow {
            furnishings::secret_cache(&mut b, room, floor, chapter);
        }

        let is_boss = matches!(room.set_piece, SetPiece::WardenGallery | SetPiece::RegentBasin);
        if matches!(room.set_piece, SetPiece::CoveredFloodway | SetPiece::WardenGallery) {
            let bx = x + 3;
            drawbridge = Some(((bx, y), 2));
            b.geometry.set_floor((bx - 2, y - 2, bx + 2, y + 2), floor);
        }
        if room.set_piece == SetPiece::RegentBasin {
            b.stock((x - 3, y - 1), Vest(50));
            b.stock((x - 3, y + 1), Cells(48));
        }
        let count = (spent + beats[i]) * patrols / mass - spent * patrols / mass;
        spent += beats[i];
        // Position melee near cover and stagger ranged sentries behind the chamber's centre.
        let (rx, ry) = room.radius;
        for n in 0..count {
            let role = if i == 0 && chapter == Chapter::Burrow { 1 } else { (i + 2 * n) % 5 };
            let side = if n % 2 == 0 { 1 } else { -1 };
            // Use the entry threshold as the near side even on westbound return galleries.
            let (ax,ay)=arrivals[i];
            let across=x.abs_diff(ax)>=y.abs_diff(ay);
            let direction=if across {(x as isize-ax as isize).signum()} else {(y as isize-ay as isize).signum()};
            let depth=if across {rx} else {ry} as isize;
            let forward=if matches!(role,0|3) {depth/2} else {-depth/3};
            let flank=side*(2+(n%3) as isize);
            let (dx,dy)=if across {(forward*direction,flank)} else {(flank,forward*direction)};
            let target=(x.wrapping_add_signed(dx),y.wrapping_add_signed(dy));
            let candidates = (x - rx + 1..x + rx).flat_map(|cx| (y - ry + 1..y + ry).map(move |cy| (cx, cy)));
            let at = candidates
                .filter(|&(cx, cy)| {
                    b.tiles[cy][cx] == b'.'
                        && ax.abs_diff(cx)+ay.abs_diff(cy)>3
                        && (!is_boss || cx.abs_diff(x) + cy.abs_diff(y) > 2)
                        && b.spawns.iter().all(|other| distance(other.pos, center((cx, cy))) > 1.1)
                        && b.pickups.iter().all(|p| distance(p.pos, center((cx, cy))) > 1.1)
                })
                .min_by_key(|&(cx, cy)| cx.abs_diff(target.0) + cy.abs_diff(target.1))
                .expect("Room has room for its patrol");
            let buried = n % 4 == 2
                && i % 3 == 1
                && stage < 3
                && b.spawns
                    .iter()
                    .filter(|s| matches!(s.when, Activation::Buried))
                    .all(|s| distance(s.pos, center(at)) >= 1.8);
            b.encounter(center(at), role, buried);
        }
        if is_boss {
            b.boss(center((x, y)), chapter == Chapter::Spillway);
        }
        if room.set_piece == SetPiece::WardenGallery {
            b.stock((x, y), RelayCrystal);
        }
        if chapter != Chapter::Vault && stage == 3 && b.waves.len() < wave_count {
            b.wave(
                room.center,
                if chapter == Chapter::Vault { Activation::Objective } else { Activation::Always },
            );
        }
        if i == design.boundaries[2] || room.set_piece == SetPiece::SeedVault || room.set_piece == SetPiece::SurveyArchive {
            let object = match chapter {
                Chapter::Burrow => Some(MissionItem::AmberCore),
                Chapter::Roots if room.set_piece == SetPiece::SeedVault => Some(MissionItem::RootSeed),
                Chapter::Vault => Some(MissionItem::SignalCore),
                Chapter::Relay => Some(MissionItem::RelayLedger),
                Chapter::Survey if room.set_piece == SetPiece::SurveyArchive => Some(MissionItem::SurveyNotebook),
                _ => None,
            };
            if let Some(item) = object {
                if room.set_piece == SetPiece::SeedVault {
                    let gate = seed_gate.expect("Seed vault has a root passage");
                    b.stock((gate.0 - 3, gate.1), ObjectiveItem(item));
                } else {
                    b.stock((x, y + 1), ObjectiveItem(item));
                }
            }
        }
        if matches!(room.set_piece, SetPiece::CoreChamber | SetPiece::VentCourt) {
            b.wave(room.center, Activation::Objective);
        }
        if room.set_piece == SetPiece::DataStation {
            let (stand,panel)=furnishings::survey_station(&mut b, room, stage);
            markers[stage]=panel;
            receiver_stands.push(stand);
        }
    }
    assert_eq!(b.waves.len(), wave_count, "{} red sector needs enough distinct burrows", chapter.title());
    let (bounds, landmark) = first_store.expect("The entry ward has a supply chamber");
    let plan = sectors::Plan {
        links: crossings.try_into().ok().unwrap(),
        exit: exit.terminal,
        room: sectors::Room {
            name: "Supply station",
            bounds,
            landmark,
            pillar: (bounds.0, bounds.1),
            throat: &[],
            style: sectors::Style::Service,
        },
    };
    let reliefs = furnishings::mount_reliefs(&b, chapter, rooms);
    let extent = passages::extent(&b);
    let geometry = Box::leak(b.geometry);
    let map = Map::new(b.tiles, geometry);
    let mut occupied: Vec<_> =
        b.spawns.iter().filter(|s| matches!(s.when, Activation::Buried)).map(|s| s.pos).collect();
    for wave in &mut b.waves {
        let mut vents = Vec::new();
        for (dx, dy) in [
            (4, 0),
            (-4, 0),
            (0, 4),
            (0, -4),
            (3, 3),
            (-3, -3),
            (-3, 3),
            (3, -3),
            (2, 4),
            (-2, 4),
            (2, -4),
            (-2, -4),
            (4, 2),
            (-4, 2),
            (4, -2),
            (-4, -2),
        ] {
            let at = point(wave.stand.x + dx as f32, wave.stand.y + dy as f32);
            if clear(&map, at, false)
                && visible(&map, wave.stand, at, false)
                && occupied.iter().all(|&other| distance(other, at) >= 1.8)
            {
                vents.push(at);
                occupied.push(at);
                if vents.len() == wave.count {
                    break;
                }
            }
        }
        assert_eq!(vents.len(), wave.count, "{} burrow {:?}", chapter.title(), wave.stand);
        wave.vents = Box::leak(vents.into_boxed_slice());
    }
    let definition = MapDefinition {
        entry,
        angle: 0.0,
        geometry,
        map_extent: extent,
        spawns: Box::leak(b.spawns.into_boxed_slice()),
        waves: Box::leak(b.waves.into_boxed_slice()),
        pickups: Box::leak(b.pickups.into_boxed_slice()),
        landmarks: Box::leak(b.landmarks.into_boxed_slice()),
        secret_total: b.secrets.len(),
        secrets: Box::leak(b.secrets.into_boxed_slice()),
        update: None,
        burrow_mechanisms: false,
        radio: Some(radio),
        loadout: entry_supplies,
        shade: lighting::ambient,
        enemy_tactics: enemy_ai::EnemyTactics::Tactical,
        exit: Exit { door: Door::sliding(exit.lever, exit.shutter, b'F'), lever: true, ..old.exit },
        ..*old
    };
    Mission {
        map,
        definition,
        plan,
        transmitter_panel,
        inscription,
        seed_gate,
        markers,
        receiver_stands,
        facades,
        drawbridge,
        workshop,
        reliefs,
    }
}

fn radio(game: &Game) -> Option<RadioCue> {
    if let Some(at) = game.map_progress.exit_opened_at {
        let line = match game.chapter {
            Chapter::Relay => ("CELINE", "I HAVE THE ORDERS. FOLLOW THE LIFT TO THE VAULT."),
            Chapter::Vault => ("VAULT", "SIGNAL CUT. LOCAL SPILLWAY CONTROL ONLY."),
            Chapter::Spillway => ("CELINE", "THE WATER IS FALLING BELOW THE COUNCIL TREE."),
            Chapter::Roots => ("SABLE", "ELARA LEFT HER SURVEY LINE HERE. FOLLOW IT DOWN."),
            Chapter::Survey => ("ELARA'S NOTEBOOK", "THE RETURN ARCH LEADS TO THE RELAY."),
            _ => ("SABLE", "THE PASSAGE AHEAD IS OPEN."),
        };
        return transmission(game.time - at, &[line]);
    }
    if game.chapter == Chapter::Roots {
        if let Some(at) = game.objective_at {
            if let Some(cue) = transmission(game.time - at, &[("SABLE", "THE SEED OPENS THE ROOT CUT. CROSS TO THE COUNCIL TREE.")]) {
                return Some(cue);
            }
        }
    }
    if game.chapter == Chapter::SPILLWAY {
        let boss = regent(game);
        if boss.alerted && boss.hp > 0 && distance(game.pos, boss.pos) < 10.0 {
            return Some(RadioCue {
                speaker: "SABLE",
                message: "FIRE WHILE THE REGENT RECOVERS.",
                portrait: PortraitCue::None,
            });
        }
    }
    if let Some(at) = game.inscription_at {
        let line = chambers::inscription(game.chapter);
        if let Some(cue) = transmission(game.time - at, &[line]) {
            return Some(cue);
        }
    }
    let opening = match game.chapter {
        Chapter::Burrow => ("MILO", "FOLLOW THE WATCH TUNNEL TO THE AMBER WORKSHOP."),
        Chapter::Foundry => ("CELINE", "FOLLOW THE CASTINGS DOWN TO THE QUENCH COURT."),
        Chapter::Roots => ("SABLE", "THE SEED CHAMBER IS BEYOND THE NURSERY."),
        Chapter::Relay => ("MILO", "FOLLOW THE CABLE TO CARRIER HALL. THE OPTICS BENCH IS BEYOND IT."),
        Chapter::Vault => ("SABLE", "FOLLOW THE PIPEWORK. CUT THE SIGNAL AT THE CORE."),
        Chapter::Spillway => ("SABLE", "FOLLOW THE HIGH WATER MARKS. THE LAST TWO WINCHES GUARD THE BASIN."),
        Chapter::Survey => ("ELARA'S FIELD NOTE", "MY RECEIVER IS AT CAMP. FIND THE TONE FROM THREE STATIONS."),
    };
    transmission(game.time, &[opening])
}

// Standalone starts can carry supplies, but only a workshop or a saved
// workshop reward can equip either of the two crafted tools.
fn entry_supplies(g: &mut Game) {
    let (cells, rivets) = match g.chapter {
        Chapter::Burrow => return,
        Chapter::Foundry => (18, 0),
        Chapter::Roots => (18, 8),
        Chapter::Survey => (26, 8),
        Chapter::Relay => (30, 8),
        Chapter::Vault => (24, 12),
        Chapter::Spillway => (30, 18),
    };
    g.loadout.grant(Tool::Resonator);
    g.loadout.tool = Tool::Resonator;
    g.loadout.ammo = cells;
    g.loadout.rivets = rivets;
}

pub(super) fn check_floorplans() -> Result<(), String> {
    for chapter in Chapter::all() {
        let mission = mission(chapter);
        let mut game = chapter.begin(None);
        let start = game.pos;
        let walkable = mission.map.iter().flatten().filter(|&&tile| matches!(tile, b'.' | b'F' | b'1')).count();
        println!(
            "{}: {} floor tiles, {} named rooms, {} enemies",
            chapter.title(),
            walkable,
            itineraries::itinerary(chapter).rooms.len(),
            chapter.foes()
        );
        if game.owns_tool(Tool::Riveter) || game.owns_tool(Tool::Repeater) {
            return Err(format!("{} grants unearned workshop gear at entry",chapter.title()));
        }
        // A map edit must not bring back a free weapon, even under an old crate name.
        if mission.definition.pickups.iter().any(|p| matches!(p.kind, PickupKind::Riveter(_) | PickupKind::Repeater(_) | PickupKind::RiveterAmmo(_))) {
            return Err(format!("{} grants a craft-only weapon on the floor", chapter.title()));
        }
        let first = mission.definition.pickups.iter().min_by(|a,b|
            distance(start,a.pos).total_cmp(&distance(start,b.pos))
        ).ok_or("Missing initial equipment")?;
        let expected = match chapter {
            Chapter::Burrow => matches!(first.kind, PickupKind::Resonator(_)),
            Chapter::Foundry => matches!(first.kind, PickupKind::VestLiner),
            _ => matches!(first.kind, PickupKind::Cells(_)),
        };
        if !expected || distance(start, first.pos)>16.0 || !visible(&game.level(&mission.map), start, first.pos, false) {
            return Err(format!("{} has no useful first pickup in sight", chapter.title()));
        }
        if chapter == Chapter::Burrow {
            let patrol = mission.definition.spawns.iter().map(|spawn| spawn.pos);
            let heal = mission.definition.pickups.iter()
                .filter(|item| matches!(item.kind, PickupKind::FirstAid(_) | PickupKind::Aid(_)))
                .map(|item| item.pos);
            let level = game.level(&mission.map);
            let steps = |target| route(&level, start, target, false).len();
            let nearest = |n: &usize| *n > 0;
            let p = patrol.map(steps).filter(nearest).min();
            let h = heal.map(steps).filter(nearest).min();
            if !matches!((p, h), (Some(guard), Some(kit)) if guard < kit) {
                return Err("A medkit precedes the first patrol".into());
            }
        }
        if mission.reliefs.len() != ancient_burrow::reliefs(chapter).len()
            || mission.reliefs.iter().any(|panel| !panel.fits_room_wall(&mission.map))
        {
            return Err(format!("{} has a missing or obstructed relief", chapter.title()));
        }
        let entry_x = start.x.floor() as i32;
        let entry_y = start.y.floor() as i32;
        let level = game.level(&mission.map);
        let blocked = |x, y| world::solid(&level, x, y, false);
        let forward_open = (entry_y - 1..=entry_y + 1).all(|y| !blocked(entry_x + 8, y));
        let back_closed = (entry_y - 1..=entry_y + 1).all(|y| blocked(entry_x - 3, y));
        let sides_closed =
            (entry_x - 2..=entry_x + 7).all(|x| blocked(x, entry_y - 2) && blocked(x, entry_y + 2));
        if !forward_open || !back_closed || !sides_closed {
            return Err(format!("{} entry must have one forward opening", chapter.title()));
        }
        if let Some(((x, y), _)) = mission.drawbridge {
            let from = center((x - 2, y));
            let to = center((x + 2, y));
            let detour = route(&level, from, to, false);
            let raised = level.floor_at(x as i32, y as i32);
            if chapter == Chapter::Relay {
                game.map_progress.relay_crystal_at = Some(game.time);
            } else {
                floodway::verify()?;
                game.pos = floodway::approach(1);
                game.angle = std::f32::consts::FRAC_PI_2;
                if !game.use_control(&level) || game.map_progress.spillway_gate[1] == 0.0 {
                    return Err("The basin switch did not start lowering the crossing".into());
                }
            }
            let mut deck_at = |phase| {
                if chapter == Chapter::Relay {
                    game.map_progress.core_gate = phase;
                } else {
                    game.map_progress.spillway_gate[1] = phase;
                }
                game.level(&mission.map)
            };
            let middle = deck_at(OPEN_TIME * 0.5).floor_at(x as i32, y as i32);
            let down = deck_at(OPEN_TIME);
            let direct = route(&down, from, to, true);
            if !(raised > middle && middle > down.floor_at(x as i32, y as i32))
                || direct.len() != 4
                || (chapter == Chapter::Relay && detour.len() <= direct.len())
            {
                return Err(format!("{} bridge does not create a shorter walkable crossing", chapter.title()));
            }
        }
        game.core = true;
        game.map_progress.core_gate = OPEN_TIME;
        game.map_progress.door = OPEN_TIME;
        // Isolate each door with the rest of the route unlocked. Checking only
        // the panel itself would miss a side entrance behind a corner.
        let mut test = game.clone();
        test.map_progress.sector_gates.fill(OPEN_TIME);
        test.map_progress.spillway_gate.fill(OPEN_TIME);
        test.map_progress.secret_progress.fill((OPEN_TIME,true));
        let open = test.level(&mission.map);
        for (index, secret) in mission.definition.secrets.iter().enumerate() {
            test.map_progress.secret_progress[index] = (0.0,false);
            let sealed = test.level(&mission.map);
            for &target in secret.discovery {
                if !route(&sealed,start,target,true).is_empty() || route(&open,start,target,true).is_empty() {
                    return Err(format!("{} secret {} bypassed or unreachable",chapter.title(),secret.name));
                }
            }
            test.map_progress.secret_progress[index] = (OPEN_TIME,true);
        }
        game.map_progress.secret_progress.fill((OPEN_TIME, true));
        let mut waypoint = start;
        let mut steps = 0;
        for (index, link) in mission.plan.links.iter().enumerate() {
            let level = game.level(&mission.map);
            let next = mission.plan.links.get(index + 1).map_or(mission.plan.exit.stand, |next| next.stand);
            if route(&level, start, link.stand, true).is_empty() || !route(&level, start, next, true).is_empty()
            {
                eprintln!(
                    "Control {:?} reachable {}, onward {:?}",
                    link.stand,
                    !route(&level, start, link.stand, true).is_empty(),
                    !route(&level, start, next, true).is_empty()
                );
                return Err(format!("{} sector {} is bypassable or unreachable", chapter.title(), index + 1));
            }
            steps += route(&level, waypoint, link.stand, true).len();
            waypoint = link.stand;
            game.map_progress.sector_gates[index] = OPEN_TIME;
        }
        let level = game.level(&mission.map);
        if mission.facades.iter().filter(|f| matches!(f.kind,Feature::Vista)).count()!=1
            || route(&level,start,mission.inscription,true).is_empty() {
            return Err(format!("{} needs one reachable lookout",chapter.title()));
        }
        if let Some(bench) = mission.workshop {
            let mut visitor=game.clone();
            visitor.angle=bench.angle();
            let (sin,cos)=visitor.angle.sin_cos();
            for station in workshop::Station::ALL {
                visitor.pos=bench.approach(station);
                let hit=trace(&level,visitor.pos,cos,sin,true,|_,_,_|{});
                if route(&level,start,visitor.pos,true).is_empty() || workshop::facing(&visitor,hit)!=Some(station) {
                    return Err(format!("{} cannot reach or see the {station:?}",chapter.title()));
                }
            }
            let aisle=center(bench.0.tile(0,4));
            visitor.pos=point(aisle.x + sin*0.5,aisle.y - cos*0.5);
            let hit=trace(&level,visitor.pos,cos,sin,true,|_,_,_|{});
            let middle=bench.0.coordinate(hit,cos,sin);
            if !middle.is_some_and(|u|(u-0.5).abs()<0.001)
                || workshop::facing(&visitor,hit)!=Some(workshop::Station::Vise) {
                return Err(format!("{} workbench centre hits the wrong tool at {middle:?}",chapter.title()));
            }
            for u in -2..=1 {
                if level.legal_step(center(bench.0.tile(u,2)),center(bench.0.tile(u,1))) {
                    return Err(format!("{} cabinet can be walked through",chapter.title()));
                }
            }
        }
        for &pos in mission
            .definition
            .spawns
            .iter()
            .map(|spawn| &spawn.pos)
            .chain(mission.definition.pickups.iter().map(|pickup| &pickup.pos))
        {
            if !clear(&level, pos, true) || route(&level, start, pos, true).is_empty() {
                return Err(format!("{} has unreachable content at {:?}", chapter.title(), pos));
            }
        }
        steps += route(&level, waypoint, mission.plan.exit.stand, true).len();
        println!("{}: {} main-route steps through three controls.", chapter.title(), steps);
        if route(&level, start, mission.plan.exit.stand, true).is_empty() {
            return Err(format!("{} cannot reach the terminal after opening its gates", chapter.title()));
        }
    }
    Ok(())
}
