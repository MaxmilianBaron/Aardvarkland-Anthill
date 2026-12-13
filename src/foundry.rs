use super::*;
use super::enemy_ai::EnemyTactics;
use Activation::*;
use PickupKind::*;
pub(super) mod surfaces;

pub const ENTRY: Point = point(12.5, 30.5);
pub const RIVETER: Point = point(38.5, 47.5);
pub const AMMO: Point = point(54.5, 39.5);
pub const CELLS: Point = point(12.5, 26.5);
pub const SERVICE_AID: Point = point(69.5, 10.5);
pub const AID: Point = point(66.5, 30.5);
pub const FIRING_STEP: Point = point(55.5, 21.5);
pub const SERVICE_BEND: Point = point(37.5, 47.5);
pub const WEST_GUARD: Point = point(37.5, 49.0);
pub const EAST_SPITTERS: [Point; 2] = [point(55.5, 27.5), point(58.5, 27.5)];
pub const LEVER: (usize, usize) = (78, 21);
pub const LEVER_APPROACH: Point = point(77.15, 21.5);
pub const EXIT: (usize, usize) = (64, 54);
pub const SHAFT_LANDING: Point = point(47.5, 59.5);
const GATES: &[(usize, usize)] = &[(63, 54), EXIT, (65, 54)];

pub const GALLERY_PANEL: (usize, usize) = (39, 10);
pub const STORE_PANEL: (usize, usize) = (24, 48);
pub const BYPASS_PANEL: (usize, usize) = (73, 47);
pub const GALLERY_APPROACH: Point = point(39.5, 11.5);
pub const STORE_APPROACH: Point = point(25.5, 48.5);
pub const BYPASS_APPROACH: Point = point(72.5, 47.5);
pub const GALLERY_CACHE: Point = point(39.5, 6.5);
pub const STORE_ARMOR: Point = point(22.5, 48.5);
pub const STORE_RIVETS: Point = point(23.5, 48.5);
pub const BYPASS_CACHE: Point = point(77.5, 47.5);
const GALLERY_COVER: Point = point(49.5, 15.5);

const SECRETS: &[Secret] = &[
    Secret { name: "FOREMAN'S VAULT", door: Door::secret(&[GALLERY_PANEL], b'1'), discovery: &[GALLERY_CACHE] },
    Secret { name: "MAINTENANCE LOCKER", door: Door::secret(&[STORE_PANEL], b'2'), discovery: &[STORE_RIVETS] },
    Secret { name: "THERMAL BYPASS", door: Door::secret(&[BYPASS_PANEL, (76, 43)], b'3'), discovery: &[BYPASS_CACHE] },
];
const FOES: usize = SPAWNS.len();

const GALLERY_STORES: (Point, Point) = (point(38.5, 15.5), point(49.5, 13.5));
const PRESS_STORES: (Point, Point) = (point(37.5, 44.5), point(39.5, 44.5));
const BASIN_STORES: (Point, Point) = (point(53.5, 35.5), point(51.5, 35.5));
const COOLANT_STORES: (Point, Point) = (point(64.5, 47.5), point(66.5, 48.5));
pub(super) const QUENCH_COURT_SUPPLIES: [Point; 2] = [point(123.5, 100.5), point(123.5, 102.5)];
pub(super) const SUPPLY_SIGN_TILE: u8 = b';';
pub const SUPPLIES: &[Pickup] = &[
    Pickup::new(point(29.5, 15.5), Armor(25), 0.62, 0.58),
    Pickup::new(point(50.5, 22.5), FirstAid(25), 0.53, 0.58),
    Pickup::new(point(36.5, 58.5), Cells(24), 0.57, 0.58),
    Pickup::new(point(36.5, 48.5), Rivets(5), 0.60, 0.58),
    Pickup::new(point(51.5, 59.5), Vest(25), 0.62, 0.58),
    Pickup::new(CELLS, Cells(32), 0.57, 0.56),
    Pickup::new(RIVETER, Riveter(8), 0.92, 0.59),
    Pickup::new(AMMO, Rivets(8), 0.60, 0.58),
    Pickup::new(AID, FirstAid(35), 0.53, 0.62),
    Pickup::new(GALLERY_CACHE, Cells(20), 0.57, 0.58),
    Pickup::new(STORE_ARMOR, Vest(60), 0.62, 0.58),
    Pickup::new(STORE_RIVETS, Rivets(8), 0.60, 0.58),
    Pickup::new(BYPASS_CACHE, Rivets(10), 0.60, 0.58),
    Pickup::new(GALLERY_STORES.0, Cells(30), 0.57, 0.58),
    Pickup::new(GALLERY_STORES.1, FirstAid(35), 0.53, 0.58),
    Pickup::new(PRESS_STORES.0, Rivets(12), 0.60, 0.58),
    Pickup::new(PRESS_STORES.1, FirstAid(35), 0.53, 0.58),
    Pickup::new(BASIN_STORES.0, Rivets(12), 0.60, 0.58),
    Pickup::new(BASIN_STORES.1, FirstAid(45), 0.53, 0.58),
    Pickup::new(COOLANT_STORES.0, Cells(22), 0.57, 0.58),
    Pickup::new(COOLANT_STORES.1, FirstAid(40), 0.53, 0.58),
    Pickup::new(SERVICE_AID, FirstAid(35), 0.53, 0.58),
    Pickup::new(QUENCH_COURT_SUPPLIES[0], Rivets(8), 0.60, 0.58),
    Pickup::new(QUENCH_COURT_SUPPLIES[1], Armor(25), 0.62, 0.58),
];

