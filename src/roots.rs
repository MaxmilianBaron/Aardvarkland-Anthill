use super::enemy_ai::EnemyTactics;
use super::*;
use Activation::*;
use PickupKind::*;

pub(super) mod surfaces;

const EXTENT: (usize, usize) = (85, 67);
pub const ENTRY: Point = point(70.5, 53.5);
pub const REPEATER_RACK: Point = point(33.5, 47.5);
pub const HEAL: Point = point(60.5, 62.5);
pub const CELLS: Point = point(66.5, 48.5);
pub const RIVETS: Point = point(41.5, 47.5);
pub const SEED: Point = point(53.5, 14.5);
pub const ANCESTOR_CELLS: Point = point(56.5,4.5);
pub const SEED_GATE: (usize, usize) = (55, 35);
pub const SHORTCUT_GATES: &[(usize, usize)] = &[(54, 35), SEED_GATE, (56, 35)];
pub const SHORTCUT_APPROACH: Point = point(55.5, 34.45);
pub const SHORTCUT_RETURN: Point = point(55.5, 37.5);
pub const COUNCIL_TREE: (usize,usize) = (55,44);
pub const HOLLOW_PANEL: (usize, usize) = (12, 32);
pub const SAP_PANEL: (usize, usize) = (23, 16);
pub const SURVEY_PANEL: (usize, usize) = (39, 59);
pub const BONUS_PANEL: (usize, usize) = (71, 28);
pub const LOST_SURVEY_PANEL: (usize, usize) = (82, 27);

pub fn is_survey_exit(tile: (usize, usize)) -> bool {
    linear_campaign::reference_fixtures() && (tile == LOST_SURVEY_PANEL || tile == forward_route::SURVEY_BRANCH)
}
pub const LOST_SURVEY_SECRET: usize = Secret::index_of_material(SECRETS, GLOWHEART_VAULT_MATERIAL);
const GLOWHEART_VAULT_MATERIAL: u8 = b'4';
pub const SURVEY_ENTRANCE: Point = point(81.5, 27.5);
pub const HOLLOW_ARMOR: Point = point(9.5, 32.5);
pub const SAP_CELLS: Point = point(18.5, 16.5);
pub const SURVEY_RIVETS: Point = point(43.5, 60.5);
pub const BONUS_ARMOR: Point = point(77.5, 27.5);
pub const BONUS_AID: Point = point(78.5, 29.5);
pub const SECRET_APPROACH: [Point; 4] = [
    point(13.45, 32.5),
    point(24.45, 16.5),
    point(38.45, 59.5),
    point(70.45, 28.5),
];
pub const LEVER: (usize, usize) = (28, 54);
pub const LEVER_APPROACH: Point = point(29.5, 54.5);
pub const EXIT_LANDING: Point = point(20.5, 60.5);
const EXIT_GATES: &[(usize, usize)] = &[(28, 55), (28, 56), (28, 57), (28, 58)];

const SECRETS: &[Secret] = &[
    Secret {
        name: "BARK HOLLOW",
        door: Door::secret(&[(12, 31), HOLLOW_PANEL, (12, 33)], b'1'), discovery: &[HOLLOW_ARMOR],
    },
    Secret {
        name: "SAP RESERVOIR",
        door: Door::secret(&[(23, 15), SAP_PANEL, (23, 17)], b'2'), discovery: &[SAP_CELLS],
    },
    Secret {
        name: "SURVEYOR CACHE",
        door: Door::secret(&[(39, 58), SURVEY_PANEL, (39, 60)], b'3'), discovery: &[SURVEY_RIVETS],
    },
    Secret {
        name: "GLOWHEART VAULT",
        door: Door::secret(&[(71, 27), BONUS_PANEL, (71, 29)], GLOWHEART_VAULT_MATERIAL), discovery: &[BONUS_ARMOR],
    },
];

