pub(crate) mod surfaces;

use super::*;
use enemy_ai::EnemyTactics;
use Activation::*;
use PickupKind::*;

pub const ENTRY: Point = point(50.5, 73.5);
pub const NORTH: Point = point(57.5, 18.5);
pub const EXIT_CONTROL: (usize, usize) = (81, 20);
pub const EXIT_APPROACH: Point = point(81.5, 19.5);
pub const EXIT_LANDING: Point = point(95.5, 23.5);
const EXIT: &[(usize, usize)] = &[(82, 16), (82, 17), (82, 18), (82, 19)];
pub const REPEATER: Point = point(52.5, 71.5);
pub const LOCKKEEPER: usize = Spawn::lockkeeper_index(SPAWNS);
const EXTENT: (usize, usize) = (100, 81);

pub struct Crossing {
    pub panel: (usize, usize),
    pub approach: Point,
    pub gate: u8,
    pub tiles: &'static [(usize, usize)],
    pub name: &'static str,
}

pub const CROSSINGS: [Crossing; 2] = [
    Crossing {
        panel: (20, 49),
        approach: point(19.5, 49.5),
        gate: b'5',
        tiles: &[(16, 48), (17, 48), (18, 48), (19, 48)],
        name: "COVERED WALKWAY",
    },
    Crossing {
        panel: (79, 52),
        approach: point(78.5, 52.5),
        gate: b'6',
        tiles: &[(52, 40), (53, 40), (54, 40), (55, 40), (56, 40),
            (57, 40), (58, 40), (59, 40), (60, 40)],
        name: "DIRECT BRIDGE",
    },
];

const SECRET_DOORS: [&[(usize, usize)]; 3] = [
    &[(18, 62), (19, 62), (20, 62), (21, 62)],
    &[(7, 25), (8, 25), (9, 25), (10, 25)],
    &[(78, 41), (79, 41), (80, 41), (81, 41)],
];
pub const PANELS: [(usize, usize); 3] = [(19, 62), (9, 25), (79, 41)];
pub const SECRET_APPROACH: [Point; 3] = [point(19.5, 61.5), point(9.5, 26.5), point(79.5, 42.5)];
pub const CACHES: [Point; 3] = [point(15.5, 65.5), point(7.5, 21.5), point(81.5, 36.5)];
const SECRETS: &[Secret] = &[
    Secret { name: "WINCH TOOL LOCKER", door: Door::secret(SECRET_DOORS[0], b'1'), discovery: &[CACHES[0]] },
    Secret { name: "INSPECTION ALCOVE", door: Door::secret(SECRET_DOORS[1], b'2'), discovery: &[CACHES[1]] },
    Secret { name: "CISTERN MEDICAL POST", door: Door::secret(SECRET_DOORS[2], b'3'), discovery: &[CACHES[2]] },
];

pub const SUPPLIES: &[Pickup] = &[
    Pickup::new(point(50.5,71.5), Cells(34), 0.53, 0.58),
    Pickup::new(point(48.5,74.5), FirstAid(30), 0.53, 0.58),
    Pickup::new(REPEATER, Repeater(45), 0.72, 0.58),
    Pickup::new(point(69.5,65.5), Rivets(22), 0.60, 0.58),
    Pickup::new(point(50.5,62.5), Cells(40), 0.53, 0.58),
    Pickup::new(point(47.5,57.5), FirstAid(35), 0.53, 0.58),
    Pickup::new(point(53.5,55.5), Cells(40), 0.53, 0.58),
    Pickup::new(point(30.5,44.5), Rivets(22), 0.60, 0.58),
    Pickup::new(CACHES[0], Rivets(10), 0.60, 0.58),
    Pickup::new(point(18.5,42.5), Cells(40), 0.53, 0.58),
    Pickup::new(CACHES[1], Vest(50), 0.62, 0.58),
    Pickup::new(point(35.5,18.5), FirstAid(30), 0.53, 0.58),
    Pickup::new(point(39.5,22.5), Rivets(22), 0.60, 0.58),
    Pickup::new(point(55.5,28.5), Cells(40), 0.53, 0.58),
    Pickup::new(point(56.5,42.5), Cells(24), 0.53, 0.58),
    Pickup::new(point(74.5,56.5), Vest(40), 0.62, 0.58),
    Pickup::new(point(87.5,60.5), Cells(40), 0.53, 0.58),
    Pickup::new(CACHES[2], FirstAid(40), 0.53, 0.58),
    Pickup::new(point(58.5,19.5), Backpack, 0.53, 0.70),
    Pickup::new(point(59.5,19.5), Cells(56), 0.53, 0.58),
    Pickup::new(point(60.5,19.5), Vest(40), 0.62, 0.58),
    Pickup::new(point(90.5,21.5), FirstAid(40), 0.53, 0.58),
];