pub const PATROLS: &[((Point, Point), std::ops::Range<usize>)] = &[
    (GALLERY_STORES, 13..21), (PRESS_STORES, 21..29),
    (BASIN_STORES, 29..37), (COOLANT_STORES, 37..45),
];
const SPAWNS: &[Spawn] = &[
    Spawn::spitter(EAST_SPITTERS[0], Always),
    Spawn::guard(WEST_GUARD, Always),
    Spawn::spitter(EAST_SPITTERS[1], Always),
    Spawn::worker(point(38.5, 50.5), Always),
    Spawn::worker(point(66.5, 46.5), ExitOpen),
    Spawn::guard(point(64.5, 52.5), ExitOpen),
    Spawn::worker(point(34.5, 49.5), Always),
    Spawn::worker(point(36.5, 16.5), Always),
    Spawn::guard(point(55.5, 40.5), Always),
    Spawn::spitter(point(56.5, 94.5), ExitOpen),
    Spawn::guard(point(70.5, 26.5), ExitOpen),
    Spawn::worker(point(68.5, 29.5), Always),
    Spawn::spitter(point(74.5, 23.5), Always),
    // Gallery â€” the far pressure crew wakes beyond the cover at the elbow.
    Spawn::worker(point(46.5, 12.5), Nearby),
    Spawn::worker(point(48.5, 15.5), Nearby),
    Spawn::worker(point(50.5, 13.5), Nearby),
    Spawn::worker(point(52.5, 15.5), Nearby),
    Spawn::worker(point(47.5, 17.5), Nearby),
    Spawn::worker(point(54.5, 18.5), Nearby),
    Spawn::guard(point(56.5, 20.5), Nearby),
    Spawn::worker(point(55.5, 24.5), Buried),
    // Press line â€” travel in short arcs around the stamping blocks.
    Spawn::worker(point(30.5, 45.5), Nearby),
    Spawn::worker(point(32.5, 48.5), Nearby),
    Spawn::worker(point(37.5, 60.5), Nearby),
    Spawn::worker(point(40.5, 44.5), Nearby),
    Spawn::worker(point(42.5, 46.5), Nearby),
    Spawn::worker(point(43.5, 50.5), Nearby),
    Spawn::guard(point(46.5, 47.5), Nearby),
    Spawn::spitter(point(49.5, 47.5), Nearby),
    // Casting floor â€” staggered sources on opposite sides of the furnace.
    Spawn::worker(point(48.5, 32.5), Nearby),
    Spawn::worker(point(51.5, 33.5), Nearby),
    Spawn::worker(point(52.5, 37.5), Nearby),
    Spawn::worker(point(56.5, 35.5), Nearby),
    Spawn::worker(point(58.5, 37.5), Nearby),
    Spawn::worker(point(62.5, 26.5), Nearby),
    Spawn::guard(point(64.5, 29.5), Nearby),
    Spawn::worker(point(64.5, 34.5), Nearby),
    // Cooling channel â€” nests sit along the two sides of the drain.
    Spawn::worker(point(60.5, 40.5), Nearby),
    Spawn::worker(point(62.5, 43.5), Nearby),
    Spawn::worker(point(60.5, 45.5), Nearby),
    Spawn::worker(point(62.5, 49.5), Nearby),
    Spawn::worker(point(66.5, 50.5), Nearby),
    Spawn::worker(point(68.5, 45.5), Nearby),
    Spawn::guard(point(70.5, 49.5), Nearby),
    Spawn::spitter(point(66.5, 10.5), Nearby),
    // Defenders of the new upper and lower routes.
    Spawn::spitter(point(81.5, 89.5), Nearby),
    Spawn::spitter(point(90.5, 86.5), Nearby),
    Spawn::spitter(point(93.5, 92.5), Nearby),
    Spawn::guard(point(85.5, 90.5), Nearby),
    Spawn::spitter(point(86.5, 93.5), Nearby),
    Spawn::spitter(point(90.5, 96.5), Nearby),
    Spawn::spitter(point(92.5, 95.5), Nearby),
    Spawn::worker(point(94.5, 99.5), Nearby),
    Spawn::spitter(point(79.5, 96.5), Nearby),
    Spawn::spitter(point(83.5, 101.5), Nearby),
    Spawn::spitter(point(88.5, 103.5), Nearby),
    // The quench cistern splits the spitter's long lane from the guard's short approach.
    Spawn::spitter(point(115.5, 92.5), Nearby),
    Spawn::guard(point(109.5, 104.5), Nearby),
];

