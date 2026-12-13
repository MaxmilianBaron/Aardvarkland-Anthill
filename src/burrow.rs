use super::*;
use super::enemy_ai::EnemyTactics;
use Activation::*;
use PickupKind::*;

pub(super) const START: Point = ancient_burrow::ORIGIN_ENTRY;
pub(super) const AMBER: Point = Point{x:27.5,y:5.5};
pub(super) const NEST: Point = Point{x:10.0,y:11.0};
pub(super) const PISTOL: Point = Point{x:3.5,y:13.5};
pub(super) const CELL: Point = Point{x:10.4,y:13.6};
pub(super) const CACHE: Point = Point{x:18.5,y:3.5};
pub(super) const VEST:Point=Point{x:2.5,y:8.6};
pub(super) const MEDKIT:Point=Point{x:11.5,y:13.35};
pub(super) const RIVETER_BENCH:Point=point(32.5,6.5);
pub(super) const VAULT_CELLS:Point=Point{x:34.5,y:6.5};
pub(super) const RETURN_CELLS:Point=Point{x:14.5,y:18.5};
pub(super) const LIFT_CELLS:Point=Point{x:20.55,y:22.45};
pub(super) const VAULT_MEDKIT:Point=Point{x:26.5,y:9.5};
pub(super) const LIFT_MEDKIT:Point=Point{x:22.35,y:22.45};
pub(super) const DESCENT_SUPPLY:Point=point(20.5,51.5);
pub(super) const ARMORY_SWITCH:(usize,usize)=(8,13);
pub(super) const ARMORY_DOOR:(usize,usize)=(3,11);
pub(super) const ARMORY_WINDOW:(usize,usize)=(4,9);
pub(super) const CACHE_DOOR:(usize,usize)=(18,4);
pub(super) const ARMORY_GATE: Door = Door::sliding(ARMORY_SWITCH, &[ARMORY_DOOR], b'A');
pub(super) const CACHE_GATE: Door = Door::sliding(CACHE_DOOR, &[CACHE_DOOR], b'C');
pub(super) const LIFT_SWITCH:(usize,usize)=(16,20);
pub(super) const LIFT_ENTRY:(usize,usize)=(21,20);
pub(super) const LIFT_UPPER_GATE:(usize,usize)=(21,21);
pub(super) const LIFT_WINDOW:(usize,usize)=(20,21);
pub(super) const LIFT_VIEW:(usize,usize)=(20,20);
const SECRETS: &[Secret] = &[hearth::SECRET];
pub(super) const HEARTH_SECRET: usize = Secret::index_of_material(SECRETS, hearth::SECRET.door.material);
pub(super) const SECRET_TOTAL:usize=3+SECRETS.len();
pub(super) const VEST_POINTS:u8=50;
pub(super) const DOOR_X:usize=4;
pub(super) const DOOR_Y:usize=22;
pub(super) const START_AMMO:u8=12;
pub(super) const CELL_AMMO:u8=12;
pub(super) const CACHE_AMMO:u8=14;
pub(super) const EXIT_APPROACH:Point=Point{x:4.5,y:21.5};
pub(super) const EXIT_LANDING:Point=Point{x:4.5,y:24.0};

pub fn layout()->Map { Chapter::BURROW.layout() }

