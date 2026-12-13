use super::*;
use enemy_ai::EnemyTactics;
use Activation::*;
use PickupKind::*;

pub(super) mod surfaces;

const EXTENT: (usize, usize) = (159, 135);
pub const ENTRY: Point = point(80.5, 125.5);
pub const CORE: Point = point(120.5, 31.5);
pub const LEVER: (usize, usize) = (141, 101);
pub const LEVER_APPROACH: Point = point(140.5, 101.5);
pub const EXIT_LANDING: Point = point(154.5, 118.5);
pub const PRESSURE_GATE: (usize, usize) = (141, 45);
const EXIT: &[(usize, usize)] = &[
    (136, 104),
    (137, 104),
    (138, 104),
    (139, 104),
    (140, 104),
    (141, 104),
    (142, 104),
];

pub const PANELS: [(usize, usize); 5] = [(39, 114), (11, 63), (40, 16), (139, 21), (112, 103)];
pub const CACHES: [Point; 5] = [
    point(36.5, 122.5),
    point(8.5, 63.5),
    point(39.5, 11.5),
    point(145.5, 17.5),
    point(107.5, 112.5),
];
pub const APPROACH: [Point; 5] = [
    point(39.5, 113.5),
    point(12.5, 63.5),
    point(40.5, 17.5),
    point(138.5, 21.5),
    point(112.5, 102.5),
];
const SECRETS: &[Secret] = &[
    Secret {
        name: "PUMP SERVICE CACHE",
        door: Door::secret(&[(38, 114), PANELS[0], (40, 114), (41, 114)], b'1'), discovery: &[CACHES[0]],
    },
    Secret {
        name: "SURVEYOR NOOK",
        door: Door::secret(&[
            (11, 60),
            (11, 61),
            (11, 62),
            PANELS[1],
            (11, 64),
            (11, 65),
            (11, 66),
            (11, 67),
        ], b'2'), discovery: &[CACHES[1]],
    },
    Secret {
        name: "EMERGENCY SHELTER",
        door: Door::secret(&[(38, 16), (39, 16), PANELS[2], (41, 16)], b'3'), discovery: &[CACHES[2]],
    },
    Secret {
        name: "COURIER LOCKER",
        door: Door::secret(&[(139, 18), (139, 19), (139, 20), PANELS[3]], b'4'), discovery: &[CACHES[3]],
    },
    Secret {
        name: "SUMP MAINTENANCE BAY",
        door: Door::secret(&[(111, 103), PANELS[4], (113, 103), (114, 103)], b'n'), discovery: &[CACHES[4]],
    },
];

pub const SUPPLIES: &[Pickup] = &[
    Pickup::new(point(80.5, 124.5), Cells(36), 0.53, 0.58),
    Pickup::new(point(103.5, 130.5), Rivets(14), 0.60, 0.58),
    Pickup::new(point(80.5, 102.5), FirstAid(30), 0.53, 0.58),
    Pickup::new(point(72.5, 102.5), Cells(28), 0.57, 0.58),
    Pickup::new(point(23.5, 73.5), FirstAid(35), 0.53, 0.58),
    Pickup::new(point(19.5, 69.5), Cells(27), 0.53, 0.58),
    Pickup::new(point(24.5, 59.5), Rivets(17), 0.60, 0.58),
    Pickup::new(point(29.5, 41.5), FirstAid(45), 0.53, 0.58),
    Pickup::new(point(40.5, 36.5), Rivets(18), 0.60, 0.58),
    Pickup::new(point(42.5, 26.5), Cells(32), 0.53, 0.58),
    Pickup::new(point(68.5, 29.5), FirstAid(40), 0.53, 0.58),
    Pickup::new(point(80.5, 28.5), Rivets(18), 0.60, 0.58),
    Pickup::new(point(87.5, 32.5), Vest(40), 0.62, 0.58),
    Pickup::new(point(98.5, 28.5), Backpack, 0.53, 0.58),
    Pickup::new(point(119.5, 29.5), Rivets(18), 0.60, 0.58),
    Pickup::new(point(119.5, 32.5), FirstAid(45), 0.53, 0.58),
    Pickup::new(point(138.5, 36.5), Cells(28), 0.53, 0.58),
    Pickup::new(point(145.5, 51.5), FirstAid(40), 0.53, 0.58),
    Pickup::new(point(145.5, 65.5), Cells(18), 0.53, 0.58),
    Pickup::new(point(130.5, 85.5), Cells(30), 0.53, 0.58),
    Pickup::new(point(122.5, 90.5), FirstAid(45), 0.53, 0.58),
    Pickup::new(CORE, ObjectiveItem(MissionItem::SignalCore), 0.73, 0.64),
    Pickup::new(point(90.5, 63.5), Cells(26), 0.57, 0.58),
    Pickup::new(point(77.5, 55.5), FirstAid(40), 0.53, 0.58),
    Pickup::new(CACHES[0], Vest(55), 0.62, 0.58),
    Pickup::new(CACHES[1], Rivets(12), 0.60, 0.58),
    Pickup::new(CACHES[2], FirstAid(40), 0.53, 0.58),
    Pickup::new(CACHES[3], Rivets(14), 0.60, 0.58),
    Pickup::new(CACHES[4], Vest(60), 0.62, 0.58),
    Pickup::new(point(144.5, 113.5), FirstAid(35), 0.53, 0.58),
    Pickup::new(point(208.5, 126.5), Cells(24), 0.53, 0.64),
];

