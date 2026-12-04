use super::*;
use enemy_ai::EnemyTactics;
use Activation::*;
use PickupKind::*;

pub const ENTRY: Point = point(5.5, 19.5);
pub const ARCHIVE_GATE: (usize,usize) = (16,9);
pub const EXIT_CONTROL: (usize,usize) = (22,4);
const EXIT: &[(usize,usize)] = &[(20,4)];
pub const MARKERS: [(usize,usize);3] = [(9,17),(4,9),(22,13)];
pub const APPROACH: [Point;3] = [point(9.5,16.5),point(5.5,9.5),point(21.5,13.5)];
pub const NOTEBOOK: Point = point(19.5,7.5);
pub const PANELS: [(usize,usize);2] = [(3,11),(23,14)];
pub const CACHES: [Point;2] = [point(2.5,11.5),point(24.5,14.5)];
const SECRETS: &[Secret] = &[
    Secret {name:"ELARA'S FIELD CACHE",material:b'1',doors:&[PANELS[0]],discovery:&[CACHES[0]]},
    Secret {name:"ROOTKEEPER'S NICHE",material:b'2',doors:&[PANELS[1]],discovery:&[CACHES[1]]},
];

pub const SUPPLIES: &[Pickup] = &[
    Pickup::new(point(5.5,17.5),FirstAid(30),0.53,0.58),
    Pickup::new(point(8.5,15.5),Cells(14),0.53,0.58),
    Pickup::new(point(7.5,8.5),Rivets(6),0.60,0.58),
    Pickup::new(point(18.5,14.5),FirstAid(30),0.53,0.58),
    Pickup::new(point(15.5,11.5),Cells(12),0.53,0.58),
    Pickup::new(NOTEBOOK,ObjectiveItem,0.73,0.64),
    Pickup::new(CACHES[0],Rivets(12),0.60,0.58),
    Pickup::new(CACHES[1],Vest(60),0.62,0.58),
    Pickup::new(point(5.5,19.5),Cells(29),0.53,0.58),
    Pickup::new(point(9.5,16.5),Cells(29),0.53,0.58),
    Pickup::new(point(7.5,11.5),Cells(29),0.53,0.58),
    Pickup::new(point(15.5,16.5),Cells(29),0.53,0.58),
    Pickup::new(point(19.5,15.5),Cells(29),0.53,0.58),
    Pickup::new(point(16.5,7.5),Cells(29),0.53,0.58),
];

const SPAWNS: &[Spawn] = &[
    Spawn::worker(point(11.2,14.9),Buried),
    Spawn::worker(point(7.5,10.5),Nearby),
    Spawn::spitter(point(20.5,11.5),Always),
    Spawn::guard(point(17.5,6.5),Nearby),
    Spawn::worker(point(13.5,7.5),Objective),
    Spawn::worker(point(10.5,12.5),Nearby),
    Spawn::worker(point(6.5,8.5),Nearby),
    Spawn::worker(point(20.5,15.5),Nearby),
    Spawn::worker(point(22.5,7.5),Nearby),
];

pub const WAVES: &[Wave] = &[
    Wave {stand:point(5.5,19.5), vents:&[point(8.5,16.5),point(9.5,18.5),point(9.5,20.5)], count:11},
    Wave {stand:point(9.5,16.5), vents:&[point(8.5,12.5),point(13.5,16.5),point(7.2,13.4)], count:11},
    Wave {stand:point(7.5,11.5), vents:&[point(7.5,7.5),point(4.5,8.5),point(11.5,11.5)], count:11},
    Wave {stand:point(15.5,16.5), vents:&[point(19.5,16.5),point(11.5,16.5),point(18.5,13.5)], count:11},
    Wave {stand:point(19.5,15.5), vents:&[point(19.8,11.5),point(22.5,12.25),point(18.2,11.25)], count:11},
    Wave {stand:point(16.5,7.5), vents:&[point(20.5,8.5),point(12.5,7.5),point(20.5,6.5)], count:12},
];