const SPAWNS: &[Spawn] = &[
    // Silt intake
    Spawn::spitter(point(51.5, 71.5), Nearby),
    Spawn::worker(point(46.5, 73.5), Nearby),
    Spawn::guard(point(68.5, 67.5), Nearby),
    Spawn::spitter(point(49.5, 68.5), Nearby),
    Spawn::worker(point(52.5, 68.5), Nearby),
    Spawn::guard(point(47.5, 70.5), Nearby),
    Spawn::spitter(point(48.5, 66.5), Buried),
    Spawn::spitter(point(50.5, 66.5), Nearby),
    // South basin
    Spawn::worker(point(48.5, 61.5), Nearby),
    Spawn::worker(point(46.5, 63.5), Nearby),
    Spawn::guard(point(55.5, 62.5), Nearby),
    Spawn::spitter(point(50.5, 60.5), Nearby),
    Spawn::spitter(point(57.5, 55.5), Nearby),
    Spawn::guard(point(45.5, 60.5), Nearby),
    Spawn::spitter(point(52.5, 53.5), Nearby),
    Spawn::worker(point(57.5, 58.5), Buried),
    Spawn::guard(point(43.5, 57.5), Nearby),
    Spawn::spitter(point(44.5, 50.5), Nearby),
    Spawn::warden(point(41.5, 55.5), Nearby),
    Spawn::guard(point(58.5, 56.5), Nearby),
    // West winch
    Spawn::worker(point(34.5, 54.5), Nearby),
    Spawn::worker(point(27.5, 44.5), Nearby),
    Spawn::guard(point(30.5, 53.5), Nearby),
    Spawn::spitter(point(24.5, 59.5), Nearby),
    Spawn::spitter(point(26.5, 60.5), Nearby),
    Spawn::guard(point(21.5, 52.5), Buried),
    Spawn::spitter(point(18.5, 50.5), Nearby),
    // Covered walkway
    Spawn::worker(point(18.5, 46.5), Nearby),
    Spawn::worker(point(17.5, 43.5), Nearby),
    Spawn::guard(point(14.5, 37.5), Nearby),
    Spawn::spitter(point(21.5, 32.5), Nearby),
    Spawn::spitter(point(15.5, 30.5), Nearby),
    Spawn::guard(point(20.5, 27.5), Buried),
    Spawn::spitter(point(24.5, 23.5), Nearby),
    // Gauge tower
    Spawn::worker(point(30.5, 21.5), Nearby),
    Spawn::worker(point(33.5, 18.5), Buried),
    Spawn::guard(point(32.5, 24.5), Nearby),
    Spawn::spitter(point(41.5, 21.5), Nearby),
    Spawn::worker(point(44.5, 20.5), Nearby),
    Spawn::guard(point(47.5, 19.5), Nearby),
    Spawn::warden(point(45.5, 17.5), Nearby),
    Spawn::spitter(point(50.5, 18.5), Nearby),
    // Direct bridge
    Spawn::worker(point(54.5, 24.5), Nearby),
    Spawn::worker(point(57.5, 25.5), Nearby),
    Spawn::guard(point(54.5, 28.5), Nearby),
    Spawn::spitter(point(58.5, 32.5), Buried),
    Spawn::spitter(point(54.5, 37.5), Nearby),
    Spawn::guard(point(58.5, 39.5), Nearby),
    Spawn::spitter(point(62.5, 43.5), Nearby),
    // Bridge machinery
    Spawn::worker(point(67.5, 43.5), Nearby),
    Spawn::worker(point(73.5, 45.5), Nearby),
    Spawn::guard(point(77.5, 47.5), Nearby),
    Spawn::spitter(point(74.5, 51.5), Nearby),
    Spawn::spitter(point(71.5, 50.5), Nearby),
    Spawn::guard(point(74.5, 57.5), Buried),
    Spawn::spitter(point(78.5, 56.5), Nearby),
    Spawn::warden(point(76.5, 59.5), Nearby),
    Spawn::guard(point(79.5, 44.5), Nearby),
    // Regent chamber
    Spawn::lockkeeper(point(67.5, 16.5), Nearby),
    Spawn::worker(point(55.5, 13.5), Nearby),
    Spawn::guard(point(55.5, 11.5), Nearby),
    Spawn::spitter(point(60.5, 10.5), Nearby),
    Spawn::worker(point(63.5, 8.5), Nearby),
    Spawn::guard(point(68.5, 10.5), Nearby),
    Spawn::spitter(point(72.5, 9.5), Buried),
    Spawn::spitter(point(74.5, 12.5), Nearby),
    Spawn::guard(point(74.5, 15.5), Nearby),
    Spawn::spitter(point(68.5, 18.5), Nearby),
    // Outflow portal
    Spawn::worker(point(109.5, 22.5), ExitOpen),
    Spawn::worker(point(115.5, 36.5), ExitOpen),
    Spawn::guard(point(109.5, 55.5), ExitOpen),
    Spawn::spitter(point(121.5, 55.5), ExitOpen),
    Spawn::worker(point(134.5, 49.5), ExitOpen),
    Spawn::guard(point(142.5, 53.5), ExitOpen),
    // Ranged pressure from the upper route, with melee packs at lower turns.
    Spawn::spitter(point(155.5, 34.5), Nearby),
    Spawn::spitter(point(159.5, 33.5), Nearby),
    Spawn::spitter(point(164.5, 34.5), Nearby),
    Spawn::guard(point(169.5, 35.5), Nearby),
    Spawn::spitter(point(171.5, 38.5), Nearby),
    Spawn::guard(point(154.5, 38.5), Nearby),
    Spawn::spitter(point(158.5, 39.5), Nearby),
    Spawn::worker(point(161.5, 38.5), Nearby),
    Spawn::worker(point(166.5, 39.5), Nearby),
    Spawn::spitter(point(170.5, 42.5), Nearby),
    Spawn::spitter(point(172.5, 44.5), Nearby),
    Spawn::worker(point(153.5, 44.5), Nearby),
    Spawn::guard(point(156.5, 43.5), Nearby),
    Spawn::spitter(point(159.5, 45.5), Nearby),
    Spawn::spitter(point(163.5, 45.5), Nearby),
    Spawn::worker(point(167.5, 45.5), Nearby),
    Spawn::spitter(point(171.5, 47.5), Nearby),
    Spawn::worker(point(152.5, 49.5), Nearby),
    Spawn::spitter(point(155.5, 50.5), Nearby),
    Spawn::worker(point(158.5, 50.5), Nearby),
    Spawn::guard(point(161.5, 49.5), Nearby),
    Spawn::spitter(point(163.5, 51.5), Nearby),
    Spawn::spitter(point(169.5, 51.5), Nearby),
    Spawn::worker(point(168.5, 53.5), Nearby),
    Spawn::worker(point(154.5, 54.5), Nearby),
    Spawn::spitter(point(158.5, 54.5), Nearby),
    Spawn::spitter(point(163.5, 54.5), Nearby),
    Spawn::worker(point(166.5, 54.5), Nearby),
    Spawn::guard(point(169.5, 57.5), Nearby),
    Spawn::spitter(point(163.5, 58.5), Nearby),
    Spawn::spitter(point(168.5, 58.5), Nearby),
];

