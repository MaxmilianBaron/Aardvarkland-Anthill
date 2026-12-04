use super::*;
use enemy_ai::EnemyTactics;
use Activation::*;
use PickupKind::*;

pub const ENTRY: Point = point(31.5, 43.5);
pub const CORE: Point = point(54.5, 27.5);
pub const LEVER: (usize, usize) = (30, 6);
const EXIT: &[(usize, usize)] = &[(32, 6), (33, 6), (34, 6)];
pub const PANELS: [(usize, usize); 5] = [(4, 36), (4, 26), (12, 5), (58, 12), (59, 38)];
pub const CACHES: [Point; 5] = [
    point(3.5, 36.5), point(3.5, 26.5), point(12.5, 4.5), point(59.5, 12.5), point(60.5, 38.5),
];

const SECRETS: &[Secret] = &[
    Secret { name: "PUMP SERVICE CACHE", material: b'1', doors: &[PANELS[0]], discovery: &[CACHES[0]] },
    Secret { name: "SURVEYOR NOOK", material: b'2', doors: &[PANELS[1]], discovery: &[CACHES[1]] },
    Secret { name: "EMERGENCY SHELTER", material: b'3', doors: &[PANELS[2]], discovery: &[CACHES[2]] },
    Secret { name: "COURIER LOCKER", material: b'2', doors: &[PANELS[3]], discovery: &[CACHES[3]] },
    Secret { name: "SUMP MAINTENANCE BAY", material: b'1', doors: &[PANELS[4]], discovery: &[CACHES[4]] },
];

pub const SUPPLIES: &[Pickup] = &[
    Pickup::new(point(31.5, 42.5), Cells(24), 0.53, 0.58),
    Pickup::new(point(29.5, 42.5), Rivets(14), 0.60, 0.58),
    Pickup::new(point(22.5, 39.5), FirstAid(30), 0.53, 0.58),
    Pickup::new(point(16.5, 38.5), Rivets(16), 0.60, 0.58),
    Pickup::new(point(9.5, 32.5), FirstAid(35), 0.53, 0.58),
    Pickup::new(point(8.5, 29.5), Cells(18), 0.53, 0.58),
    Pickup::new(point(12.5, 23.5), Rivets(17), 0.60, 0.58),
    Pickup::new(point(14.5, 19.5), FirstAid(45), 0.53, 0.58),
    Pickup::new(point(15.5, 16.5), Rivets(18), 0.60, 0.58),
    Pickup::new(point(9.5, 8.5), Cells(22), 0.53, 0.58),
    Pickup::new(point(21.5, 12.5), FirstAid(40), 0.53, 0.58),
    Pickup::new(point(29.5, 12.5), Rivets(18), 0.60, 0.58),
    Pickup::new(point(37.5, 11.5), Vest(40), 0.62, 0.58),
    Pickup::new(point(43.5, 12.5), Cells(20), 0.53, 0.58),
    Pickup::new(point(49.5, 14.5), Rivets(18), 0.60, 0.58),
    Pickup::new(point(51.5, 19.5), FirstAid(45), 0.53, 0.58),
    Pickup::new(point(46.5, 24.5), Rivets(18), 0.60, 0.58),
    Pickup::new(point(51.5, 31.5), FirstAid(40), 0.53, 0.58),
    Pickup::new(point(54.5, 36.5), Rivets(16), 0.60, 0.58),
    Pickup::new(point(43.5, 39.5), Cells(20), 0.53, 0.58),
    Pickup::new(point(55.5, 27.5), FirstAid(45), 0.53, 0.58),
    Pickup::new(CORE, ObjectiveItem, 0.73, 0.64),
    Pickup::new(point(41.5, 11.5), Rivets(18), 0.60, 0.58),
    Pickup::new(point(32.5, 8.5), FirstAid(40), 0.53, 0.58),
    Pickup::new(CACHES[0], Vest(55), 0.62, 0.58),
    Pickup::new(CACHES[1], Rivets(12), 0.60, 0.58),
    Pickup::new(CACHES[2], FirstAid(40), 0.53, 0.58),
    Pickup::new(CACHES[3], Rivets(14), 0.60, 0.58),
    Pickup::new(CACHES[4], Vest(60), 0.62, 0.58),
    Pickup::new(point(30.5, 7.5), FirstAid(35), 0.53, 0.58),
    Pickup::new(point(34.5, 7.5), Vest(40), 0.62, 0.58),
];