pub fn layout() -> Map { Chapter::FOUNDRY.layout() }

const EXTENT: (usize, usize) = (84, 66);
// The gallery rises in three steps; the press route stays close to the floor.
static GEOMETRY: Geometry = ancient_burrow::geometry(Chapter::FOUNDRY,Geometry::flat()
    .floor_region((30,57,42,59),-0.18)
    .floor_region((34,60,39,62),-0.35)
    .ceiling_region((30,53,42,62),1.85)
    .floor_region((5,16,19,18),0.17)
    .floor_region((8,15,16,16),0.32)
    .ceiling_region((5,15,19,23),2.10)
    .floor_region((44,28,45,36),0.16)
    .floor_region((44,30,45,34),0.32)
    .floor_region((24, 9, 56, 24), 0.18)
    .floor_region((28, 10, 52, 17), 0.36)
    .floor_region((32, 11, 48, 15), 0.54)
    .floor_region((68, 17, 77, 28), 0.18)
    .ceiling_region((45, 20, 68, 41), 2.85)
    .ceiling_region((28, 10, 55, 18), 2.05)
    .ceiling_region((31, 43, 51, 52), 1.55)
    .ceiling_region((68, 17, 78, 25), 1.91));

pub const DEFINITION: MapDefinition = MapDefinition {
    map_extent: EXTENT, geometry: &GEOMETRY, save_id: "foundry",
    landmarks: &[
        Landmark { tile: (36, 58), label: "Quench floor" },
        Landmark { tile: (12, 17), label: "Mould loading bay" },
        Landmark { tile: (45, 35), label: "Ash service walk" },
        Landmark { tile:(39,14), label:"Gallery" },
        Landmark { tile:(37,48), label:"Presses" },
        Landmark { tile:(53,32), label:"Furnace" },
        Landmark { tile:(72,22), label:"Control room" },
        Landmark { tile:(47,59), label:"Lift" },
    ],
    title: "THE MOLTING WORKS", score: music::Track::Foundry, par: 210,
    tiles: TileSource::Text { source: include_str!("foundry.tiles"), fill: b'#' },
    entry: ENTRY, angle: 0.0, loadout, carry_min_cells: 9, radio: Some(radio),
    enemy_tactics: EnemyTactics::Tactical, spawns: &forward_route::spawns::<{ SPAWNS.len() + forward_route::wing(Chapter::Foundry).count() }>(Chapter::Foundry, SPAWNS), waves: &[], pickups: &forward_route::pickups::<{ SUPPLIES.len() + 2 + forward_route::wing(Chapter::Foundry).supply_count() }>(Chapter::Foundry, SUPPLIES),
    exit: Exit { door: Door::sliding(LEVER, GATES, b'F'), lever: true, requires: Always,

        required_label: "",
        status: "SHAFT GATE", results: "SHAFT REACHED" },
    update: None, secret_total: SECRETS.len(), secrets: SECRETS, burrow_mechanisms: false,
    shade: surfaces::heat,
};

