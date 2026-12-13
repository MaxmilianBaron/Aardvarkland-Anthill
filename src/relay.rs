use super::enemy_ai::EnemyTactics;
use super::*;
use Activation::*;
use PickupKind::*;

pub(super) mod surfaces;

const EXTENT: (usize, usize) = (81, 65);
pub const ENTRY: Point = point(15.5, 50.5);
pub const LEDGER: Point = point(64.5, 15.5);
pub const LEVER: (usize, usize) = (35, 57);
pub const TRANSMITTER_MARK: (i32, i32) = (35, 56);
pub const LEVER_APPROACH: Point = point(35.5, 56.5);
pub const EXIT_LANDING: Point = point(26.5, 58.5);
const EXIT_GATES: &[(usize, usize)] = &[(34, 54), (34, 55), (34, 56), (34, 57)];
pub const RETURN_GATES: &[(usize, usize)] = &[(67, 28), (68, 28), (69, 28)];
pub const BRIDGE_APPROACH: Point = point(68.5, 27.5);
pub const BRIDGE: Point = point(68.5, 33.5);
pub const LISTENING_PANEL: (usize, usize) = (14, 19);
pub const INSULATOR_PANEL: (usize, usize) = (48, 54);
pub const DEAD_DROP_PANEL: (usize, usize) = (70, 15);
pub const PANEL_APPROACH: [Point; 3] = [point(15.5, 19.5), point(48.5, 53.5), point(69.5, 15.5)];
pub const LISTENING_AID: Point = point(10.5, 19.5);
pub const LISTENING_CELLS: Point = point(9.5, 17.5);
pub const CACHE_ARMOR: Point = point(49.5, 59.5);
pub const DROP_RIVETS: Point = point(74.5, 14.5);
pub const DROP_ARMOR: Point = point(76.5, 15.5);
pub const FRONT_LANE: Point = point(35.5, 20.5);
pub const FLANK_LANE: Point = point(43.5, 31.5);

const SECRETS: &[Secret] = &[
    Secret {
        name: "ELARAS LISTENING POST",
        door: Door::secret(&[(14, 18), LISTENING_PANEL, (14, 20)], b'1'), discovery: &[LISTENING_AID],
    },
    Secret {
        name: "INSULATOR CACHE",
        door: Door::secret(&[(47, 54), INSULATOR_PANEL, (49, 54)], b'2'), discovery: &[CACHE_ARMOR],
    },
    Secret {
        name: "BUREAU DEAD DROP",
        door: Door::secret(&[(70, 14), DEAD_DROP_PANEL, (70, 16)], b'3'), discovery: &[DROP_RIVETS],
    },
];

const MAIN_SUPPLIES: &[Pickup] = &[
    Pickup::new(point(7.5, 42.5), FirstAid(30), 0.53, 0.58),
    Pickup::new(point(16.5, 48.5), Cells(32), 0.57, 0.65),
    Pickup::new(point(7.5, 30.5), RiveterAmmo(10), 0.60, 0.58),
    Pickup::new(point(35.5, 21.5), Vest(35), 0.62, 0.58),
    Pickup::new(point(43.5, 30.5), FirstAid(35), 0.53, 0.58),
    Pickup::new(point(52.5, 23.5), Cells(28), 0.57, 0.58),
    Pickup::new(point(61.5, 17.5), Cells(18), 0.57, 0.58),
    Pickup::new(LEDGER, ObjectiveItem(MissionItem::RelayLedger), 0.73, 0.64),
    Pickup::new(point(68.5, 30.5), FirstAid(38), 0.53, 0.58),
    Pickup::new(point(29.5, 59.5), Cells(8), 0.57, 0.58),
    Pickup::new(LISTENING_AID, FirstAid(32), 0.53, 0.58),
    Pickup::new(LISTENING_CELLS, Backpack, 0.57, 0.58),
    Pickup::new(CACHE_ARMOR, Vest(70), 0.62, 0.58),
    Pickup::new(DROP_RIVETS, Rivets(18), 0.60, 0.58),
    Pickup::new(DROP_ARMOR, Vest(60), 0.62, 0.58),
];

pub const PATROLS: [(Point, Point, std::ops::Range<usize>); 6] = [
    (point(22.5, 24.5), point(20.5, 23.5), 15..22),
    (point(35.5, 24.5), point(36.5, 26.5), 22..29),
    (point(46.5, 47.5), point(45.5, 46.5), 29..36),
    (point(59.5, 17.5), point(60.5, 15.5), 36..43),
    (point(67.5, 35.5), point(66.5, 36.5), 43..51),
    (point(65.5, 47.5), point(56.5, 46.5), 51..58),
];