const WAVES: &[Wave] = &[
    Wave { stand: point(50.5, 73.5), vents: &[point(46.5, 72.5), point(54.5, 73.5), point(50.5, 69.5)], count: 5, requires: Always },
    Wave { stand: point(49.5, 56.5), vents: &[point(45.5, 57.5), point(53.5, 56.5), point(49.5, 52.5)], count: 7, requires: Always },
    Wave { stand: point(27.5, 56.5), vents: &[point(23.5, 56.5), point(31.5, 56.5), point(27.5, 52.5)], count: 5, requires: Always },
    Wave { stand: point(17.5, 36.5), vents: &[point(13.5, 36.5), point(21.5, 36.5), point(17.5, 40.5)], count: 6, requires: Always },
    Wave { stand: point(36.5, 20.5), vents: &[point(32.5, 20.5), point(40.5, 20.5), point(36.5, 24.5)], count: 6, requires: Always },
    Wave { stand: point(56.5, 34.5), vents: &[point(53.5, 31.5), point(59.5, 37.5), point(56.5, 30.5)], count: 6, requires: Always },
    Wave { stand: point(75.5, 53.5), vents: &[point(71.5, 53.5), point(79.5, 53.5), point(75.5, 49.5)], count: 6, requires: Always },
    Wave { stand: point(64.5, 13.5), vents: &[point(64.5, 9.5), point(64.5, 17.5), point(68.5, 13.5)], count: 7, requires: LockkeeperDown },
];

