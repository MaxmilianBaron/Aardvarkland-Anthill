use super::*;
use enemy_ai::EnemyTactics;
use Activation::*;
use PickupKind::*;

pub const ENTRY: Point = point(22.5, 26.5);
pub const NORTH: Point = point(22.5, 9.5);
pub const EXIT_CONTROL: (usize, usize) = (20, 6);
const EXIT: &[(usize, usize)] = &[(22, 6), (23, 6)];
pub const REPEATER:Point=point(20.5,23.5);
pub const LOCKKEEPER: usize = 18;

pub struct Crossing {
    pub panel: (usize, usize),
    pub approach: Point,
    pub gate: u8,
    pub switch: u8,
    pub name: &'static str,
}

pub const CROSSINGS: [Crossing; 2] = [
    Crossing { panel: (11, 21), approach: point(12.5, 21.5), gate: b'5', switch: b'7', name: "COVERED WALKWAY" },
    Crossing { panel: (25, 20), approach: point(25.5, 21.5), gate: b'6', switch: b'8', name: "DIRECT BRIDGE" },
];

pub const PANELS: [(usize, usize); 3] = [(33, 20), (4, 16), (33, 8)];
pub const CACHES: [Point; 3] = [point(34.5, 20.5), point(3.5, 16.5), point(34.5, 8.5)];
const SECRETS: &[Secret] = &[
    Secret { name: "WINCH TOOL LOCKER", material: b'1', doors: &[PANELS[0]], discovery: &[CACHES[0]] },
    Secret { name: "INSPECTION ALCOVE", material: b'2', doors: &[PANELS[1]], discovery: &[CACHES[1]] },
    Secret { name: "CISTERN MEDICAL POST", material: b'3', doors: &[PANELS[2]], discovery: &[CACHES[2]] },
];

pub const SUPPLIES: &[Pickup] = &[
    Pickup::new(point(22.5, 25.5), Cells(24), 0.53, 0.58),
    Pickup::new(point(19.5, 24.5), FirstAid(30), 0.53, 0.58),
    Pickup::new(point(24.5, 23.5), Rivets(22), 0.60, 0.58),
    Pickup::new(point(14.5, 20.5), FirstAid(35), 0.53, 0.58),
    Pickup::new(point(28.5, 21.5), Vest(40), 0.62, 0.58),
    Pickup::new(point(7.5, 18.5), Rivets(12), 0.60, 0.58),
    Pickup::new(point(5.5, 11.5), FirstAid(30), 0.53, 0.58),
    Pickup::new(point(22.5, 15.5), Cells(22), 0.53, 0.58),
    Pickup::new(point(14.5, 9.5), Rivets(22), 0.60, 0.58),
    Pickup::new(point(28.5, 7.5), FirstAid(40), 0.53, 0.58),
    Pickup::new(point(24.5, 7.5), Rivets(9), 0.60, 0.58),
    Pickup::new(CACHES[0], Rivets(10), 0.60, 0.58),
    Pickup::new(CACHES[1], Vest(50), 0.62, 0.58),
    Pickup::new(CACHES[2], FirstAid(40), 0.53, 0.58),
    Pickup::new(REPEATER,Repeater(45),0.72,0.58),
    Pickup::new(point(22.5,26.5),Cells(34),0.53,0.58),
    Pickup::new(point(14.5,22.5),Cells(34),0.53,0.58),
    Pickup::new(point(27.5,21.5),Cells(34),0.53,0.58),
    Pickup::new(point(5.5,18.5),Cells(34),0.53,0.58),
    Pickup::new(point(11.5,11.5),Cells(34),0.53,0.58),
    Pickup::new(point(20.5,10.5),Cells(34),0.53,0.58),
    Pickup::new(point(28.5,8.5),Cells(34),0.53,0.58),
];

