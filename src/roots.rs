use super::*;
use super::enemy_ai::EnemyTactics;
use Activation::*;
use PickupKind::*;

pub const ENTRY:Point=Point{x:23.5,y:23.5};
pub const HEAL:Point=Point{x:23.5,y:22.3};
pub const CELLS:Point=Point{x:24.5,y:20.5};
pub const RIVETS:Point=Point{x:18.5,y:19.5};
pub const SEED:Point=point(10.5,22.5);
pub const SEED_GATE:(usize,usize)=(9,22);
pub const HOLLOW_PANEL:(usize,usize)=(26,22);
pub const SAP_PANEL:(usize,usize)=(21,20);
pub const SURVEY_PANEL:(usize,usize)=(12,15);
pub const BONUS_PANEL:(usize,usize)=(28,17);
pub const LOST_SURVEY_PANEL:(usize,usize)=(31,17);
pub const HOLLOW_ARMOR:Point=point(26.5,23.5);
pub const SAP_CELLS:Point=point(21.5,21.5);
pub const SURVEY_RIVETS:Point=point(12.5,14.5);
pub const BONUS_ARMOR:Point=point(30.5,16.5);
pub const BONUS_AID:Point=point(30.5,18.5);

const SECRETS:&[Secret]=&[
    Secret{name:"BARK HOLLOW",material:b'1',doors:&[HOLLOW_PANEL],discovery:&[HOLLOW_ARMOR]},
    Secret{name:"SAP RESERVOIR",material:b'2',doors:&[SAP_PANEL],discovery:&[SAP_CELLS]},
    Secret{name:"SURVEYOR CACHE",material:b'3',doors:&[SURVEY_PANEL],discovery:&[SURVEY_RIVETS]},
    Secret{name:"GLOWHEART VAULT",material:b'4',doors:&[BONUS_PANEL],discovery:&[point(29.5,17.5)]},
];
pub const LEVER:(usize,usize)=(8,17);
pub const EXIT:(usize,usize)=(8,18);
pub const SUPPLIES:&[Pickup]=PICKUPS;
const PICKUPS:&[Pickup]=&[
    Pickup::new(point(25.5,21.5),Armor(30),0.62,0.58),
    Pickup::new(point(22.5,16.5),Cells(12),0.57,0.58),
    Pickup::new(point(16.5,20.5),FirstAid(35),0.53,0.58),
    Pickup::new(point(12.5,17.5),Cells(10),0.57,0.58),
    Pickup::new(point(7.5,19.5),FirstAid(25),0.53,0.58),
    Pickup::new(HEAL,Aid(45),0.53,0.63),
    Pickup::new(CELLS,Cells(16),0.59,0.60),
    Pickup::new(RIVETS,RiveterAmmo(5),0.60,0.60),
    Pickup::new(SEED,ObjectiveItem,0.73,0.64),
    Pickup::new(HOLLOW_ARMOR,Vest(45),0.62,0.58),
    Pickup::new(SAP_CELLS,Cells(16),0.57,0.58),
    Pickup::new(SURVEY_RIVETS,Rivets(7),0.60,0.58),
    Pickup::new(BONUS_ARMOR,Vest(65),0.62,0.58),
    Pickup::new(BONUS_AID,FirstAid(30),0.53,0.58),
    Pickup::new(point(16.3,14.5),Rivets(15),0.38,0.36),
    Pickup::new(point(16.7,14.5),FirstAid(75),0.38,0.36),
    Pickup::new(point(14.3,10.5),Rivets(15),0.38,0.36),
    Pickup::new(point(14.7,10.5),FirstAid(75),0.38,0.36),
    Pickup::new(point(17.3,8.5),Rivets(15),0.38,0.36),
    Pickup::new(point(17.7,8.5),FirstAid(75),0.38,0.36),
    Pickup::new(point(17.3,6.5),Rivets(15),0.38,0.36),
    Pickup::new(point(17.7,6.5),FirstAid(75),0.38,0.36),
    Pickup::new(point(22.3,6.5),Rivets(15),0.38,0.36),
    Pickup::new(point(22.7,6.5),FirstAid(75),0.38,0.36),
    Pickup::new(point(25.3,8.5),Rivets(15),0.38,0.36),
    Pickup::new(point(25.7,8.5),FirstAid(75),0.38,0.36),
    Pickup::new(point(28.3,9.5),Rivets(15),0.38,0.36),
    Pickup::new(point(28.7,9.5),FirstAid(75),0.38,0.36),
    Pickup::new(point(25.3,10.5),Rivets(15),0.38,0.36),
    Pickup::new(point(25.7,10.5),FirstAid(75),0.38,0.36),
];
const SOLID_ROOTS:[(usize,usize);5]=[(26,20),(22,19),(19,16),(15,19),(10,21)];