static GEOMETRY: Geometry = ancient_burrow::geometry(Chapter::SPILLWAY,Geometry::flat()
    .floor_region((82,54,91,56),0.18)
    .floor_region((85,62,89,64),-0.18)
    .ceiling_region((82,54,91,64),2.6)
    .floor_region((63,64,72,66),0.19)
    .floor_region((63,64,72,64),0.37)
    .ceiling_region((59,64,74,77),2.40)
    .floor_region((38,46,39,51),0.16)
    .floor_region((38,47,39,50),0.32)
    .ceiling_region((37,44,40,52),1.76)
    .floor_region((12, 31, 22, 43), 0.16)
    .floor_region((52, 24, 52, 39), -0.15)
    .floor_region((60, 24, 60, 39), -0.15)
    .ceiling_region((43, 68, 57, 77), 1.36)
    .ceiling_region((38, 50, 60, 64), 1.82)
    .ceiling_region((12, 27, 22, 44), 1.40)
    .ceiling_region((52, 24, 60, 39), 2.85)
    .ceiling_region((29, 15, 43, 25), 2.10)
    .ceiling_region((52, 4, 77, 21), 2.35)
    .ceiling_region((84, 14, 96, 24), 1.58));

pub const DEFINITION: MapDefinition = MapDefinition {
    map_extent: EXTENT, geometry: &GEOMETRY, save_id: "last-spillway",
    landmarks: &[
        Landmark { tile: (88, 60), label: "Emergency spill basin" },
        Landmark { tile: (69, 65), label: "Flood watch" },
        Landmark { tile: (39, 50), label: "Winch service stair" },
        Landmark { tile: (50, 73), label: "Silt intake" },
        Landmark { tile: (49, 56), label: "South basin" },
        Landmark { tile: (27, 56), label: "West winch" },
        Landmark { tile: (17, 36), label: "Covered walkway" },
        Landmark { tile: (56, 34), label: "Direct bridge" },
        Landmark { tile: (75, 54), label: "Bridge machinery" },
        Landmark { tile: (36, 20), label: "Gauge tower" },
        Landmark { tile: (59, 19), label: "Regent approach supplies" },
        Landmark { tile: (65, 14), label: "Regent chamber" },
        Landmark { tile: (90, 19), label: "Outflow portal" },
    ],
    title: "THE LAST SPILLWAY", score: music::Track::Spillway, par: 330,
    tiles: TileSource::Text { source: include_str!("spillway.tiles"), fill: b'R' },
    entry: ENTRY, angle: -FRAC_PI_2, loadout, carry_min_cells: 0,
    radio: Some(radio), enemy_tactics: EnemyTactics::Tactical, spawns: &forward_route::spawns::<{ SPAWNS.len() + forward_route::wing(Chapter::Spillway).count() }>(Chapter::Spillway, SPAWNS), waves: WAVES, pickups: &forward_route::pickups::<{ SUPPLIES.len() + 2 + forward_route::wing(Chapter::Spillway).supply_count() }>(Chapter::Spillway, SUPPLIES),
    exit: Exit { door: Door::sliding(EXIT_CONTROL, EXIT, b'F'), lever: true, requires: LockkeeperDown,

        required_label: "DEFEAT THE FLOOD REGENT",
        status: "SPILLWAY", results: "LIBERTARIA SAFE" },
    update: None, secret_total: SECRETS.len(), secrets: SECRETS, burrow_mechanisms: false,
    shade: surfaces::light,
};

fn loadout(game: &mut Game) {
    game.loadout.grant(Tool::Resonator);
    game.loadout.tool=Tool::Resonator;
    game.loadout.ammo=30;
    game.loadout.grant(Tool::Riveter);
    game.loadout.rivets=18;
}

fn radio(g:&Game)->Option<RadioCue> {
    if let Some(t)=g.map_progress.exit_opened_at {
        return transmission(g.time-t,&[("CELINE","THE WATER IS FALLING BELOW THE COUNCIL TREE."),
            ("SABLE","THE WALL HAS SPLIT. THE COLONY GOES DEEPER.")]);
    }
    let regent = &g.ants[LOCKKEEPER];
    if regent.alerted && regent.hp>0 && distance(g.pos,regent.pos)<6.0 {
        return Some(RadioCue {speaker:"SABLE",message:"USE THE PILLARS. FIRE WHILE THE REGENT RECOVERS.",
            portrait:PortraitCue::None});
    }
    transmission(g.time,&[("CELINE","THE PUMPS ARE QUIET. WATER STILL FILLS OUR TUNNELS."),
        ("SABLE","BRIDGE FOR SPEED. WEST WALKWAY FOR COVER.")])
}


pub(crate) fn panel_index(tile:(usize,usize))->Option<usize> {
    if crate::linear_campaign::reference_fixtures() {
        CROSSINGS.iter().position(|c|c.panel==tile)
    } else {
        crate::linear_campaign::floodway::WINCHES.iter().position(|&winch| winch == tile)
    }
}