const SPAWNS: &[Spawn] = &[
    Spawn::worker(point(19.5, 22.5), Nearby),
    Spawn::guard(point(26.5, 22.5), Nearby),
    Spawn::worker(point(16.5, 19.5), Nearby),
    Spawn::spitter(point(29.5, 18.5), Nearby),
    Spawn::worker(point(31.5, 20.5), Nearby),
    Spawn::guard(point(12.5, 18.5), Nearby),
    Spawn::worker(point(6.5, 19.5), Nearby),
    Spawn::guard(point(7.5, 16.5), Nearby),
    Spawn::worker(point(5.5, 13.5), Nearby),
    Spawn::guard(point(8.5, 10.5), Nearby),
    Spawn::guard(point(22.5, 13.5), Nearby),
    Spawn::spitter(point(24.5, 10.5), Always),
    Spawn::spitter(point(29.5, 10.5), Always),
    Spawn::worker(point(12.5, 10.5), Nearby),
    Spawn::guard(point(15.5, 8.5), Nearby),
    Spawn::worker(point(19.5, 10.5), Nearby),
    Spawn::guard(point(30.5, 8.5), Nearby),
    Spawn::worker(point(31.5, 10.5), Nearby),
    Spawn::lockkeeper(point(24.5, 8.5), Nearby),
    Spawn::guard(point(22.5, 4.5), ExitOpen),
    Spawn::worker(point(20.5, 24.5), Nearby),
    Spawn::worker(point(27.5, 21.5), Buried),
    Spawn::worker(point(32.5, 18.5), Nearby),
    Spawn::worker(point(11.5, 19.5), Nearby),
    Spawn::worker(point(5.5, 18.5), Buried),
    Spawn::worker(point(5.5, 12.5), Nearby),
    Spawn::worker(point(11.5, 10.5), Buried),
    Spawn::worker(point(18.5, 10.5), Nearby),
    Spawn::worker(point(26.5, 8.5), Nearby),
    Spawn::worker(point(32.5, 9.5), Nearby),
    Spawn::worker(point(22.5, 14.5), Nearby),
];

pub const WAVES: &[Wave] = &[
    Wave {stand:point(22.5,26.5), vents:&[point(21.5,22.5),point(23.5,22.5),point(26.5,25.5)], count:13},
    Wave {stand:point(14.5,22.5), vents:&[point(10.5,22.5),point(14.5,18.5),point(18.5,22.5)], count:13},
    Wave {stand:point(27.5,21.5), vents:&[point(31.5,20.5),point(31.5,22.5),point(27.5,17.5)], count:13},
    Wave {stand:point(5.5,18.5), vents:&[point(5.5,14.5),point(9.5,18.5),point(8.6,20.65)], count:13},
    Wave {stand:point(11.5,11.5), vents:&[point(15.5,11.5),point(7.5,11.5),point(10.5,7.5)], count:13},
    Wave {stand:point(20.5,10.5), vents:&[point(24.5,10.5),point(17.5,7.5),point(16.5,9.5)], count:13},
    Wave {stand:point(28.5,8.5), vents:&[point(32.5,8.5),point(24.5,8.5),point(31.5,11.5)], count:13},
];