fn loadout(g:&mut Game) {
    g.loadout.grant(Tool::Resonator);
    g.loadout.tool=Tool::Resonator;
    g.loadout.ammo=18;
}

pub fn begin(previous:Option<&Game>)->Game { Chapter::FOUNDRY.begin(previous) }

pub fn secret_panel(material:u8,u:f32,v:f32)->u32 {
    let edge=u.min(1.0-u).min(v).min(1.0-v);
    let base=mine_material(if material==b'2' {1} else {0},u,v,if edge<0.035 {0.72} else {1.0});
    let handle=(u-0.72).abs()<0.027 && (0.50..0.62).contains(&v);
    let rivet=((u-0.16).abs()<0.020 || (u-0.84).abs()<0.020) && (v-0.24).abs()<0.021;
    if handle { 0x7d6856 } else if rivet { 0x605750 } else { base }
}

pub fn storage_wall(u:f32,v:f32)->u32 {
    let edge=u.min(1.0-u).min(v).min(1.0-v);
    let brace=(u-0.18).abs().min((u-0.82).abs());
    if edge<0.043 || brace<0.055 {
        return mine_material(0,u,v,if edge<0.015 {0.63} else {1.06});
    }
    let plank=(v*6.0).fract();
    mine_material(1,u,v,if plank<0.052 {0.55} else {0.92+plank*0.16})
}

pub fn route_plate(material:u8,u:f32,v:f32)->u32 {
    let backdrop=mine_material(0,u,v,1.08);
    if !(0.07..=0.93).contains(&u) || !(0.33..=0.58).contains(&v) {
        return backdrop;
    }
    if !(0.10..=0.90).contains(&u) || !(0.36..=0.55).contains(&v) {
        return 0x91694c;
    }
    let text:&[u8]=match material {
        b'J'=>b"GALLERY", b'K'=>b"PRESS LINE", SUPPLY_SIGN_TILE=>b"SUPPLIES",
        forward_route::WAY_SIGN=>b"TO EXIT", _=>b"SERVICE",
    };
    let span=(text.len() as f32*0.064).min(0.73);
    let sample=(u-0.5)/span+0.5;
    if sectors::surfaces::inscription(text,sample,(v-0.401)/0.106) {0xeecf9e} else {0x263e40}
}