const SUPPLY_COUNT: usize = MAIN_SUPPLIES.len() + 2 * PATROLS.len();
const fn supplies() -> [Pickup; SUPPLY_COUNT] {
    let mut result = [MAIN_SUPPLIES[0]; SUPPLY_COUNT];
    let mut i = 0;
    while i < MAIN_SUPPLIES.len() {
        result[i] = MAIN_SUPPLIES[i];
        i += 1;
    }
    let mut group = 0;
    while group < PATROLS.len() {
        let (ammo, aid, _) = &PATROLS[group];
        let kind = if matches!(group, 3 | 5) {
            Rivets(16)
        } else {
            Cells(30)
        };
        result[i] = Pickup::new(*ammo, kind, 0.56, 0.57);
        result[i + 1] = Pickup::new(*aid, FirstAid(38), 0.53, 0.58);
        group += 1;
        i += 2;
    }
    result
}
pub const SUPPLIES: &[Pickup] = &supplies();

pub fn layout() -> Map {
    Chapter::RELAY.layout()
}

const SPAWNS: &[Spawn] = &[
    Spawn::worker(point(3.5, 46.5), Always),
    Spawn::warden(point(42.5, 22.5), Always),
    Spawn::spitter(point(47.5, 20.5), Always),
    Spawn::guard(point(27.5, 39.5), Always),
    Spawn::worker(point(46.5, 42.5), Always),
    Spawn::spitter(point(57.5, 22.5), Always),
    Spawn::worker(point(75.5, 16.5), Always),
    Spawn::warden(point(61.5, 16.5), Always),
    Spawn::worker(point(64.5, 18.5), Always),
    Spawn::warden(point(68.5, 29.5), Objective),
    Spawn::spitter(point(70.5, 35.5), Objective),
    Spawn::worker(point(64.5, 37.5), Objective),
    Spawn::guard(point(34.5, 87.5), ExitOpen),
    Spawn::worker(point(36.5, 19.5), Always),
    Spawn::guard(point(47.5, 30.5), Always),
    Spawn::spitter(point(6.5, 32.5), Nearby),
    Spawn::worker(point(23.5, 25.5), Nearby),
    Spawn::worker(point(19.5, 22.5), Nearby),
    Spawn::spitter(point(22.5, 18.5), Nearby),
    Spawn::guard(point(20.5, 17.5), Nearby),
    Spawn::spitter(point(24.5, 16.5), Nearby),
    Spawn::worker(point(24.5, 20.5), Nearby),
    Spawn::worker(point(34.5, 23.5), Nearby),
    Spawn::spitter(point(34.5, 27.5), Nearby),
    Spawn::worker(point(35.5, 25.5), Nearby),
    Spawn::worker(point(37.5, 26.5), Nearby),
    Spawn::guard(point(38.5, 29.5), Buried),
    Spawn::spitter(point(42.5, 26.5), Nearby),
    Spawn::spitter(point(45.5, 23.5), Nearby),
    Spawn::worker(point(37.5, 46.5), Buried),
    Spawn::worker(point(39.5, 45.5), Nearby),
    Spawn::worker(point(44.5, 44.5), Nearby),
    Spawn::spitter(point(46.5, 46.5), Nearby),
    Spawn::guard(point(48.5, 48.5), Nearby),
    Spawn::worker(point(43.5, 49.5), Nearby),
    Spawn::worker(point(42.5, 51.5), Nearby),
    Spawn::spitter(point(57.5, 20.5), Nearby),
    Spawn::worker(point(59.5, 19.5), Nearby),
    Spawn::worker(point(61.5, 14.5), Nearby),
    Spawn::spitter(point(63.5, 13.5), Nearby),
    Spawn::guard(point(65.5, 14.5), Nearby),
    Spawn::spitter(point(66.5, 13.5), Nearby),
    Spawn::worker(point(66.5, 18.5), Nearby),
    Spawn::worker(point(69.5, 30.5), Nearby),
    Spawn::spitter(point(68.5, 32.5), Nearby),
    Spawn::worker(point(62.5, 34.5), Nearby),
    Spawn::worker(point(64.5, 34.5), Nearby),
    Spawn::guard(point(65.5, 36.5), Nearby),
    Spawn::spitter(point(68.5, 38.5), Nearby),
    Spawn::worker(point(71.5, 37.5), Nearby),
    Spawn::worker(point(72.5, 34.5), Buried),
    Spawn::worker(point(57.5, 38.5), Nearby),
    Spawn::spitter(point(56.5, 42.5), Nearby),
    Spawn::worker(point(57.5, 45.5), Nearby),
    Spawn::worker(point(65.5, 44.5), Nearby),
    Spawn::guard(point(55.5, 51.5), Nearby),
    Spawn::spitter(point(49.5, 50.5), Buried),
    Spawn::spitter(point(45.5, 50.5), Nearby),
    // Defenders of the new upper and lower routes.
    Spawn::spitter(point(55.5, 83.5), Nearby),
    Spawn::spitter(point(59.5, 81.5), Nearby),
    Spawn::spitter(point(64.5, 84.5), Nearby),
    Spawn::guard(point(70.5, 84.5), Nearby),
    Spawn::spitter(point(58.5, 87.5), Nearby),
    Spawn::spitter(point(71.5, 85.5), Nearby),
    Spawn::spitter(point(66.5, 88.5), Nearby),
    Spawn::worker(point(70.5, 90.5), Nearby),
    Spawn::spitter(point(57.5, 92.5), Nearby),
    Spawn::spitter(point(60.5, 94.5), Nearby),
    Spawn::spitter(point(64.5, 94.5), Nearby),
    Spawn::worker(point(67.5, 95.5), Nearby),
    Spawn::spitter(point(70.5, 95.5), Nearby),
    Spawn::spitter(point(58.5, 98.5), Nearby),
    Spawn::spitter(point(64.5, 99.5), Nearby),
];