const SPAWNS: &[Spawn] = &[
    // Intake
    Spawn::worker(point(30.5, 40.5), Nearby),
    Spawn::worker(point(33.5, 40.5), Nearby),
    Spawn::guard(point(27.5, 39.5), Buried),
    Spawn::worker(point(26.5, 41.5), Nearby),
    Spawn::worker(point(35.5, 41.5), Nearby),
    Spawn::worker(point(34.5, 43.5), Nearby),
    Spawn::worker(point(36.5, 39.5), Nearby),
    Spawn::worker(point(26.5, 43.5), Nearby),
    // Service pumps
    Spawn::worker(point(17.5, 39.5), Nearby),
    Spawn::worker(point(15.5, 37.5), Nearby),
    Spawn::worker(point(12.5, 40.5), Nearby),
    Spawn::guard(point(9.5, 39.5), Nearby),
    Spawn::worker(point(7.5, 37.5), Nearby),
    Spawn::worker(point(8.5, 34.5), Nearby),
    Spawn::worker(point(11.5, 34.5), Nearby),
    Spawn::guard(point(14.5, 34.5), Nearby),
    Spawn::worker(point(17.5, 34.5), Nearby),
    Spawn::spitter(point(19.5, 35.5), Nearby),
    Spawn::worker(point(18.5, 32.5), Nearby),
    // West galleries
    Spawn::worker(point(9.5, 28.5), Nearby),
    Spawn::worker(point(7.5, 27.5), Nearby),
    Spawn::guard(point(13.5, 28.5), Nearby),
    Spawn::worker(point(16.5, 27.5), Nearby),
    Spawn::spitter(point(6.5, 24.5), Nearby),
    Spawn::worker(point(10.5, 24.5), Nearby),
    Spawn::guard(point(14.5, 24.5), Nearby),
    Spawn::worker(point(16.5, 22.5), Nearby),
    Spawn::spitter(point(8.5, 21.5), Nearby),
    Spawn::worker(point(5.5, 22.5), Nearby),
    // Settling tanks
    Spawn::worker(point(13.5, 15.5), Nearby),
    Spawn::guard(point(16.5, 14.5), Nearby),
    Spawn::worker(point(18.5, 15.5), Nearby),
    Spawn::spitter(point(19.5, 12.5), Nearby),
    Spawn::guard(point(16.5, 10.5), Nearby),
    Spawn::worker(point(17.5, 8.5), Nearby),
    Spawn::spitter(point(13.5, 8.5), Nearby),
    Spawn::worker(point(10.5, 10.5), Nearby),
    Spawn::worker(point(7.5, 8.5), Nearby),
    Spawn::guard(point(6.5, 12.5), Nearby),
    Spawn::worker(point(8.5, 15.5), Nearby),
    // North relay hall
    Spawn::worker(point(24.5, 11.5), Nearby),
    Spawn::guard(point(26.5, 13.5), Nearby),
    Spawn::worker(point(27.5, 9.5), Nearby),
    Spawn::spitter(point(30.5, 14.5), Nearby),
    Spawn::worker(point(33.5, 9.5), Nearby),
    Spawn::worker(point(36.5, 13.5), Nearby),
    Spawn::guard(point(37.5, 10.5), Nearby),
    Spawn::worker(point(35.5, 15.5), Nearby),
    Spawn::warden(point(29.5, 8.5), Nearby),
    Spawn::worker(point(25.5, 15.5), Nearby),
    // East spillway
    Spawn::worker(point(43.5, 11.5), Nearby),
    Spawn::spitter(point(46.5, 9.5), Nearby),
    Spawn::worker(point(49.5, 7.5), Nearby),
    Spawn::guard(point(54.5, 8.5), Nearby),
    Spawn::worker(point(56.5, 10.5), Nearby),
    Spawn::worker(point(55.5, 14.5), Nearby),
    Spawn::spitter(point(52.5, 15.5), Nearby),
    Spawn::worker(point(49.5, 13.5), Nearby),
    Spawn::guard(point(46.5, 15.5), Nearby),
    Spawn::worker(point(44.5, 14.5), Nearby),
    Spawn::worker(point(51.5, 11.5), Nearby),
    // Control core hall
    Spawn::worker(point(52.5, 21.5), Nearby),
    Spawn::guard(point(48.5, 21.5), Nearby),
    Spawn::worker(point(46.5, 23.5), Nearby),
    Spawn::spitter(point(49.5, 24.5), Nearby),
    Spawn::worker(point(46.5, 27.5), Nearby),
    Spawn::worker(point(51.5, 28.5), Nearby),
    Spawn::guard(point(56.5, 28.5), Nearby),
    Spawn::worker(point(56.5, 25.5), Nearby),
    Spawn::worker(point(54.5, 22.5), Nearby),
    Spawn::warden(point(51.5, 25.5), Nearby),
    // East distribution
    Spawn::worker(point(50.5, 33.5), Nearby),
    Spawn::spitter(point(47.5, 35.5), Nearby),
    Spawn::worker(point(45.5, 38.5), Nearby),
    Spawn::guard(point(46.5, 40.5), Nearby),
    Spawn::worker(point(49.5, 39.5), Nearby),
    Spawn::spitter(point(52.5, 40.5), Nearby),
    Spawn::worker(point(54.5, 38.5), Nearby),
    Spawn::worker(point(56.5, 36.5), Nearby),
    Spawn::guard(point(57.5, 39.5), Nearby),
    Spawn::worker(point(55.5, 34.5), Nearby),
    // Core response
    Spawn::guard(point(60.5, 24.5), Objective),
    Spawn::worker(point(60.5, 26.5), Objective),
    Spawn::worker(point(59.5, 23.5), Objective),
    Spawn::spitter(point(57.5, 21.5), Objective),
    Spawn::worker(point(56.5, 19.5), Objective),
    Spawn::guard(point(51.5, 18.5), Objective),
    Spawn::worker(point(48.5, 18.5), Objective),
    Spawn::worker(point(47.5, 17.5), Objective),
    Spawn::worker(point(39.5, 15.5), Objective),
    Spawn::spitter(point(41.5, 15.5), Objective),
    Spawn::worker(point(40.5, 16.5), Objective),
    Spawn::worker(point(39.5, 17.5), Objective),
    Spawn::warden(point(42.5, 17.5), Objective),
    // Flood lock
    Spawn::worker(point(30.5, 3.5), ExitOpen),
    Spawn::worker(point(32.5, 3.5), ExitOpen),
    Spawn::guard(point(34.5, 3.5), ExitOpen),
    Spawn::worker(point(35.5, 2.5), ExitOpen),
    Spawn::spitter(point(31.5, 2.5), ExitOpen),
    Spawn::worker(point(33.5, 2.5), ExitOpen),
];