pub fn layout()->Map { Chapter::ROOTS.layout() }

fn tiles()->world::Tiles {
    let mut m=[[b'Z';W];H];
    for (x1,y1,x2,y2) in [
        (23,22,25,24),(23,16,27,21),(11,16,22,19),
        (9,17,11,21),(12,20,19,20),(6,18,7,21),
        (26,23,26,23),(21,21,21,21),(12,14,13,14),(29,16,30,18),
        (10,22,11,22),(8,22,8,23),
        // Upper root chambers connect both sides of the main cavern.
        (15,13,16,15),(14,9,19,12),(17,7,25,9),(23,10,27,13),(24,14,25,15),
        (16,4,24,6),
        (26,6,29,9),
        (28,10,29,11),
        (22,3,23,3),
    ] {
        for row in &mut m[y1..=y2] { row[x1..=x2].fill(b'.'); }
    }
    for (x,y) in [(25,18),(25,19),(20,17),(17,17),(17,18),(14,18),(11,18),
        (15,11),(18,10),(20,8),(21,8),(24,11),(26,12)] {
        m[y][x]=b'Z';
    }
    for (x,y) in SOLID_ROOTS { m[y][x]=b'Z'; }
    for (x,y) in [(22,22),(26,22),(22,23),(22,24),(26,24),(23,25),(24,25),(25,25)] {
        m[y][x]=b'#';
    }
    for (x,y) in [(22,23),(27,22),(20,21),(11,23),(5,20)] { m[y][x]=b'I'; }
    m[19][30]=b'I';
    m[LOST_SURVEY_PANEL.1][LOST_SURVEY_PANEL.0]=b'e';
    for secret in SECRETS {
        for &(x,y) in secret.doors { m[y][x]=secret.material; }
    }
    m[SEED_GATE.1][SEED_GATE.0]=b'G';
    m[LEVER.1][LEVER.0]=b'T';
    m[EXIT.1][EXIT.0]=b'F';
    m
}

pub const PATROLS:&[((Point,Point),std::ops::Range<usize>)]=&[
    ((point(16.3,14.5),point(16.7,14.5)),16..24),
    ((point(14.3,10.5),point(14.7,10.5)),24..32),
    ((point(17.3,8.5),point(17.7,8.5)),32..40),
    ((point(17.3,6.5),point(17.7,6.5)),40..48),
    ((point(22.3,6.5),point(22.7,6.5)),48..56),
    ((point(25.3,8.5),point(25.7,8.5)),56..64),
    ((point(28.3,9.5),point(28.7,9.5)),64..72),
    ((point(25.3,10.5),point(25.7,10.5)),72..78),
];