const MAIN_SUPPLIES: &[Pickup] = &[
    Pickup::new(point(61.5, 46.5), Armor(30), 0.62, 0.58),
    Pickup::new(point(47.5, 44.5), Cells(20), 0.57, 0.58),
    Pickup::new(point(33.5, 51.5), FirstAid(30), 0.53, 0.58),
    Pickup::new(point(21.5, 35.5), Cells(12), 0.57, 0.58),
    Pickup::new(point(23.5, 61.5), FirstAid(25), 0.53, 0.58),
    Pickup::new(HEAL, FirstAid(30), 0.53, 0.58),
    Pickup::new(CELLS, Cells(32), 0.59, 0.60),
    Pickup::new(RIVETS, RiveterAmmo(6), 0.60, 0.60),
    Pickup::new(SEED, ObjectiveItem(MissionItem::RootSeed), 0.73, 0.64),
    Pickup::new(HOLLOW_ARMOR, Vest(45), 0.62, 0.58),
    Pickup::new(SAP_CELLS, Backpack, 0.57, 0.58),
    Pickup::new(SURVEY_RIVETS, Rivets(9), 0.60, 0.58),
    Pickup::new(BONUS_ARMOR, Vest(65), 0.62, 0.58),
    Pickup::new(BONUS_AID, FirstAid(30), 0.53, 0.58),
    Pickup::new(ANCESTOR_CELLS,Cells(16),0.57,0.58),
];

pub const PATROLS: [(Point, Point, std::ops::Range<usize>); 8] = [
    (point(58.5, 46.5), point(58.5, 45.5), 16..24),
    (point(34.5, 49.5), point(35.5, 48.5), 24..32),
    (point(19.5, 34.5), point(20.5, 33.5), 32..40),
    (point(36.5, 5.5), point(30.5, 19.5), 40..48),
    (point(39.5, 18.5), point(40.5, 17.5), 48..56),
    (point(50.5, 14.5), point(49.5, 14.5), 56..64),
    (point(63.5, 27.5), point(64.5, 28.5), 64..72),
    (point(62.5, 31.5), point(62.5, 30.5), 72..78),
];

const SUPPLY_COUNT:usize=MAIN_SUPPLIES.len()+2*PATROLS.len()+1;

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
        let kind = if matches!(group, 1 | 3 | 5 | 7) {
            Cells(29)
        } else {
            Rivets(16)
        };
        result[i] = Pickup::new(*ammo, kind, 0.55, 0.54);
        result[i + 1] = Pickup::new(*aid, FirstAid(36), 0.52, 0.54);
        group += 1;
        i += 2;
    }
    result[i] = Pickup::new(REPEATER_RACK, Repeater(32), 0.76, 0.60);
    result
}

pub const SUPPLIES: &[Pickup] = &supplies();

pub fn layout() -> Map {
    Chapter::ROOTS.layout()
}