const SPAWNS: &[Spawn] = &[
    // Intake
    Spawn::spitter(point(82.5, 121.5), Nearby),
    Spawn::worker(point(77.5, 120.5), Nearby),
    Spawn::guard(point(84.5, 122.5), Buried),
    Spawn::worker(point(96.5, 120.5), Nearby),
    Spawn::spitter(point(106.5, 130.5), Nearby),
    Spawn::spitter(point(71.5, 123.5), Nearby),
    Spawn::guard(point(79.5, 117.5), Nearby),
    Spawn::worker(point(82.5, 112.5), Nearby),
    // Pump junction
    Spawn::worker(point(78.5, 104.5), Nearby),
    Spawn::spitter(point(80.5, 100.5), Nearby),
    Spawn::guard(point(77.5, 97.5), Nearby),
    Spawn::worker(point(80.5, 91.5), Nearby),
    Spawn::spitter(point(87.5, 91.5), Nearby),
    Spawn::worker(point(91.5, 95.5), Nearby),
    Spawn::guard(point(84.5, 99.5), Nearby),
    Spawn::spitter(point(89.5, 103.5), Nearby),
    Spawn::spitter(point(74.5, 101.5), Nearby),
    Spawn::worker(point(68.5, 99.5), Nearby),
    // Pump 01
    Spawn::worker(point(62.5, 97.5), Buried),
    Spawn::worker(point(60.5, 101.5), Nearby),
    Spawn::guard(point(52.5, 99.5), Nearby),
    Spawn::spitter(point(47.5, 95.5), Nearby),
    Spawn::spitter(point(46.5, 99.5), Nearby),
    Spawn::worker(point(48.5, 104.5), Nearby),
    Spawn::guard(point(40.5, 84.5), Nearby),
    Spawn::worker(point(37.5, 101.5), Nearby),
    Spawn::spitter(point(33.5, 96.5), Nearby),
    Spawn::spitter(point(30.5, 94.5), Nearby),
    // Filter house
    Spawn::worker(point(27.5, 86.5), Nearby),
    Spawn::worker(point(25.5, 81.5), Nearby),
    Spawn::guard(point(31.5, 77.5), Nearby),
    Spawn::spitter(point(24.5, 75.5), Nearby),
    Spawn::spitter(point(14.5, 76.5), Nearby),
    Spawn::worker(point(22.5, 69.5), Nearby),
    Spawn::guard(point(16.5, 63.5), Nearby),
    Spawn::worker(point(24.5, 61.5), Nearby),
    Spawn::spitter(point(23.5, 57.5), Nearby),
    Spawn::spitter(point(25.5, 53.5), Nearby),
    // Pump 02
    Spawn::worker(point(25.5, 47.5), Nearby),
    Spawn::worker(point(27.5, 44.5), Nearby),
    Spawn::guard(point(30.5, 40.5), Nearby),
    Spawn::spitter(point(34.5, 38.5), Nearby),
    Spawn::spitter(point(36.5, 35.5), Nearby),
    Spawn::worker(point(42.5, 37.5), Nearby),
    Spawn::guard(point(49.5, 39.5), Buried),
    Spawn::worker(point(48.5, 30.5), Nearby),
    Spawn::spitter(point(44.5, 27.5), Nearby),
    Spawn::spitter(point(40.5, 24.5), Nearby),
    // Control gallery
    Spawn::worker(point(55.5, 32.5), Nearby),
    Spawn::worker(point(62.5, 31.5), Nearby),
    Spawn::guard(point(67.5, 30.5), Nearby),
    Spawn::spitter(point(70.5, 33.5), Nearby),
    Spawn::spitter(point(75.5, 30.5), Nearby),
    Spawn::worker(point(80.5, 24.5), Nearby),
    Spawn::warden(point(88.5, 24.5), Nearby),
    Spawn::worker(point(89.5, 31.5), Nearby),
    Spawn::spitter(point(100.5, 28.5), Nearby),
    // Core chamber
    Spawn::spitter(point(108.5, 27.5), Nearby),
    Spawn::worker(point(110.5, 30.5), Nearby),
    Spawn::guard(point(114.5, 32.5), Buried),
    Spawn::worker(point(117.5, 34.5), Nearby),
    Spawn::spitter(point(119.5, 32.5), Nearby),
    Spawn::warden(point(123.5, 24.5), Nearby),
    Spawn::guard(point(126.5, 20.5), Nearby),
    Spawn::spitter(point(130.5, 27.5), Nearby),
    Spawn::spitter(point(132.5, 32.5), Nearby),
    Spawn::worker(point(137.5, 34.5), Nearby),
    // Pressure wing
    Spawn::worker(point(140.5, 40.5), Nearby),
    Spawn::spitter(point(142.5, 44.5), Nearby),
    Spawn::guard(point(147.5, 52.5), Nearby),
    Spawn::warden(point(148.5, 53.5), Nearby),
    Spawn::spitter(point(152.5, 58.5), Nearby),
    Spawn::worker(point(154.5, 64.5), Nearby),
    Spawn::guard(point(142.5, 66.5), Nearby),
    // Service collector
    Spawn::worker(point(142.5, 75.5), Nearby),
    Spawn::spitter(point(139.5, 81.5), Nearby),
    Spawn::guard(point(133.5, 83.5), Nearby),
    Spawn::worker(point(130.5, 94.5), Nearby),
    Spawn::spitter(point(120.5, 92.5), Nearby),
    Spawn::worker(point(114.5, 95.5), Nearby),
    Spawn::guard(point(122.5, 96.5), Nearby),
    // Flood lock
    Spawn::worker(point(168.5, 113.5), ExitOpen),
    Spawn::worker(point(179.5, 100.5), ExitOpen),
    Spawn::guard(point(178.5, 84.5), ExitOpen),
    Spawn::worker(point(183.5, 63.5), ExitOpen),
    Spawn::spitter(point(206.5, 66.5), ExitOpen),
    Spawn::worker(point(211.5, 81.5), ExitOpen),
    // Distant spitters cover the upper traverses while melee ants contest the stair landings.
    Spawn::spitter(point(233.5, 85.5), Nearby),
    Spawn::spitter(point(237.5, 87.5), Nearby),
    Spawn::spitter(point(241.5, 87.5), Nearby),
    Spawn::guard(point(246.5, 88.5), Nearby),
    Spawn::worker(point(249.5, 90.5), Nearby),
    Spawn::spitter(point(232.5, 91.5), Nearby),
    Spawn::guard(point(236.5, 92.5), Nearby),
    Spawn::worker(point(240.5, 92.5), Nearby),
    Spawn::spitter(point(244.5, 93.5), Nearby),
    Spawn::spitter(point(250.5, 94.5), Nearby),
    Spawn::worker(point(229.5, 98.5), Nearby),
    Spawn::worker(point(238.5, 100.5), Nearby),
    Spawn::guard(point(242.5, 97.5), Nearby),
    Spawn::spitter(point(247.5, 99.5), Nearby),
    Spawn::spitter(point(250.5, 102.5), Nearby),
    Spawn::worker(point(237.5, 104.5), Nearby),
    Spawn::worker(point(240.5, 107.5), Nearby),
    Spawn::spitter(point(244.5, 106.5), Nearby),
    Spawn::spitter(point(248.5, 108.5), Nearby),
    Spawn::worker(point(231.5, 113.5), Nearby),
    Spawn::guard(point(237.5, 113.5), Nearby),
    Spawn::spitter(point(243.5, 115.5), Nearby),
    Spawn::spitter(point(248.5, 115.5), Nearby),
    Spawn::worker(point(235.5, 118.5), Nearby),
    Spawn::spitter(point(242.5, 120.5), Nearby),
];