fn tiles()->world::Tiles {
    let mut m=[[b'#';W];H];
    for (x1,y1,x2,y2) in [(2,15,8,20),(5,4,7,15),(2,12,4,15),(7,4,13,6),(11,6,13,8),
        (11,7,19,15),(9,9,20,14),(16,5,19,7),(17,3,19,5),(18,12,23,14),(20,15,22,16),(21,8,23,12),(23,3,29,9),(28,8,30,11),
        (25,9,27,17),(9,17,25,19),(8,17,9,19),(3,20,5,21),(4,22,4,25),(5,24,8,24),(8,23,14,28),(10,29,12,29)] {
        for row in &mut m[y1..=y2] { row[x1..=x2].fill(b'.'); }
    }
    for row in &mut m[8..=10] { row[14..=16].fill(b'#'); }
    m[9][13]=b'#'; m[10][13]=b'#';
    m[4][25]=b'#';
    m[7][28]=b'#';
    for row in &mut m[8..=10] { row[2..=3].fill(b'.'); }
    m[3][17]=b'#'; m[3][19]=b'#'; m[4][17]=b'#'; m[4][19]=b'#';
    for row in &mut m[22..=23] { row[20..=22].fill(b'.'); }
    m[ARMORY_DOOR.1][ARMORY_DOOR.0]=ARMORY_GATE.material;
    m[ARMORY_WINDOW.1][ARMORY_WINDOW.0]=b'W';
    m[ARMORY_SWITCH.1][ARMORY_SWITCH.0]=b'S';
    m[CACHE_DOOR.1][CACHE_DOOR.0]=CACHE_GATE.material;
    m[LIFT_SWITCH.1][LIFT_SWITCH.0]=b'B';
    m[LIFT_ENTRY.1][LIFT_ENTRY.0]=b'L';
    m[LIFT_UPPER_GATE.1][LIFT_UPPER_GATE.0]=b'U';
    m[LIFT_WINDOW.1][LIFT_WINDOW.0]=b'W';
    m[LIFT_VIEW.1][LIFT_VIEW.0]=b'W';
    m[20][24]=b'G'; m[21][24]=b'.'; m[21][25]=b'.';
    m[20][12]=b'G'; m[21][12]=b'.'; m[21][13]=b'.';
    m[DOOR_Y][DOOR_X]=DEFINITION.exit.door.material;
    for (x,y) in [(9,26),(12,23)] { m[y][x]=b'/'; }
    // The tool bench opens onto a separate return trestle above the service corridor.
    for row in &mut m[8..=13] {row[33..=34].fill(b'.');}
    for row in &mut m[12..=13] {row[27..=34].fill(b'.');}
    m[13][31]=b'M';
    m[29][9]=b'I';
    m[18][24]=b'M';
    for (x,y) in [(10,8),(8,11),(20,7),(4,11),(16,16),(29,12),(28,2)] {
        if m[y][x]==b'#' { m[y][x]=b'I'; }
    }
    for (x1,y1,x2,y2) in [(1,15,2,20),(6,15,8,16),(15,26,17,28),(15,29,18,30),
        (18,26,24,32),(20,32,25,34),(17,26,18,27)] {
        for row in &mut m[y1..=y2] { row[x1..=x2].fill(b'.'); }
    }
    for (x,y) in [(1,14),(7,21),(16,25),(22,25),(25,29),(19,33),(21,28)] {
        m[y][x]=b'I';
    }
    for (x,y) in [(20,27),(20,28),(21,27),(18,30),(19,30),(23,29),(24,29)] { m[y][x]=b'M'; }
    hearth::carve(&mut m);
    m
}

const SPAWNS: &[Spawn] = &[
    Spawn::worker(NEST,Always), Spawn::guard(point(25.5,6.5),Always),
    Spawn::worker(point(24.5,21.5),Objective), Spawn::worker(point(18.5,5.4),Always),
    Spawn::worker(point(5.5,13.5),Buried), Spawn::worker(point(15.5,12.5),Always),
    Spawn::spitter(point(17.5,9.5),Always), Spawn::worker(point(34.5,4.5),Nearby),
    Spawn::worker(point(28.5,8.5),Always), Spawn::guard(point(12.5,21.5),Objective),
    Spawn::worker(point(28.5, 53.5),Always), Spawn::guard(point(2.5,9.7),ArmoryOpen),
    // Defenders of the new upper and lower routes.
    Spawn::spitter(point(44.5, 47.5), Nearby),
    Spawn::spitter(point(45.5, 51.5), Nearby),
    Spawn::spitter(point(40.5, 55.5), Nearby),
];

pub const PICKUPS: &[Pickup] = &[
    Pickup::new(PISTOL,Resonator(START_AMMO),0.66,0.72),
    Pickup::new(CELL,Cells(CELL_AMMO),0.60,0.72),
    Pickup::new(CACHE,Cache(CACHE_AMMO),0.64,0.72),
    Pickup::new(AMBER,ObjectiveItem(MissionItem::AmberCore),0.74,0.75),
    Pickup::new(VEST,Vest(VEST_POINTS),0.78,0.72),
    Pickup::new(MEDKIT,FirstAid(25),0.53,0.72),
    Pickup::new(VAULT_CELLS,Cells(18),0.60,0.58),
    Pickup::new(RETURN_CELLS,Backpack,0.60,0.58),
    Pickup::new(LIFT_CELLS,Cells(10),0.60,0.58),
    Pickup::new(VAULT_MEDKIT,FirstAid(25),0.53,0.58),
    Pickup::new(LIFT_MEDKIT,FirstAid(25),0.53,0.58),
    Pickup::new(RIVETER_BENCH,Riveter(6),0.85,0.58),
    Pickup::new(DESCENT_SUPPLY,Cells(16),0.60,0.58),
];