fn tiles() -> world::Tiles {
    let mut map = [[b'R'; W]; H];
    for (x1, y1, x2, y2) in [
        (24, 38, 37, 44), (19, 38, 24, 40), (37, 38, 44, 40),
        (5, 32, 19, 41), (8, 29, 10, 32), (5, 20, 17, 29),
        (13, 16, 15, 20), (5, 6, 20, 16), (20, 11, 23, 13),
        (23, 7, 38, 16), (38, 10, 43, 12), (43, 6, 57, 16),
        (50, 16, 52, 20), (45, 20, 57, 29), (50, 29, 52, 33),
        (44, 33, 58, 41), (29, 1, 37, 5),
        (58, 23, 61, 26), (56, 18, 57, 20), (47, 17, 48, 19), (38, 15, 42, 17),
        (3, 35, 3, 37), (3, 25, 3, 27), (11, 4, 13, 4), (59, 11, 60, 13), (60, 37, 61, 39),
    ] {
        for row in &mut map[y1..=y2] { row[x1..=x2].fill(b'.'); }
    }
    for (x, y) in [
        (28, 40), (34, 41), (11, 37), (12, 37), (15, 35), (7, 33), (9, 25),
        (10, 25), (14, 26), (12, 13), (12, 14), (11, 9), (15, 11), (27, 11),
        (28, 11), (31, 10), (34, 13), (35, 13), (47, 11), (48, 11), (53, 10),
        (54, 10), (48, 26), (49, 26), (53, 23), (54, 23), (48, 37), (51, 36),
        (52, 36), (55, 39), (34, 4),
    ] {
        map[y][x] = b'M';
    }
    for (x, y) in [(25,37),(8,42),(4,24),(17,19),(7,5),(21,9),(26,6),(33,6),(42,9),(51,5),(58,22),(58,28),(52,42),(58,35)] {
        map[y][x] = b'I';
    }
    for secret in SECRETS {
        for &(x, y) in secret.doors { map[y][x] = secret.material; }
    }
    map[LEVER.1][LEVER.0] = b'T';
    for &(x, y) in EXIT { map[y][x] = b'F'; }
    map
}