const REINFORCEMENTS: &[Wave] = &[
    Wave {
        stand: point(145.5, 52.5),
        vents: &[
            point(145.5, 56.5),
            point(141.5, 52.5),
            point(149.5, 52.5),
            point(144.5, 48.5),
        ],
        count: 4,
        requires: Objective,
    },
    Wave {
        stand: point(123.5, 85.5),
        vents: &[
            point(119.5, 84.5),
            point(127.5, 84.5),
            point(123.5, 89.5),
            point(122.5, 81.5),
        ],
        count: 4,
        requires: Objective,
    },
    Wave {
        stand: point(88.5, 60.5),
        vents: &[
            point(84.5, 60.5),
            point(92.5, 60.5),
            point(88.5, 56.5),
            point(88.5, 64.5),
            point(91.5, 57.5),
        ],
        count: 5,
        requires: Objective,
    },
];

static GEOMETRY: Geometry = ancient_burrow::geometry(Chapter::VAULT,Geometry::flat()
    .floor_region((98,129,105,132),0.17)
    .floor_region((99,131,105,132),0.34)
    .ceiling_region((94,117,108,132),2.65)
    .floor_region((53,86,55,94),-0.16)
    .floor_region((53,88,55,92),-0.32)
    .ceiling_region((52,86,55,94),1.72)
    .floor_region((66, 19, 91, 36), 0.18)
    .floor_region((69, 24, 90, 31), 0.36)
    .floor_region((117, 24, 124, 35), 0.18)
    .floor_region((119, 28, 122, 33), 0.36)
    .ceiling_region((69, 118, 91, 131), 1.68)
    .ceiling_region((65, 88, 96, 106), 2.72)
    .ceiling_region((36, 93, 55, 109), 2.70)
    .ceiling_region((12, 58, 35, 80), 1.62)
    .ceiling_region((30, 24, 52, 43), 2.95)
    .ceiling_region((66, 19, 91, 38), 2.40)
    .ceiling_region((106, 17, 134, 39), 2.88)
    .ceiling_region((136, 50, 155, 69), 2.28)
    .ceiling_region((65, 55, 93, 71), 1.70)
    .ceiling_region((109, 77, 134, 96), 1.97)
    .ceiling_region((136, 106, 155, 118), 1.55));