const SPAWNS: &[Spawn] = &[
    Spawn::worker(point(64.5, 60.5), Always),
    Spawn::spitter(point(54.5, 40.5), Always),
    Spawn::guard(point(51.5, 44.5), Always),
    Spawn::spitter(point(21.5, 30.5), Always),
    Spawn::worker(point(48.5, 13.5), Always),
    Spawn::worker(point(59.5, 45.5), Always),
    Spawn::guard(point(62.5, 47.5), Always),
    Spawn::worker(point(35.5, 46.5), Always),
    Spawn::guard(point(33.5, 49.5), Always),
    Spawn::worker(point(20.5, 80.5), ExitOpen),
    Spawn::guard(point(40.5, 83.5), ExitOpen),
    Spawn::guard(point(55.5, 33.5), Objective),
    Spawn::worker(point(56.5, 34.5), Objective),
    Spawn::spitter(point(79.5, 25.5), Always),
    Spawn::worker(point(61.5, 6.5), Always),
    Spawn::guard(point(62.5, 23.5), Always),
    // Encounter 1.
    Spawn::spitter(point(57.5, 43.5), Nearby),
    Spawn::worker(point(55.5, 41.5), Nearby),
    Spawn::worker(point(53.5, 40.5), Buried),
    Spawn::worker(point(52.5, 43.5), Nearby),
    Spawn::spitter(point(51.5, 45.5), Nearby),
    Spawn::worker(point(50.5, 47.5), Nearby),
    Spawn::guard(point(53.5, 47.5), Nearby),
    Spawn::worker(point(54.5, 48.5), Nearby),
    // Encounter 2.
    Spawn::spitter(point(40.5, 48.5), Nearby),
    Spawn::worker(point(38.5, 46.5), Nearby),
    Spawn::worker(point(36.5, 48.5), Nearby),
    Spawn::spitter(point(34.5, 46.5), Nearby),
    Spawn::worker(point(31.5, 48.5), Nearby),
    Spawn::worker(point(28.5, 50.5), Nearby),
    Spawn::guard(point(32.5, 52.5), Nearby),
    Spawn::spitter(point(30.5, 49.5), Nearby),
    // Encounter 3.
    Spawn::spitter(point(21.5, 37.5), Nearby),
    Spawn::worker(point(18.5, 38.5), Nearby),
    Spawn::worker(point(19.5, 36.5), Buried),
    Spawn::worker(point(17.5, 34.5), Nearby),
    Spawn::spitter(point(16.5, 31.5), Nearby),
    Spawn::worker(point(20.5, 31.5), Nearby),
    Spawn::guard(point(22.5, 30.5), Nearby),
    Spawn::worker(point(21.5, 25.5), Nearby),
    // Encounter 4.
    Spawn::spitter(point(25.5, 20.5), Nearby),
    Spawn::worker(point(27.5, 21.5), Nearby),
    Spawn::worker(point(29.5, 18.5), Nearby),
    Spawn::spitter(point(28.5, 14.5), Nearby),
    Spawn::worker(point(30.5, 14.5), Nearby),
    Spawn::worker(point(31.5, 16.5), Nearby),
    Spawn::guard(point(34.5, 16.5), Nearby),
    Spawn::spitter(point(33.5, 13.5), Nearby),
    // Encounter 5.
    Spawn::spitter(point(34.5, 5.5), Nearby),
    Spawn::worker(point(41.5, 19.5), Nearby),
    Spawn::worker(point(39.5, 21.5), Nearby),
    Spawn::spitter(point(37.5, 23.5), Nearby),
    Spawn::worker(point(34.5, 22.5), Nearby),
    Spawn::worker(point(35.5, 21.5), Nearby),
    Spawn::guard(point(36.5, 15.5), Buried),
    Spawn::spitter(point(40.5, 15.5), Nearby),
    // Encounter 6.
    Spawn::worker(point(42.5, 14.5), Nearby),
    Spawn::worker(point(44.5, 13.5), Nearby),
    Spawn::spitter(point(46.5, 13.5), Nearby),
    Spawn::worker(point(48.5, 15.5), Nearby),
    Spawn::worker(point(50.5, 16.5), Nearby),
    Spawn::spitter(point(52.5, 13.5), Nearby),
    Spawn::guard(point(54.5, 12.5), Nearby),
    Spawn::spitter(point(57.5, 14.5), Nearby),
    // Encounter 7.
    Spawn::worker(point(58.5, 16.5), Nearby),
    Spawn::worker(point(60.5, 18.5), Nearby),
    Spawn::worker(point(61.5, 20.5), Buried),
    Spawn::spitter(point(62.5, 22.5), Nearby),
    Spawn::worker(point(63.5, 24.5), Nearby),
    Spawn::worker(point(62.5, 26.5), Nearby),
    Spawn::guard(point(65.5, 27.5), Nearby),
    Spawn::spitter(point(67.5, 28.5), Nearby),
    // Encounter 8.
    Spawn::worker(point(66.5, 30.5), Nearby),
    Spawn::worker(point(67.5, 32.5), Nearby),
    Spawn::spitter(point(65.5, 31.5), Nearby),
    Spawn::worker(point(63.5, 32.5), Nearby),
    Spawn::worker(point(60.5, 31.5), Nearby),
    Spawn::spitter(point(59.5, 30.5), Nearby),
    // Defenders of the new upper and lower routes.
    Spawn::spitter(point(54.5, 73.5), Nearby),
    Spawn::spitter(point(57.5, 74.5), Nearby),
    Spawn::spitter(point(61.5, 75.5), Nearby),
    Spawn::guard(point(64.5, 74.5), Nearby),
    Spawn::spitter(point(68.5, 75.5), Nearby),
    Spawn::spitter(point(70.5, 76.5), Nearby),
    Spawn::spitter(point(57.5, 82.5), Nearby),
    Spawn::worker(point(60.5, 82.5), Nearby),
    Spawn::spitter(point(64.5, 81.5), Nearby),
    Spawn::spitter(point(69.5, 83.5), Nearby),
    Spawn::spitter(point(70.5, 86.5), Nearby),
    Spawn::worker(point(50.5, 84.5), Nearby),
    Spawn::spitter(point(53.5, 84.5), Nearby),
    Spawn::spitter(point(59.5, 85.5), Nearby),
    Spawn::spitter(point(62.5, 86.5), Nearby),
    Spawn::worker(point(65.5, 86.5), Nearby),
    Spawn::spitter(point(68.5, 89.5), Nearby),
    Spawn::spitter(point(55.5, 91.5), Nearby),
    Spawn::spitter(point(61.5, 90.5), Nearby),
    Spawn::worker(point(64.5, 91.5), Nearby),
];