pub fn check()->Result<(Map,Game,Game,Game),String> {
    let map=layout();
    let mut g=begin(None);
    let require=|pass,message:&str| if pass {Ok(())} else {Err(message.to_string())};
    require(include_str!("foundry.tiles").lines().count()==EXTENT.1, "Foundry row count differs from extent")?;
    for (index,(stand,panel,entry)) in [
        (GALLERY_APPROACH,GALLERY_PANEL,GALLERY_CACHE),
        (STORE_APPROACH,STORE_PANEL,STORE_RIVETS),
        (BYPASS_APPROACH,BYPASS_PANEL,BYPASS_CACHE),
    ].into_iter().enumerate() {
        let mut secret_game=begin(None);
        require(route(&map, ENTRY, entry, false).is_empty(), "Secret reachable before its panel opens")?;
        secret_game.pos=stand;
        secret_game.angle=(panel.1 as f32+0.5-stand.y).atan2(panel.0 as f32+0.5-stand.x);
        require(solid(&map,panel.0 as i32,panel.1 as i32,false) && secret_game.use_control(&map),
            "A secret panel cannot be opened from its clue side")?;
        secret_game.tick_world(&map,OPEN_TIME/2.0);
        require(solid(&secret_game.level(&map),panel.0 as i32,panel.1 as i32,false),
            "A moving secret door admits the player too early")?;
        secret_game.tick_world(&map,OPEN_TIME/2.0);
        secret_game.objective();
        require(!secret_game.map_progress.secret_progress[index].1,"A secret counts before entering the room")?;
        require(!route(&secret_game.level(&map), stand, entry, false).is_empty(),
            "Opening the secret has not exposed its reward")?;
        secret_game.pos=entry;
        secret_game.objective();
        secret_game.objective();
        require(secret_game.map_progress.secret_progress[index].1 && secret_game.secrets()==1,
            "Entering a secret does not count exactly once")?;
    }
    let (lever_stand,shaft)=(LEVER_APPROACH,SHAFT_LANDING);
    require(route(&map,ENTRY,shaft,false).is_empty(),"The lift is reachable before the furnace is switched")?;
    let mut gallery_only = map;
    let mut service_only = map;
    for x in 24..=27 {
        gallery_only[36][x] = b'#';
        service_only[20][x] = b'#';
    }
    for lane in [&gallery_only, &service_only] {
        require(!route(lane,ENTRY,lever_stand,false).is_empty(),"A furnace approach requires the opposite route")?;
    }
    for x in 24..=26 {gallery_only[20][x]=b'#';}
    require(route(&gallery_only,ENTRY,lever_stand,false).is_empty(),"Both marked approaches are bypassed")?;
    let mut bypass=begin(None);
    bypass.map_progress.secret_progress[2].0=OPEN_TIME;
    let bypass_map=bypass.level(&map);
    require(!route(&bypass_map,BYPASS_CACHE,point(76.5,41.5),false).is_empty()
        && !solid(&bypass_map,76,43,false),"The furnace bypass fails to open its return door")?;
    println!("Independent gallery/press approaches, three gated secrets and return shortcut verified.");
    for (from,to) in [(ENTRY,RIVETER),(ENTRY,CELLS),(CELLS,FIRING_STEP),(FIRING_STEP,AMMO),(RIVETER,AMMO),(AMMO,lever_stand)] {
        let path=route(&map,from,to,false);
        require(!path.is_empty(),"A section of the foundry is disconnected")?;
        let mut current=from;
        for next in path {
            let steps=(distance(current,next)*20.0).ceil() as usize;
            let unit=point((next.x-current.x)/steps as f32,(next.y-current.y)/steps as f32);
            for _ in 0..steps { walk(&map,&mut current,unit.x,unit.y,false); }
            require(distance(current,next)<0.02,"Foundry route fails normal collision")?;
        }
    }
    for (pos,radius) in [(RIVETER,0.46),(AMMO,0.30),(CELLS,0.30),(AID,0.27)].into_iter().chain(
        SUPPLIES.iter().map(|s|(s.pos,0.28))) {
        for dx in [-radius,radius] {
            for dy in [-radius,radius] {
                let target=point(pos.x+dx,pos.y+dy);
                require(!solid(&map,target.x as i32,target.y as i32,false) && map.floor(target)==map.floor(pos),
                    "A foundry prop intersects a wall or stair")?;
            }
        }
    }
    for target in EAST_SPITTERS {
        require(distance(FIRING_STEP,target)>4.1 && visible(&map,FIRING_STEP,target,false),
            "Gallery lacks a clear long-range shot")?;
        require(!visible(&map,GALLERY_COVER,target,false) && !visible(&map,SERVICE_BEND,target,false),
            "Gallery or service cover fails to block the spit lane")?;
    }
    require(distance(SERVICE_BEND,WEST_GUARD)<2.15 && visible(&map,SERVICE_BEND,WEST_GUARD,false),
        "Service bend lacks a close-range shot")?;
    let mut pursuit=begin(None);
    for ant in &mut pursuit.ants { ant.hp=0; }
    pursuit.pos=point(48.5,59.5);
    let distant=point(56.8,59.5);
    pursuit.ants[1]=Ant::new(distant, AntKind::Worker);
    pursuit.angle=0.0;
    pursuit.tick_world(&map,0.02);
    require(pursuit.ants[1].alerted,"A worker with a clear view across the lift fails to notice the player")?;
    pursuit.ants[1]=Ant::new(distant, AntKind::Worker);
    pursuit.attack(&map);
    require(pursuit.ants[1].alerted && pursuit.ants[1].last_seen==Some(pursuit.pos),
        "A distant hit does not alert the worker")?;
    for _ in 0..28 { pursuit.tick_world(&map,0.02); }
    require(distance(pursuit.ants[1].pos,distant)>0.25,"An alerted distant worker never pursues")?;
    pursuit.ants[1]=Ant::new(point(55.6,59.5), AntKind::Worker);
    pursuit.tick_world(&map,0.02);
    require(pursuit.ants[1].alerted && pursuit.ants[1].moving,
        "A visible player inside sight range does not start pursuit")?;

    let mut volleys=begin(None);
    volleys.pos=FIRING_STEP;
    for i in (0..FOES).filter(|i| ![0,2].contains(i)) { volleys.ants[i].hp=0; }
    let mut last_volley=-1000;
    let mut last_release=[-1000;FOES];
    let mut releases=0;
    for frame in 0..440 {
        let before=[volleys.ants[0].attack_cooldown(),volleys.ants[2].attack_cooldown()];
        volleys.tick_world(&map,0.02);
        for i in [0,2] {
            if volleys.ants[i].attack_cooldown()>before[usize::from(i==2)] {
                let cadence=enemy_ai::ATTACK_TIME_FACTOR;
                require(frame-last_volley>=(71.0*cadence).ceil() as i32,"Spitters release their attacks too close together")?;
                require(frame-last_release[i]>=(141.0*cadence).ceil() as i32,"A spitter fires again before its personal cooldown")?;
                last_volley=frame;
                last_release[i]=frame;
                releases+=1;
            }
        }
    }
    require(releases>=4 && last_release[0]>=0 && last_release[2]>=0,"The spitter cooldown test never exercised both enemies")?;
    let mut reposition=begin(None);
    for i in 1..FOES { reposition.ants[i].hp=0; }
    reposition.pos=FIRING_STEP;
    reposition.tick_world(&map,0.02);
    let from=reposition.ants[0].pos;
    reposition.pos=GALLERY_COVER;
    for _ in 0..210 { reposition.tick_world(&map,0.02); }
    require(distance(from,reposition.ants[0].pos)>1.0 && clear(&map,reposition.ants[0].pos,false),
        "The spitter does not reposition around gallery cover")?;
    let mut flank=begin(None);
    for i in (0..FOES).filter(|&i| i!=3) { flank.ants[i].hp=0; }
    flank.ants[3]=Ant::new(point(36.5,45.3), AntKind::Worker);
    flank.pos=point(37.5,45.8);
    flank.tick_world(&map,0.02);
    flank.pos=point(36.5,48.5);
    let mut used_side=false;
    for _ in 0..220 {
        flank.tick_world(&map,0.02);
        used_side|=(flank.ants[3].pos.x-36.5).abs()>0.68;
    }
    if !used_side || flank.ants[3].pos.y<46.5 || !clear(&map,flank.ants[3].pos,false) {
        return Err(format!("The worker doesn't get around the furnace cover: {:?}",flank.ants[3].pos));
    }
    g.pos=RIVETER;
    g.objective();
    g.objective();
    g.tick_equip(SWAP_TIME);
    require(g.loadout.tool==Tool::Riveter && g.loadout.rivets==8 && g.loadout.ammo==18,"Riveter pickup changes the wrong ammo pool")?;
    g.pos=point(54.15,23.5);
    g.view_floor=map.floor(g.pos);
    g.angle=0.0;
    for ant in &mut g.ants { ant.hp=0; }
    g.ants[2]=Ant::new(point(55.5,23.5), AntKind::Guard);
    let mut pistol=g.clone();
    pistol.equip(Tool::Resonator);
    pistol.tick_equip(SWAP_TIME);
    pistol.attack(&map);
    require(pistol.ants[2].hp==GUARD_HP-PULSE_DAMAGE && pistol.loadout.ammo==17 && pistol.loadout.rivets==8,
        "Resonator changes the wrong ammo pool or damage")?;
    let mut riveter=g.clone();
    riveter.attack(&map);
    require(riveter.ants[2].hp<GUARD_HP-PULSE_DAMAGE*2 && riveter.loadout.rivets==7 && riveter.loadout.ammo==18,
        "Riveter fails close-range advantage")?;
    let mut reload=riveter.clone();
    reload.attack(&map);
    require(reload.loadout.rivets==7,"Riveter fires during its reload")?;
    reload.sound=None;
    reload.tick_world(&map,0.44);
    require(reload.sound==Some(Sound::RivetRack),"Riveter reload sound is missing")?;

    let mut far=g.clone();
    far.pos=point(55.5,26.5);
    far.angle=-FRAC_PI_2;
    far.ants[2].pos=point(55.5,21.5);
    far.attack(&map);
    let scattered=GUARD_HP-far.ants[2].hp;
    far.equip(Tool::Resonator);
    far.tick_equip(SWAP_TIME);
    far.attack(&map);
    require(scattered>0 && scattered<PULSE_DAMAGE && GUARD_HP-far.ants[2].hp-scattered==PULSE_DAMAGE,
        "Resonator does not win over the spread at longer range")?;

    g.pos=lever_stand;
    g.angle=0.0;
    g.map_progress.sector_gates=[OPEN_TIME;3];
    g.ants[4]=SPAWNS[4].create();
    g.ants[5]=SPAWNS[5].create();
    require(!g.enemy_active(5) && g.use_control(&map),"The service lever or ambush is unavailable")?;
    require(solid(&g.level(&map),EXIT.0 as i32,EXIT.1 as i32,false),"Service gate skips its animation")?;
    let red=|color:u32| (color>>16)&255;
    let green=|color:u32| (color>>8)&255;
    let opening_lamp=control_surface(0.64,0.516,LeverState::new(OPEN_TIME*0.75,true));
    let open_lamp=control_surface(0.64,0.516,LeverState::new(OPEN_TIME,true));
    require(red(opening_lamp)>green(opening_lamp) && green(open_lamp)>red(open_lamp),
        "Lever turns green before the service gate opens")?;
    for _ in 0..45 { g.tick_world(&map,0.02); }
    let open=g.level(&map);
    require(g.enemy_active(4) && !g.enemy_active(5) && !route(&open,lever_stand,shaft,false).is_empty(),
        "The service gate fails to expose the exit or staggers its ambush incorrectly")?;
    for _ in 0..=(enemy_ai::BURROW_INTERVAL*60.0).ceil() as usize {
        g.tick_world(&open,1.0/60.0);
    }
    require(g.enemy_active(5),"The second service gate reinforcement never joins")?;
    g.pos=shaft;
    g.objective();
    require(!g.finished,"Crossing into the shaft finishes the map without confirmation")?;
    let exit=&sectors::plan(Chapter::FOUNDRY).exit;
    g.pos=exit.stand;
    g.angle=(exit.panel.1 as f32+0.5-g.pos.y).atan2(exit.panel.0 as f32+0.5-g.pos.x);
    require(g.use_control(&open) && g.finished,"The foundry exit does not respond to use")?;
    println!("Foundry layout, stair collision, loadout, separate ammo, close spread, long-range pistol and service gate verified.");
    println!("Verified both route firing lanes, solid cover and pursuit after sight or a distant hit.");
    println!("Verified relocation behind cover, melee flanking and {releases} spaced spitter volleys.");
    println!("Same guard: pistol deals {PULSE_DAMAGE} at either test range, riveter deals {} up close and {scattered} farther away.",
        GUARD_HP-riveter.ants[2].hp);
    Ok((map,pistol,riveter,reload))
}

fn radio(g:&Game)->Option<RadioCue> {
    if let Some(t)=g.map_progress.exit_opened_at {
        return transmission(g.time-t,&[("CELINE","THE SHAFT IS OPEN. I CAN HEAR ROOTS BELOW IT.")]);
    }
    let mut cue=transmission(g.time,&[
        ("CELINE","GALLERY FOR A CLEAR VIEW. PRESSES FOR COVER."),
        ("SABLE","BUREAU SEALS ON OUR CASTINGS. WHO ORDERED THOSE?")])?;
    if (0.35..1.60).contains(&g.time) { cue.portrait=PortraitCue::Concern; }
    Some(cue)
}
