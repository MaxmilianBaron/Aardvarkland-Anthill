use super::*;
use super::enemy_ai::EnemyTactics;
use Activation::*;
use PickupKind::*;

pub const ENTRY:Point=point(6.5,22.5);
pub const LEDGER:Point=point(23.5,8.5);
pub const LEVER:(usize,usize)=(4,17);
pub const EXIT:(usize,usize)=(5,16);
pub const LISTENING_PANEL:(usize,usize)=(8,21);
pub const INSULATOR_PANEL:(usize,usize)=(14,14);
pub const DEAD_DROP_PANEL:(usize,usize)=(27,12);
pub const LISTENING_AID:Point=point(8.5,22.5);
pub const LISTENING_CELLS:Point=point(9.5,22.5);
pub const CACHE_ARMOR:Point=point(14.5,13.5);
pub const DROP_RIVETS:Point=point(29.5,11.5);
pub const DROP_ARMOR:Point=point(29.5,13.5);
pub const FRONT_LANE:Point=point(11.5,16.5);
pub const FLANK_LANE:Point=point(16.5,19.5);

const SECRETS:&[Secret]=&[
    Secret{name:"ELARAS LISTENING POST",material:b'1',doors:&[LISTENING_PANEL],discovery:&[LISTENING_AID]},
    Secret{name:"INSULATOR CACHE",material:b'2',doors:&[INSULATOR_PANEL],discovery:&[CACHE_ARMOR]},
    Secret{name:"BUREAU DEAD DROP",material:b'3',doors:&[DEAD_DROP_PANEL],discovery:&[point(28.5,12.5)]},
];

pub const SUPPLIES:&[Pickup]=&[
    Pickup::new(point(6.5,20.5),FirstAid(30),0.53,0.58),
    Pickup::new(point(8.5,18.5),Cells(15),0.57,0.58),
    Pickup::new(point(13.5,19.5),RiveterAmmo(6),0.60,0.58),
    Pickup::new(point(17.5,17.5),Vest(35),0.62,0.58),
    Pickup::new(point(22.5,19.5),FirstAid(35),0.53,0.58),
    Pickup::new(point(25.5,15.5),Cells(16),0.57,0.58),
    Pickup::new(point(24.5,10.5),Rivets(6),0.60,0.58),
    Pickup::new(LEDGER,ObjectiveItem,0.73,0.64),
    Pickup::new(point(18.5,11.5),FirstAid(30),0.53,0.58),
    Pickup::new(point(6.5,14.5),Cells(8),0.57,0.58),
    Pickup::new(LISTENING_AID,FirstAid(25),0.53,0.58),
    Pickup::new(LISTENING_CELLS,Cells(9),0.57,0.58),
    Pickup::new(CACHE_ARMOR,Vest(70),0.62,0.58),
    Pickup::new(DROP_RIVETS,Rivets(10),0.60,0.58),
    Pickup::new(DROP_ARMOR,Vest(60),0.62,0.58),
    Pickup::new(point(8.3,16.5),Rivets(15),0.38,0.36),
    Pickup::new(point(8.7,16.5),FirstAid(75),0.38,0.36),
    Pickup::new(point(8.3,10.5),Rivets(15),0.38,0.36),
    Pickup::new(point(8.7,10.5),FirstAid(75),0.38,0.36),
    Pickup::new(point(8.3,7.5),Rivets(15),0.38,0.36),
    Pickup::new(point(8.7,7.5),FirstAid(75),0.38,0.36),
    Pickup::new(point(12.3,7.5),Rivets(15),0.38,0.36),
    Pickup::new(point(12.7,7.5),FirstAid(75),0.38,0.36),
    Pickup::new(point(13.3,7.5),Rivets(15),0.38,0.36),
    Pickup::new(point(13.7,7.5),FirstAid(75),0.38,0.36),
    Pickup::new(point(15.3,10.5),Rivets(15),0.38,0.36),
    Pickup::new(point(15.7,10.5),FirstAid(75),0.38,0.36),
];

pub const PATROLS:&[((Point,Point),std::ops::Range<usize>)]=&[
    ((point(8.3,16.5),point(8.7,16.5)),15..22),
    ((point(8.3,10.5),point(8.7,10.5)),22..29),
    ((point(8.3,7.5),point(8.7,7.5)),29..36),
    ((point(12.3,7.5),point(12.7,7.5)),36..43),
    ((point(13.3,7.5),point(13.7,7.5)),43..51),
    ((point(15.3,10.5),point(15.7,10.5)),51..58),
];