static GEOMETRY: Geometry = ancient_burrow::geometry(Chapter::ROOTS,Geometry::flat()
    .ceiling_region((48,3,62,9),2.52)
    .floor_region((55,59,64,62),-0.18)
    .floor_region((57,63,62,64),-0.34)
    .ceiling_region((55,53,64,64),2.18)
    .floor_region((13,36,14,42),0.16)
    .floor_region((13,38,14,40),0.32)
    .ceiling_region((12,35,16,43),1.62)
    .ceiling_region((66, 49, 74, 58), 1.25)
    .ceiling_region((44, 40, 59, 48), 2.65)
    .ceiling_region((26, 45, 38, 53), 1.83)
    .ceiling_region((15, 29, 24, 39), 2.05)
    .ceiling_region((25, 12, 42, 23), 2.85)
    .floor_region((51, 11, 56, 16), 0.18)
    .floor_region((53, 12, 54, 14), 0.36)
    .ceiling_region((47, 10, 60, 18), 2.22)
    .ceiling_region((53, 34, 57, 38), 1.15)
    .ceiling_region((59, 26, 69, 32), 1.87)
    .ceiling_region((73, 23, 81, 30), 1.74));

pub const DEFINITION: MapDefinition = MapDefinition {
    map_extent: EXTENT,
    landmarks: &[
        Landmark { tile: (56, 4), label: "Ancestor gallery" },
        Landmark { tile: (60, 62), label: "Root nursery" },
        Landmark { tile: (14, 41), label: "Dry root shelf" },
        Landmark {
            tile: (55, 43),
            label: "Council Tree",
        },
        Landmark {
            tile: (33, 47),
            label: "Survey gun rack",
        },
        Landmark {
            tile: (20, 33),
            label: "Resin Spring",
        },
        Landmark {
            tile: (34, 17),
            label: "Root Crown",
        },
        Landmark {
            tile: (53, 14),
            label: "Seed Cradle",
        },
        Landmark {
            tile: (64, 29),
            label: "Split Weir",
        },
        Landmark {
            tile: (22, 58),
            label: "Root Seal",
        },
    ],
    geometry: &GEOMETRY,
    save_id: "roots",
    title: "WHISPERING ROOTS",
    score: music::Track::Roots,
    par: 165,
    tiles: TileSource::Text { source: include_str!("roots.tiles"), fill: b'Z' },
    entry: ENTRY,
    angle: -FRAC_PI_2,
    loadout,
    carry_min_cells: 0,
    radio: Some(radio),
    enemy_tactics: EnemyTactics::Tactical,
    spawns: &forward_route::spawns::<{ SPAWNS.len() + forward_route::wing(Chapter::Roots).count() }>(Chapter::Roots, SPAWNS),
    waves: &[],
    pickups: &forward_route::pickups::<{ SUPPLIES.len() + 2 + forward_route::wing(Chapter::Roots).supply_count() }>(Chapter::Roots, SUPPLIES),
    exit: Exit {
        door: Door::sliding(LEVER, EXIT_GATES, b'F'), lever: true,
        requires: Objective,


        required_label: "ROOT SEED REQUIRED",
        status: "ROOT SEAL",
        results: "ROOT SEAL OPEN",
    },
    update: None,
    secret_total: SECRETS.len(),
    secrets: SECRETS,
    burrow_mechanisms: false,
    shade: surfaces::light,
};