// The nursery stairs, the service lift, and the final descent belong to this map.
static GEOMETRY:Geometry=ancient_burrow::geometry(Chapter::BURROW,Geometry::flat()
    .floor_region((33,9,34,12),0.16).floor_region((33,10,34,11),0.32)
    .ceiling_region((32,8,35,13),1.70)
    .floor_region((6,4,6,6),0.22).floor_region((7,4,7,6),0.44).floor_region((8,4,13,6),0.66)
    .floor_region((11,7,16,7),0.44).floor_region((11,8,13,8),0.22)
    .floor_region((16,3,19,6),0.66).floor_region((16,7,19,7),0.44).floor_region((16,8,19,8),0.22)
    .floor_region((9,12,11,14),0.22).floor_region((9,13,10,14),0.44)
    .floor_region((21,20,21,20),lift::BOTTOM)
    .floor_region((20,21,22,23),lift::TOP)
    .ceiling_region((20,20,22,23),2.52)
    .floor_region((4,23,4,23),-0.22).floor_region((4,24,4,24),-0.22*2.0)
    .floor_region((4,25,4,25),-0.22*3.0).floor_region((4,26,4,26),-0.22*4.0)
    .floor_region((5,24,7,24),-0.44)
    .floor_region((8,22,14,29),-0.44)
    .floor_region((15,25,16,25),-0.44)
    .floor_region((15,26,17,28),-0.44)
    .floor_region((15,29,18,30),-0.44)
    .floor_region((18,26,19,32),-0.24)
    .floor_region((20,26,27,34),-0.12)
    .ceiling_region((1,14,8,21),ancient_burrow::ORIGIN_ROOF)
    .ceiling_region((ancient_burrow::ORIGIN_LEFT+1,ancient_burrow::ORIGIN_ROW,
        ancient_burrow::ORIGIN_LEFT+1,ancient_burrow::ORIGIN_ROW),ancient_burrow::ORIGIN_CLEARANCE)
    .ceiling_region((15,26,25,34),2.42)
    .ceiling_region((8,22,14,29),1.05)
    .ceiling_region((9,3,20,15),1.72)
    .ceiling_region(hearth::ROOM,hearth::CEILING));

pub const DEFINITION: MapDefinition = MapDefinition {
    map_extent: (40, 36),
    landmarks: &[
        Landmark {tile:(4,ancient_burrow::ORIGIN_ROW as i32),label:"Gate of Origin"},
        Landmark {tile:(6,20),label:"Milo's heater controls"},
        Landmark {tile:hearth::LANDMARK,label:hearth::NAME},
        Landmark {tile:(22,31),label:"Descent stockroom"},
        Landmark {tile:(5,18),label:"Service intake"},
        Landmark {tile:(10,11),label:"Nursery"},
        Landmark {tile:(27,5),label:"Amber core"},
        Landmark {tile:(32,6),label:"Riveter bench"},
        Landmark {tile:(10,25),label:"Descent"},
    ],
    geometry:&GEOMETRY,
    save_id:"burrow",
    title:"THE AMBER RUN", score:music::Track::Burrow, par:125,
    tiles:TileSource::Generated(tiles), entry:START, angle:-FRAC_PI_2, loadout:|_|{},carry_min_cells:0,radio:Some(radio),
    enemy_tactics:EnemyTactics::Pursuit,
    spawns: &forward_route::spawns::<{ SPAWNS.len() + forward_route::wing(Chapter::Burrow).count() }>(Chapter::Burrow, SPAWNS), waves:&[], pickups: &forward_route::pickups::<{ PICKUPS.len() + 2 + forward_route::wing(Chapter::Burrow).supply_count() }>(Chapter::Burrow, PICKUPS),
    exit:Exit {door: Door::sliding((DOOR_X,DOOR_Y), &[(DOOR_X,DOOR_Y)], b'D'), lever:false,requires:Objective,
         required_label:"AMBER CORE REQUIRED",status:"AMBER CORE",results:"DESCENT OPEN"},
    update:Some(update), secret_total:SECRET_TOTAL, secrets:SECRETS, burrow_mechanisms:true, shade:dark_grade,
};

fn radio(g:&Game)->Option<RadioCue> {
    if let Some(t)=g.objective_at {
        return transmission(g.time-t,&[("MILO","THAT HUM! THE AMBER STILL HOLDS A CHARGE."),
            ("CELINE","OPEN THE RED GATE AND TAKE THE TOOL BENCH PASSAGE.")]);
    }
    transmission(g.time,&[("MILO","THE GATE OF ORIGIN. THIS IS WHERE LIBERTARIA BEGAN."),
        ("SABLE","OPEN SERVICE INTAKE. THE CORE IS PAST THE NURSERY.")])
}

fn update(g: &mut Game) {
    if g.armory_open() && g.pos.x<4.0 && g.pos.y<11.0 { g.map_progress.armory_found=true; }
    if g.map_progress.lift.at_upper_landing() && g.pos.y>=22.0 && (20.0..23.0).contains(&g.pos.x) { g.map_progress.lift_found=true; }
}
pub(super) mod hearth;
pub(super) mod lift;