const SPAWNS:&[Spawn]=&[
    Spawn::worker(point(9.5,18.5),Always),
    Spawn::warden(point(15.5,16.5),Always),
    Spawn::spitter(point(19.5,15.5),Always),
    Spawn::guard(point(17.5,19.5),Always),
    Spawn::worker(point(25.5,17.5),Always),
    Spawn::spitter(point(24.5,11.5),Always),
    Spawn::worker(point(28.5,11.5),Always),
    Spawn::warden(point(21.5,8.5),Always),
    Spawn::worker(point(22.5,7.5),Always),
    Spawn::warden(point(18.5,12.5),Objective),
    Spawn::spitter(point(20.5,10.5),Objective),
    Spawn::worker(point(17.5,11.5),Objective),
    Spawn::guard(point(6.5,15.5),ExitOpen),
    Spawn::worker(point(12.5,7.5),Always),
    Spawn::guard(point(15.5,8.5),Always),
    Spawn::worker(point(9.5,14.5),Buried),
    Spawn::worker(point(8.5,13.5),Nearby),
    Spawn::worker(point(9.5,12.5),Nearby),
    Spawn::worker(point(8.5,12.5),Nearby),
    Spawn::worker(point(10.5,12.5),Nearby),
    Spawn::guard(point(8.5,11.5),Nearby),
    Spawn::worker(point(11.5,11.5),Nearby),
    Spawn::worker(point(7.5,10.5),Nearby),
    Spawn::worker(point(7.5,9.5),Nearby),
    Spawn::worker(point(9.5,9.5),Nearby),
    Spawn::worker(point(7.5,8.5),Nearby),
    Spawn::worker(point(8.5,8.5),Nearby),
    Spawn::guard(point(10.5,8.5),Nearby),
    Spawn::spitter(point(7.5,7.5),Nearby),
    Spawn::worker(point(9.5,7.5),Nearby),
    Spawn::worker(point(10.5,7.5),Nearby),
    Spawn::worker(point(7.5,6.5),Nearby),
    Spawn::worker(point(9.5,6.5),Nearby),
    Spawn::worker(point(10.5,6.5),Nearby),
    Spawn::guard(point(11.5,6.5),Nearby),
    Spawn::worker(point(12.5,6.5),Nearby),
    Spawn::worker(point(11.5,5.5),Nearby),
    Spawn::worker(point(13.5,5.5),Nearby),
    Spawn::worker(point(15.5,5.5),Nearby),
    Spawn::worker(point(16.5,5.5),Nearby),
    Spawn::worker(point(14.5,6.5),Nearby),
    Spawn::guard(point(15.5,6.5),Nearby),
    Spawn::spitter(point(16.5,6.5),Nearby),
    Spawn::worker(point(14.5,7.5),Nearby),
    Spawn::worker(point(16.5,7.5),Nearby),
    Spawn::worker(point(13.5,8.5),Nearby),
    Spawn::worker(point(16.5,8.5),Nearby),
    Spawn::worker(point(12.5,9.5),Nearby),
    Spawn::worker(point(14.5,9.5),Nearby),
    Spawn::guard(point(16.5,9.5),Nearby),
    Spawn::worker(point(16.5,10.5),Nearby),
    Spawn::worker(point(16.5,11.5),Nearby),
    Spawn::worker(point(15.5,12.5),Nearby),
    Spawn::worker(point(14.5,12.5),Nearby),
    Spawn::worker(point(12.5,12.5),Nearby),
    Spawn::worker(point(11.5,13.5),Nearby),
    Spawn::guard(point(11.5,14.5),Nearby),
    Spawn::spitter(point(11.5,15.5),Nearby),
];

pub fn layout()->Map { Chapter::RELAY.layout() }

fn tiles()->world::Tiles {
    let mut m=[[b'R';W];H];
    for (x1,y1,x2,y2) in [
        (5,21,7,23),(5,17,12,20),(10,15,23,20),(23,10,26,20),(21,7,24,9),
        (17,10,22,12),(18,13,20,13),(5,13,7,15),(8,22,9,22),(13,13,14,13),(28,11,29,13),
        // Maintenance galleries provide a loop west of the ledger approach.
        (8,13,9,17),(8,9,12,12),(11,7,16,9),(15,10,16,12),(11,13,11,15),(11,12,15,12),
        (7,6,10,10),
        (11,5,16,6),
    ] {
        for row in &mut m[y1..=y2] { row[x1..=x2].fill(b'.'); }
    }
    for (x,y) in [(22,15),(22,16),(22,17),(14,17),(18,17),(20,19),(24,17),(25,12),(19,12),(21,9),
        (9,10),(12,8),(14,8),(15,11),(13,12)] {
        m[y][x]=b'R';
    }
    // The relay housing separates the north firing lane from the south bypass.
    for y in 17..=19 { m[y][14]=b'R'; }
    // Cover on the far side of the open firing lane.
    for (x,y) in [(13,17),(19,17),(25,16)] {m[y][x]=b'M';}
    for (x,y) in [(5,24),(12,16),(16,14),(20,6),(26,16),(29,10),(10,22)] {m[y][x]=b'I';}
    m[14][19]=b'G';
    m[14][20]=b'G';
    for secret in SECRETS {
        for &(x,y) in secret.doors { m[y][x]=secret.material; }
    }
    m[LEVER.1][LEVER.0]=b'T';
    m[EXIT.1][EXIT.0]=b'F';
    m
}