fn tiles() -> world::Tiles {
    let mut tile = [[b'R'; W]; H];
    for (x1,y1,x2,y2) in [
        (17,23,27,28),(10,17,32,22),(10,7,32,11),(21,12,23,16),
        (5,9,9,20),(9,9,11,11),(9,17,11,20),(21,3,24,5),
        (34,19,35,21),(3,15,3,17),(34,7,35,9),
        // Recesses in the central wall can be used to dodge crossfire.
        (14,12,16,12),(27,12,29,12),(15,16,17,16),(27,16,29,16),
    ] {
        for row in &mut tile[y1..=y2] { row[x1..=x2].fill(b'.'); }
    }
    for (x,y) in [
        (15,18),(15,19),(28,19),(28,20),(18,20),(19,20),
        (6,17),(7,17),(8,14),(7,14),(6,11),
        (12,8),(16,10),(17,10),(24,9),(27,10),(28,10),(31,9),
    ] { tile[y][x]=b'M'; }
    for (x,y) in [(16,25),(28,25),(13,16),(30,16),(4,19),(4,13),(5,8),(11,6),(26,6),(33,11),(21,2)] {
        tile[y][x]=b'I';
    }
    // The walkway bends around the west wall; the bridge is open to both north ledges.
    for x in 5..=9 { tile[15][x]=CROSSINGS[0].gate; }
    for x in 21..=23 { tile[16][x]=CROSSINGS[1].gate; }
    for crossing in &CROSSINGS { tile[crossing.panel.1][crossing.panel.0]=crossing.switch; }
    for secret in SECRETS {
        for &(x,y) in secret.doors { tile[y][x]=secret.material; }
    }
    tile[EXIT_CONTROL.1][EXIT_CONTROL.0]=b'T';
    for &(x,y) in EXIT { tile[y][x]=b'F'; }
    tile
}

static GEOMETRY: Geometry = Geometry::flat()
    .ceiling_region((10,7,32,11),1.85)
    .ceiling_region((10,17,32,22),1.62)
    .floor_region((5,9,9,14),0.18)
    .floor_region((21,3,24,5),0.18);

pub const DEFINITION: MapDefinition = MapDefinition {
    map_extent: (40,32), geometry: &GEOMETRY, save_id: "last-spillway",
    title: "THE LAST SPILLWAY", score: music::Track::Spillway, par: 320,
    tiles, entry: ENTRY, angle: -FRAC_PI_2, loadout, carry_min_cells: 0,
    radio: Some(radio), enemy_tactics: EnemyTactics::Tactical, spawns: SPAWNS, waves:WAVES, pickups: SUPPLIES,
    exit: Exit { control: EXIT_CONTROL, tiles: EXIT, lever: true, requires: LockkeeperDown,
        reached: |pos| pos.y < 3.85, required_label: "DEFEAT THE FLOOD REGENT",
        status: "SPILLWAY", results: "LIBERTARIA SAFE" },
    update: None, secret_total: SECRETS.len(), secrets: SECRETS, burrow_mechanisms: false,
    shade: |color,pos,depth,_| {
        let lamp=(pos.x*0.52).cos().abs()*0.16;
        let gain=(1.03+lamp-depth*0.038).clamp(0.52,1.05);
        let tint=if pos.x<10.0 { [0.71,0.93,1.0] } else { [1.0,0.83,0.71] };
        let channel=|shift,k: f32| ((((color>>shift)&255_u32) as f32)*gain*k).min(255.0) as u32;
        rgb(channel(16,tint[0]),channel(8,tint[1]),channel(0,tint[2]))
    },
};

fn loadout(game: &mut Game) {
    game.owned=true;
    game.tool=Tool::Resonator;
    game.ammo=30;
    game.riveter=true;
    game.rivets=18;
}

fn radio(game: &Game) -> Option<RadioCue> {
    let (speaker,message)=if game.door>0.0 && game.door<3.0 {
        ("CELINE","THE WATER IS FALLING. THE NORTHERN TUNNELS ARE SAFE.")
    } else if game.time<4.5 {
        ("CELINE","THE LAST SPILLWAY IS STILL FLOODING THE TUNNELS.")
    } else if game.time<9.0 {
        ("SABLE","TAKE THE COVERED WALKWAY OR OPEN THE DIRECT BRIDGE.")
    } else if game.ants[LOCKKEEPER].alerted && game.ants[LOCKKEEPER].hp>0
        && distance(game.pos,game.ants[LOCKKEEPER].pos)<5.0 {
        ("SABLE","FLOOD REGENT AHEAD. WATCH ITS MANDIBLES AND KEEP MOVING.")
    } else { return None };
    Some(RadioCue {speaker,message,portrait:PortraitCue::None})
}