pub const DEFINITION: MapDefinition = MapDefinition {
    map_extent: EXTENT,
    landmarks: &[
        Landmark { tile: (103, 130), label: "Pressure test bank" },
        Landmark { tile: (54, 88), label: "Condenser aisle" },
        Landmark {
            tile: (80, 125),
            label: "Inspection lift",
        },
        Landmark {
            tile: (80, 98),
            label: "Pump junction",
        },
        Landmark {
            tile: (46, 101),
            label: "Pump 01",
        },
        Landmark {
            tile: (24, 69),
            label: "Filter house",
        },
        Landmark {
            tile: (41, 33),
            label: "Pump 02",
        },
        Landmark {
            tile: (79, 28),
            label: "Control gallery",
        },
        Landmark {
            tile: (120, 31),
            label: "Control core",
        },
        Landmark {
            tile: (145, 60),
            label: "Pressure chamber",
        },
        Landmark {
            tile: (122, 87),
            label: "Collector",
        },
        Landmark {
            tile: (79, 63),
            label: "Dry sump",
        },
        Landmark {
            tile: (140, 101),
            label: "Flood lock",
        },
    ],
    geometry: &GEOMETRY,
    save_id: "signal-vault",
    title: "THE SIGNAL VAULT",
    score: music::Track::Vault,
    par: 270,
    tiles: TileSource::Text { source: include_str!("signal_vault.tiles"), fill: b'R' },
    entry: ENTRY,
    angle: -FRAC_PI_2,
    loadout,
    carry_min_cells: 0,
    radio: Some(radio),
    enemy_tactics: EnemyTactics::Tactical,
    spawns: &forward_route::spawns::<{ SPAWNS.len() + forward_route::wing(Chapter::Vault).count() }>(Chapter::Vault, SPAWNS),
    waves: REINFORCEMENTS,
    pickups: &forward_route::pickups::<{ SUPPLIES.len() + 2 + forward_route::wing(Chapter::Vault).supply_count() }>(Chapter::Vault, SUPPLIES),
    exit: Exit {
        door: Door::sliding(LEVER, EXIT, b'F'), lever: true,
        requires: Objective,


        required_label: "CONTROL CORE REQUIRED",
        status: "FLOOD LOCK",
        results: "TUNNELS SECURED",
    },
    update: None,
    secret_total: SECRETS.len(),
    secrets: SECRETS,
    burrow_mechanisms: false,
    shade: surfaces::light,
};

fn loadout(game: &mut Game) {
    game.loadout.grant(Tool::Resonator);
    game.loadout.tool = Tool::Resonator;
    game.loadout.ammo = 24;
    game.loadout.grant(Tool::Riveter);
    game.loadout.rivets = 12;
}

fn radio(g:&Game)->Option<RadioCue> {
    if let Some(t)=g.map_progress.exit_opened_at {
        return transmission(g.time-t,&[("VAULT","VAULT DISCONNECTED. LOCAL SPILLWAY CONTROL ONLY.")]);
    }
    if let Some(t)=g.objective_at {
        return transmission(g.time-t,&[("SABLE","FLOOR SHAKING. KEEP MOVING TO THE FLOOD LOCK."),
            ("CELINE","I CAN HEAR THE SURGE IN THE COUNCIL TREE ROOTS.")]);
    }
    transmission(g.time,&[("CELINE","THE BUREAU ORDERED OUR OWN PUMPS TO DROWN US."),
        ("SABLE","FOLLOW THE PUMPS TO CONTROL. PULL THE SIGNAL CORE.")])
}