const SPAWNS:&[Spawn]=&[
    Spawn::worker(point(24.5,17.65),Always),
    Spawn::spitter(point(20.8,16.55),Always),
    Spawn::guard(point(18.5,17.65),Always),
    Spawn::spitter(point(13.5,19.5),Always),
    Spawn::worker(point(9.75,21.5),Always),
    Spawn::worker(point(26.5,17.5),Always),
    Spawn::guard(point(24.5,19.5),Always),
    Spawn::worker(point(16.5,16.5),Always),
    Spawn::guard(point(11.5,19.5),Always),
    Spawn::worker(point(6.6,18.55),ExitOpen),
    Spawn::guard(point(7.5,21.5),ExitOpen),
    Spawn::guard(point(8.5,22.5),Objective),
    Spawn::worker(point(8.5,23.5),Objective),
    Spawn::spitter(point(30.5,17.5),Always),
    Spawn::worker(point(18.5,8.5),Always),
    Spawn::guard(point(24.5,9.5),Always),
    Spawn::worker(point(15.5,13.5),Buried),
    Spawn::worker(point(16.5,13.5),Nearby),
    Spawn::worker(point(14.5,12.5),Nearby),
    Spawn::worker(point(16.5,12.5),Nearby),
    Spawn::worker(point(18.5,12.5),Nearby),
    Spawn::worker(point(19.5,12.5),Nearby),
    Spawn::guard(point(14.5,11.5),Nearby),
    Spawn::worker(point(17.5,11.5),Nearby),
    Spawn::worker(point(16.5,10.5),Nearby),
    Spawn::worker(point(17.5,10.5),Nearby),
    Spawn::worker(point(19.5,10.5),Nearby),
    Spawn::worker(point(14.5,9.5),Nearby),
    Spawn::worker(point(15.5,9.5),Nearby),
    Spawn::worker(point(16.5,9.5),Nearby),
    Spawn::guard(point(18.5,9.5),Nearby),
    Spawn::spitter(point(19.5,9.5),Nearby),
    Spawn::worker(point(17.5,7.5),Nearby),
    Spawn::worker(point(19.5,7.5),Nearby),
    Spawn::worker(point(21.5,7.5),Nearby),
    Spawn::worker(point(23.5,7.5),Nearby),
    Spawn::worker(point(19.5,8.5),Nearby),
    Spawn::worker(point(22.5,8.5),Nearby),
    Spawn::guard(point(18.5,6.5),Nearby),
    Spawn::worker(point(20.5,6.5),Nearby),
    Spawn::worker(point(16.5,5.5),Nearby),
    Spawn::worker(point(18.5,5.5),Nearby),
    Spawn::worker(point(20.5,5.5),Nearby),
    Spawn::worker(point(22.5,5.5),Nearby),
    Spawn::worker(point(16.5,4.5),Nearby),
    Spawn::worker(point(17.5,4.5),Nearby),
    Spawn::guard(point(19.5,4.5),Nearby),
    Spawn::spitter(point(21.5,4.5),Nearby),
    Spawn::worker(point(23.5,4.5),Nearby),
    Spawn::worker(point(24.5,4.5),Nearby),
    Spawn::worker(point(24.5,5.5),Nearby),
    Spawn::worker(point(23.5,6.5),Nearby),
    Spawn::worker(point(24.5,6.5),Nearby),
    Spawn::worker(point(24.5,7.5),Nearby),
    Spawn::guard(point(25.5,7.5),Nearby),
    Spawn::worker(point(23.5,8.5),Nearby),
    Spawn::worker(point(26.5,6.5),Nearby),
    Spawn::worker(point(28.5,6.5),Nearby),
    Spawn::worker(point(29.5,6.5),Nearby),
    Spawn::worker(point(26.5,7.5),Nearby),
    Spawn::worker(point(27.5,7.5),Nearby),
    Spawn::worker(point(29.5,7.5),Nearby),
    Spawn::guard(point(27.5,8.5),Nearby),
    Spawn::spitter(point(28.5,8.5),Nearby),
    Spawn::worker(point(29.5,8.5),Nearby),
    Spawn::worker(point(26.5,9.5),Nearby),
    Spawn::worker(point(27.5,9.5),Nearby),
    Spawn::worker(point(29.5,9.5),Nearby),
    Spawn::worker(point(26.5,10.5),Nearby),
    Spawn::worker(point(28.5,10.5),Nearby),
    Spawn::guard(point(29.5,10.5),Nearby),
    Spawn::worker(point(29.5,11.5),Nearby),
    Spawn::worker(point(23.5,11.5),Nearby),
    Spawn::worker(point(25.5,11.5),Nearby),
    Spawn::worker(point(27.5,11.5),Nearby),
    Spawn::worker(point(23.5,12.5),Nearby),
    Spawn::guard(point(27.5,12.5),Nearby),
    Spawn::spitter(point(25.5,13.5),Nearby),
];

static GEOMETRY:Geometry=Geometry::flat()
    .floor_region((21,20,21,20),0.22).floor_region((20,21,22,23),0.44)
    .ceiling_region((12,14,13,15),1.72);