fn tiles() -> world::Tiles {
    let mut tile=[[b'Z';W];H];
    for (x1,y1,x2,y2) in [
        (3,16,8,20),(9,18,9,20),(7,11,18,16),(4,7,8,13),(18,10,22,16),
        (11,5,23,8),(15,10,17,11),(19,2,23,3),
        (2,11,2,11),(24,13,25,15),
    ] {
        for row in &mut tile[y1..=y2] {row[x1..=x2].fill(b'.');}
    }
    for (x,y) in [(12,13),(12,14),(14,12),(18,15),(20,12),(14,6),(21,6)] {tile[y][x]=b'Z';}
    for (x,y) in [(6,16),(10,10),(12,9),(18,9),(23,16),(9,9),(21,4)] {tile[y][x]=b'I';}
    for (index,&(x,y)) in MARKERS.iter().enumerate() {tile[y][x]=b'a'+index as u8;}
    for secret in SECRETS {for &(x,y) in secret.doors {tile[y][x]=secret.material;}}
    tile[ARCHIVE_GATE.1][ARCHIVE_GATE.0]=b'd';
    tile[EXIT_CONTROL.1][EXIT_CONTROL.0]=b'T';
    for &(x,y) in EXIT {tile[y][x]=b'F';}
    tile
}

static GEOMETRY:Geometry=Geometry::flat()
    .ceiling_region((7,11,18,16),2.08)
    .ceiling_region((11,5,23,8),1.85)
    .floor_region((15,10,17,11),0.18)
    .floor_region((16,9,16,9),0.18)
    .floor_region((11,5,23,8),0.18);
pub const DEFINITION:MapDefinition=MapDefinition {
    map_extent:(28,23),geometry:&GEOMETRY,save_id:"elaras-survey",title:"ELARA'S LOST SURVEY",
    score:music::Track::Survey,par:210,tiles,entry:ENTRY,angle:-FRAC_PI_2,loadout,
    carry_min_cells:0,radio:Some(radio),enemy_tactics:EnemyTactics::Tactical,
    spawns:SPAWNS, waves:WAVES,pickups:SUPPLIES,
    exit:Exit {control:EXIT_CONTROL,tiles:EXIT,lever:true,requires:Objective,
        reached:|pos|pos.y<3.65,required_label:"ELARA'S NOTEBOOK REQUIRED",status:"RETURN PATH",results:"SURVEY RECOVERED"},
    update:None,secret_total:SECRETS.len(),secrets:SECRETS,burrow_mechanisms:false,
    shade:light,
};

fn loadout(game:&mut Game) {
    game.owned=true;
    game.tool=Tool::Resonator;
    game.ammo=26;
    game.riveter=true;
    game.rivets=8;
}

const MARKER_NAMES: [&str;3] = ["LOW MARKER", "MIDDLE MARKER", "HIGH MARKER"];
pub fn control_hint(game:&Game,tile:(usize,usize))->Option<(&'static str,&'static str)> {
    if game.chapter==Chapter::ROOTS && tile==roots::LOST_SURVEY_PANEL && game.secret_progress[3].1 {
        return Some(("ELARA'S PASSAGE",if game.core {"SPACE TO DESCEND"} else {"ROOT SEED REQUIRED"}));
    }
    if game.chapter!=Chapter::SURVEY {return None;}
    let index=MARKERS.iter().position(|&marker|marker==tile)?;
    let next=usize::from(game.survey_markers);
    let status=if index<next {"TONE RECORDED"} else if index==next {"SPACE TO SOUND MARKER"} else {
        match next {0=>"SOUND THE LOW MARKER FIRST",_=>"SOUND THE MIDDLE MARKER NEXT"}
    };
    Some((MARKER_NAMES[index],status))
}

fn radio(game:&Game)->Option<RadioCue> {
    let (speaker,message)=if game.objective_at.is_some_and(|time|game.time-time<5.0) {
        ("ELARA'S NOTEBOOK","THE ROOTS CARRY SOUND TO THE RELAY. FOLLOW THE ARCH.")
    } else if game.survey_markers==3 && game.survey_gate<OPEN_TIME {
        ("SURVEY ARCHIVE","THREE TONES MATCH. ARCHIVE OPENING.")
    } else if game.time<4.8 {
        ("ELARA'S FIELD NOTE","THE ROOTS ANSWER LOW, THEN MIDDLE, THEN HIGH.")
    } else { return None };
    Some(RadioCue {speaker,message,portrait:PortraitCue::None})
}

fn light(color:u32,pos:Point,depth:f32,roof:bool)->u32 {
    let lantern=light_pool(pos.x,pos.y,point(12.5,13.5),10.0);
    let archive=light_pool(pos.x,pos.y,point(19.0,7.0),5.5);
    let gain=(0.74-depth*0.024).max(0.39);
    let ambient=if roof {0.62} else {1.0};
    let channel=|shift,glow:f32| ((((color>>shift)&255_u32) as f32)*gain+glow*ambient).min(255.0) as u32;
    rgb(channel(16, 20.0*archive+18.0*lantern),
        channel(8, 41.0*lantern+15.0*archive),
        channel(0, 68.0*lantern+44.0*archive))
}