static GEOMETRY:Geometry=Geometry::flat();

pub const DEFINITION:MapDefinition=MapDefinition {
    map_extent: (32, 27),
    geometry:&GEOMETRY,
    save_id:"relay",
    title:"THE ECHO RELAY",score:music::Track::Relay,par:100,
    tiles,entry:ENTRY,angle:-FRAC_PI_2,loadout,carry_min_cells:0,radio:Some(radio),
    enemy_tactics:EnemyTactics::Tactical,
    spawns:SPAWNS, waves:&[],pickups:SUPPLIES,
    exit:Exit {control:LEVER,tiles:&[EXIT],lever:true,requires:Objective,
        reached:|pos|pos.x<7.8 && pos.y<13.45,required_label:"RELAY LEDGER REQUIRED",
        status:"RELAY LIFT",results:"SIGNAL RESTORED"},
    update:None,secret_total:SECRETS.len(),secrets:SECRETS,burrow_mechanisms:false,
    shade:|color,pos,depth,_|light(color,pos,depth),
};

fn loadout(g:&mut Game) {
    g.owned=true;
    g.tool=Tool::Resonator;
    g.ammo=30;
    g.riveter=true;
    g.rivets=8;
}

fn radio(g: &Game) -> Option<maps::RadioCue> {
    use maps::{PortraitCue, RadioCue};
    if let Some(sent) = g.relay_sent_at {
        let age = g.time - sent;
        return (age < 4.5).then_some(RadioCue {
            speaker: "CELINE",
            message: "I HAVE THE PROOF. THE LIFT IS OPEN.",
            portrait: if (0.35..1.15).contains(&age) { PortraitCue::Relief } else { PortraitCue::None },
        });
    }
    let (speaker, message) = if g.objective_at.is_some_and(|time| g.time-time < 4.5) {
        ("RELAY", "SABOTAGE ORDERS FOUND. SEND THEM FROM THE LIFT PANEL.")
    } else if g.time < 4.4 {
        ("CELINE", "THE ROOT SEAL OPENED ELARA'S OLD LISTENING POST.")
    } else if g.time < 8.8 {
        ("MILO", "THE BUREAU USED THE RELAY. FIND THEIR LEDGER.")
    } else {
        return None;
    };
    Some(RadioCue { speaker, message, portrait: PortraitCue::None })
}

pub fn relay_wall(u:f32,v:f32)->u32 {
    let edge=u.min(1.0-u).min(v).min(1.0-v);
    let joint=(v*3.0).fract();
    if edge<0.043 || joint<0.045 {return mine_material(0,u,v,0.51);}
    if (u-0.23).abs()<0.03 || (u-0.77).abs()<0.03 {
        return if joint>0.38 && joint<0.66 {0x4a9791} else {0x355357};
    }
    let base=mine_material(1,u,v,0.90);
    let (r,g,b)=((base>>16)&255,(base>>8)&255,base&255);
    rgb(r*4/5,g,(b+18).min(255))
}

fn light(color:u32,pos:Point,depth:f32)->u32 {
    let cold=light_pool(pos.x,pos.y,LEDGER,7.0)+light_pool(pos.x,pos.y,point(12.5,17.5),5.0)*0.6;
    let warm=light_pool(pos.x,pos.y,point(24.5,18.5),5.5)+light_pool(pos.x,pos.y,point(6.5,19.0),4.3);
    let scale=(0.84/(1.0+depth*0.046)).clamp(0.39,0.84);
    let channel=|shift:u32,tint:f32| ((((color>>shift)&255) as f32)*scale+tint).min(255.0) as u32;
    rgb(channel(16,46.0*warm+4.0*cold),channel(8,21.0*warm+29.0*cold),channel(0,7.0*warm+41.0*cold))
}