static GEOMETRY: Geometry = ancient_burrow::geometry(Chapter::RELAY,Geometry::flat()
    .ceiling_region((5,24,20,33),1.79)
    .floor_region((5,41,9,43),0.18)
    .floor_region((5,41,9,41),0.34)
    .ceiling_region((2,41,9,55),2.32)
    .floor_region((52,30,53,35),-0.15)
    .ceiling_region((51,29,54,36),1.04)
    .floor_region((16, 13, 28, 21), 0.18)
    .floor_region((17, 15, 25, 19), 0.36)
    .floor_region((67, 23, 70, 30), 0.18)
    .ceiling_region((16, 13, 28, 24), 1.85)
    .ceiling_region((33, 17, 51, 32), 2.72)
    .ceiling_region((39, 44, 55, 51), 1.42)
    .ceiling_region((58, 12, 69, 20), 2.16)
    .ceiling_region((59, 33, 73, 39), 2.2)
    .ceiling_region((24, 55, 33, 60), 1.92));

pub const DEFINITION: MapDefinition = MapDefinition {
    map_extent: EXTENT,
    landmarks: &[
        Landmark { tile: (7, 30), label: "Insulator bypass" },
        Landmark { tile: (7, 42), label: "Wire tapping room" },
        Landmark { tile: (53, 32), label: "Cable duct" },
        Landmark {
            tile: (15, 50),
            label: "Antenna foot",
        },
        Landmark {
            tile: (27, 39),
            label: "Junction",
        },
        Landmark {
            tile: (21, 19),
            label: "Listening gallery",
        },
        Landmark {
            tile: (41, 24),
            label: "Antenna hall",
        },
        Landmark {
            tile: (64, 16),
            label: "Archive",
        },
        Landmark {
            tile: (66, 36),
            label: "Service bridge",
        },
        Landmark {
            tile: (47, 47),
            label: "Cable shaft",
        },
        Landmark {
            tile: TRANSMITTER_MARK,
            label: "Transmitter",
        },
        Landmark {
            tile: (28, 57),
            label: "Vault lift",
        },
    ],
    geometry: &GEOMETRY,
    save_id: "relay",
    title: "THE ECHO RELAY",
    score: music::Track::Relay,
    par: 150,
    tiles: TileSource::Text { source: include_str!("relay.tiles"), fill: b'R' },
    entry: ENTRY,
    angle: -FRAC_PI_2,
    loadout,
    carry_min_cells: 0,
    radio: Some(radio),
    enemy_tactics: EnemyTactics::Tactical,
    spawns: &forward_route::spawns::<{ SPAWNS.len() + forward_route::wing(Chapter::Relay).count() }>(Chapter::Relay, SPAWNS),
    waves: &[],
    pickups: &forward_route::pickups::<{ SUPPLIES.len() + 2 + forward_route::wing(Chapter::Relay).supply_count() }>(Chapter::Relay, SUPPLIES),
    exit: Exit {
        door: Door::sliding(LEVER, EXIT_GATES, b'F'), lever: true,
        requires: Objective,


        required_label: "RELAY LEDGER REQUIRED",
        status: "RELAY LIFT",
        results: "SIGNAL RESTORED",
    },
    update: None,
    secret_total: SECRETS.len(),
    secrets: SECRETS,
    burrow_mechanisms: false,
    shade: surfaces::light,
};

fn loadout(g: &mut Game) {
    g.loadout.grant(Tool::Resonator);
    g.loadout.tool = Tool::Resonator;
    g.loadout.ammo = 30;
    g.loadout.grant(Tool::Riveter);
    g.loadout.rivets = 8;
}

fn radio(g:&Game)->Option<RadioCue> {
    if let Some(t)=g.map_progress.relay_sent_at {
        let age=g.time-t;
        let mut cue=transmission(age,&[("CELINE","I HAVE THEIR FLOOD ORDERS. SENDING THEM ABOVE."),
            ("SABLE","THE LIFT IS LIVE. FOLLOW THE LINE TO THE VAULT.")])?;
        if (0.35..1.15).contains(&age) { cue.portrait=PortraitCue::Relief; }
        return Some(cue);
    }
    if let Some(t)=g.objective_at {
        return transmission(g.time-t,&[("RELAY","GRUMPH'S SEAL ON THE ORDERS. SEND THE LEDGER."),
            ("CELINE","USE THE LIFT PANEL. I CAN COPY IT FROM HERE.")]);
    }
    transmission(g.time,&[("CELINE","THIS WAS ELARA'S LISTENING POST. THE WIRE IS WARM."),
        ("MILO","FOLLOW ELARA'S CABLE TO THE LEDGER ARCHIVE.")])
}