fn radio(g:&Game)->Option<RadioCue> {
    if let Some(t)=g.objective_at {
        return transmission(g.time-t,&[
            ("CELINE","ELARA HEARD OUR ANCESTORS THROUGH THESE ROOTS."),
            ("SABLE","THE SEED OPENS THE SHORTCUT BACK TO THE COUNCIL TREE.")]);
    }
    transmission(g.time,&[("CELINE","ELARA WENT BACK TO SURVEY. SHE NEVER CAME HOME."),
        ("SABLE","AT THE COUNCIL TREE, TAKE THE NURSERY PATH.")])
}

fn loadout(g: &mut Game) {
    g.loadout.grant(Tool::Resonator);
    g.loadout.tool = Tool::Resonator;
    g.loadout.ammo = 18;
    g.loadout.grant(Tool::Riveter);
    g.loadout.rivets = 8;
}

pub fn secret_bark(material: u8, u: f32, v: f32, depth: f32) -> u32 {
    let edge = u.min(1.0 - u).min(v).min(1.0 - v);
    let seam = (u - 0.69 - (v * 8.0).sin() * 0.03).abs();
    if edge > 0.08 && v > 0.35 && v < 0.67 && seam < 0.012 {
        return if material == b'4' { 0x4ab19e } else { 0x706a44 };
    }
    bark(u, v, depth + if edge < 0.035 { 3.0 } else { 0.0 })
}

pub fn bark(u: f32, v: f32, depth: f32) -> u32 {
    const SIZE: usize = 128;
    static BARK: std::sync::OnceLock<Vec<u32>> = std::sync::OnceLock::new();
    let texture = BARK.get_or_init(|| {
        (0..SIZE * SIZE)
            .map(|pixel| {
                paint_bark(
                    (pixel % SIZE) as f32 / SIZE as f32,
                    (pixel / SIZE) as f32 / SIZE as f32,
                )
            })
            .collect()
    });
    let coordinate = |value: f32| ((value * SIZE as f32) as usize).min(SIZE - 1);
    let color = texture[coordinate(v) * SIZE + coordinate(u)];
    let light = (1.06 / (1.0 + depth * 0.11)).clamp(0.36, 1.0);
    let channel = |shift: u32| (((color >> shift) & 255) as f32 * light) as u32;
    rgb(channel(16), channel(8), channel(0))
}

fn paint_bark(u: f32, v: f32) -> u32 {
    let bend = (v * 6.5 + u * 7.0).sin() * 0.62 + (v * 20.0 + u * 22.0).sin() * 0.17;
    let field = u * 13.0 + bend;
    let grain = field.rem_euclid(1.0);
    let fiber = (1.0 - (grain - 0.59).abs() * 3.2).max(0.0);
    let striation = (field * 17.0 + (v * 44.0).sin() * 0.9).sin() * 5.0;
    let knot = (u * 17.0 + v * 8.5 + (v * 16.0).sin()).cos() * (v * 17.0 - u * 4.0).sin();
    let moss = (knot + 0.12).max(0.0) * 23.0;
    let grain_noise = ((u * 131.0) as u32).wrapping_mul(0x9e3779b1)
        ^ ((v * 139.0) as u32).wrapping_mul(0x85ebca77);
    let detail = ((grain_noise >> 9) & 7) as f32 - 3.0;
    let ridge = if grain < 0.096 { -16.0 } else { fiber * 27.0 };
    let luma = ridge + striation + detail + 6.0 * knot;
    let channel = |base: f32| (base + luma).clamp(0.0, 255.0) as u32;
    rgb(
        channel(63.0 - moss * 0.22),
        channel(47.0 + moss),
        channel(35.0 + moss * 0.30),
    )
}