static GEOMETRY: Geometry = Geometry::flat();

pub const DEFINITION: MapDefinition = MapDefinition {
    map_extent: (64, 48),
    geometry: &GEOMETRY, save_id: "signal-vault", title: "THE SIGNAL VAULT",
    score: music::Track::Vault, par: 300, tiles, entry: ENTRY, angle: -FRAC_PI_2,
    loadout, carry_min_cells: 0, radio: Some(radio), enemy_tactics: EnemyTactics::Tactical,
    spawns: SPAWNS, waves:&[], pickups: SUPPLIES,
    exit: Exit { control: LEVER, tiles: EXIT, lever: true, requires: Objective,
        reached: |pos| pos.y < 1.85, required_label: "CONTROL CORE REQUIRED",
        status: "FLOOD LOCK", results: "TUNNELS SECURED" },
    update: None, secret_total: SECRETS.len(), secrets: SECRETS, burrow_mechanisms: false,
    shade: |color, pos, depth, _| {
        let gain = (1.19 - depth * 0.033).clamp(0.52, 1.0);
        let tint = if pos.x < 31.0 { [0.86, 1.0, 0.92] } else { [1.0, 0.87, 0.76] };
        let channel = |shift, k: f32| (((color >> shift) & 255_u32) as f32 * gain * k) as u32;
        rgb(channel(16, tint[0]), channel(8, tint[1]), channel(0, tint[2]))
    },
};

fn loadout(game: &mut Game) {
    game.owned = true;
    game.tool = Tool::Resonator;
    game.ammo = 24;
    game.riveter = true;
    game.rivets = 12;
}

fn radio(game: &Game) -> Option<RadioCue> {
    let (speaker, message) = if game.door > 0.0 && game.door < OPEN_TIME {
        ("VAULT", "FLOOD CONTROL OFFLINE. EXIT UNLOCKED.")
    } else if game.objective_at.is_some_and(|time| game.time - time < 5.0) {
        ("SABLE", "CORE SECURED. TAKE IT TO THE NORTH CONTROL PANEL.")
    } else if game.time < 5.0 {
        ("CELINE", "I HAVE THE PROOF. THE BUREAU IS FLOODING THE TUNNELS.")
    } else if game.time < 10.0 {
        ("SABLE", "TAKE THE EAST CORE. SHUT DOWN THE FLOOD LOCK.")
    } else { return None };
    Some(RadioCue { speaker, message, portrait: PortraitCue::None })
}