pub const DEFINITION:MapDefinition=MapDefinition {
    map_extent: (32, 27),
    geometry:&GEOMETRY,
    save_id:"roots",
    title:"WHISPERING ROOTS",score:music::Track::Roots,par:55,
    tiles,entry:ENTRY,angle:-FRAC_PI_2,loadout,carry_min_cells:0,radio:None,
    enemy_tactics:EnemyTactics::Tactical,
    spawns:SPAWNS, waves:&[],pickups:PICKUPS,
    exit:Exit {control:LEVER, tiles:&[EXIT], lever:true, requires:Objective,
        reached:|pos|pos.x<7.4 && pos.y>19.65,
        required_label:"ROOT SEED REQUIRED",status:"ROOT SEAL",results:"ROOT SEAL OPEN"},
    update:None,secret_total:SECRETS.len(),secrets:SECRETS,burrow_mechanisms:false,
    shade:|color,pos,depth,_|light(color,pos,depth),
};

fn loadout(g:&mut Game) {
    g.owned=true;
    g.tool=Tool::Resonator;
    g.ammo=18;
    g.riveter=true;
    g.rivets=4;

}

pub fn secret_bark(material:u8,u:f32,v:f32,depth:f32)->u32 {
    let edge=u.min(1.0-u).min(v).min(1.0-v);
    let seam=(u-0.69-(v*8.0).sin()*0.03).abs();
    if edge>0.08 && v>0.35 && v<0.67 && seam<0.012 {
        return if material==b'4' {0x4ab19e} else {0x706a44};
    }
    bark(u,v,depth+if edge<0.035 {3.0} else {0.0})
}

pub fn bark(u:f32,v:f32,depth:f32)->u32 {
    const SIZE:usize=128;
    static BARK:std::sync::OnceLock<Vec<u32>>=std::sync::OnceLock::new();
    let texture=BARK.get_or_init(|| (0..SIZE*SIZE)
        .map(|pixel| paint_bark((pixel%SIZE) as f32/SIZE as f32,(pixel/SIZE) as f32/SIZE as f32))
        .collect());
    let coordinate=|value:f32| ((value*SIZE as f32) as usize).min(SIZE-1);
    let color=texture[coordinate(v)*SIZE+coordinate(u)];
    let light=(1.06/(1.0+depth*0.11)).clamp(0.36,1.0);
    let channel=|shift:u32| (((color>>shift)&255) as f32*light) as u32;
    rgb(channel(16),channel(8),channel(0))
}

fn paint_bark(u:f32,v:f32)->u32 {
    let bend=(v*6.5+u*7.0).sin()*0.62+(v*20.0+u*22.0).sin()*0.17;
    let field=u*13.0+bend;
    let grain=field.rem_euclid(1.0);
    let fiber=(1.0-(grain-0.59).abs()*3.2).max(0.0);
    let striation=(field*17.0+(v*44.0).sin()*0.9).sin()*5.0;
    let knot=(u*17.0+v*8.5+(v*16.0).sin()).cos()*(v*17.0-u*4.0).sin();
    let moss=(knot+0.12).max(0.0)*23.0;
    let grain_noise=((u*131.0) as u32).wrapping_mul(0x9e3779b1)
        ^ ((v*139.0) as u32).wrapping_mul(0x85ebca77);
    let detail=((grain_noise>>9)&7) as f32-3.0;
    let ridge=if grain<0.096 {-16.0} else {fiber*27.0};
    let luma=ridge+striation+detail+6.0*knot;
    let channel=|base:f32| (base+luma).clamp(0.0,255.0) as u32;
    rgb(channel(63.0-moss*0.22),channel(47.0+moss),channel(35.0+moss*0.30))
}

pub fn light(color:u32,pos:Point,depth:f32)->u32 {
    let vault=light_pool(pos.x,pos.y,point(30.25,17.4),2.7);
    let y=if pos.x<13.0 {20.5} else if pos.x<22.0 {18.2} else {18.8};
    let glow=light_pool(pos.x,pos.y,point((pos.x/5.0).floor()*5.0+2.5,y),4.4);
    let lamp=light_pool(pos.x,pos.y,point(23.7,23.5),3.7);
    let neutral=(0.79/(1.0+depth*0.041)).max(0.45);
    rgb(((((color>>16)&255) as f32)*neutral+22.0*lamp) as u32,
        (((((color>>8)&255) as f32)*neutral+46.0*glow+16.0*lamp+45.0*vault).min(255.0)) as u32,
        ((((color&255) as f32)*neutral+40.0*glow+8.0*lamp+60.0*vault).min(255.0)) as u32)
}
