use super::*;
use super::enemy_ai::EnemyTactics;
use Activation::*;
use PickupKind::*;

pub const ENTRY:Point=Point{x:6.5,y:5.5};
pub const RIVETER:Point=Point{x:8.5,y:13.5};
pub const AMMO:Point=Point{x:17.5,y:15.5};
pub const CELLS:Point=Point{x:13.5,y:5.5};
pub const SERVICE_AID:Point=point(24.5,17.5);
pub const AID:Point=Point{x:20.5,y:16.5};
pub const FIRING_STEP:Point=Point{x:17.5,y:8.5};
pub const SERVICE_BEND:Point=Point{x:8.5,y:13.5};
pub const WEST_GUARD:Point=Point{x:8.5,y:14.65};
pub const EAST_SPITTERS:[Point;2]=[Point{x:16.5,y:13.0},Point{x:19.15,y:13.6}];
pub const LEVER:(usize,usize)=(26,17);
pub const EXIT:(usize,usize)=(23,20);
const GATES:[(usize,usize);5]=[EXIT,(21,14),(22,14),(24,14),(26,19)];

pub const GALLERY_PANEL:(usize,usize)=(17,6);
pub const STORE_PANEL:(usize,usize)=(4,13);
pub const BYPASS_PANEL:(usize,usize)=(13,13);
pub const GALLERY_CACHE:Point=point(18.5,5.5);
pub const STORE_ARMOR:Point=point(3.5,12.5);
pub const STORE_RIVETS:Point=point(3.5,13.5);
pub const BYPASS_CACHE:Point=point(13.5,12.5);

const SECRETS:&[Secret]=&[
    Secret{name:"PRESS GALLERY",material:b'1',doors:&[GALLERY_PANEL],discovery:&[point(17.5,5.5)]},
    Secret{name:"TOOL LOCKER",material:b'2',doors:&[STORE_PANEL],discovery:&[STORE_RIVETS]},
    Secret{name:"FURNACE BYPASS",material:b'3',doors:&[BYPASS_PANEL,(14,13)],discovery:&[point(13.5,13.5),point(14.5,13.5)]},
];
const FOES:usize=SPAWNS.len();
pub const SUPPLIES:&[Pickup]=PICKUPS;
const PICKUPS:&[Pickup]=&[
    Pickup::new(point(16.5,7.5),Armor(25),0.62,0.58),
    Pickup::new(point(17.5,10.5),Aid(25),0.53,0.58),
    Pickup::new(point(15.5,16.5),Cells(12),0.57,0.58),
    Pickup::new(point(10.5,16.5),Rivets(5),0.60,0.58),
    Pickup::new(point(23.5,22.5),Armor(25),0.62,0.58),
    Pickup::new(CELLS,Cells(9),0.57,0.56),
    Pickup::new(RIVETER,Riveter(5),0.92,0.59),
    Pickup::new(AMMO,Rivets(5),0.60,0.58),
    Pickup::new(AID,Aid(35),0.53,0.62),
    Pickup::new(GALLERY_CACHE,Cells(16),0.57,0.58),
    Pickup::new(STORE_ARMOR,Vest(60),0.62,0.58),
    Pickup::new(STORE_RIVETS,Rivets(8),0.60,0.58),
    Pickup::new(BYPASS_CACHE,Rivets(6),0.60,0.58),
    Pickup::new(point(22.3,7.5),Rivets(15),0.38,0.36),
    Pickup::new(point(22.7,7.5),FirstAid(75),0.38,0.36),
    Pickup::new(point(23.3,3.5),Rivets(15),0.38,0.36),
    Pickup::new(point(23.7,3.5),FirstAid(75),0.38,0.36),
    Pickup::new(point(28.3,6.5),Rivets(15),0.38,0.36),
    Pickup::new(point(28.7,6.5),FirstAid(75),0.38,0.36),
    Pickup::new(point(29.3,9.5),Rivets(15),0.38,0.36),
    Pickup::new(point(29.7,9.5),FirstAid(75),0.38,0.36),
    Pickup::new(SERVICE_AID,FirstAid(35),0.53,0.58),
];
const SOLID_PROPS:[(usize,usize,u8);5]=[(5,9,b'M'),(12,12,b'X'),(19,10,b'X'),(25,18,b'M'),(24,22,b'Z')];
pub fn layout()->Map { Chapter::FOUNDRY.layout() }

fn tiles()->world::Tiles {
    let mut m=[[b'#';W];H];
    for (x1,y1,x2,y2) in [
        (5,4,13,6),(11,7,13,9),(5,7,6,14),(7,10,19,16),
        (20,15,25,19),(23,21,24,23),(21,13,22,13),(24,13,24,13),
        (14,7,19,7),(16,8,19,10),(17,5,18,5),(3,12,3,13),(27,18,27,19),
        // Casting galleries loop back into the existing foundry before the service gate.
        (20,6,22,7),(22,4,29,6),(27,7,29,9),(22,9,29,11),(19,9,21,9),
        (22,2,29,3),
        (30,4,30,11),
    ] {
        for row in &mut m[y1..=y2] { row[x1..=x2].fill(b'.'); }
    }
    for row in &mut m[11..=13] { row[13..=14].fill(b'#'); }
    for (x,y) in [(16,8),(18,8),(19,8),(7,10),(7,11),(7,12),(8,11),(11,12),(11,13),(16,14),
        (24,5),(28,8),(24,10),(26,10)] {
        m[y][x]=b'#';
    }
    m[5][14]=b'J';
    m[8][5]=b'K';
    m[15][11]=b'#';
    for row in &mut m[11..=13] { row[20]=b'X'; }
    m[17][22]=b'#';
    m[22][22]=b'Z';
    m[23][25]=b'Z';
    m[24][23]=b'Y';
    m[LEVER.1][LEVER.0]=b'T';
    for (x,y) in [(7,3),(15,6),(10,9),(26,16)] { m[y][x]=b'I'; }
    for (x,y,material) in SOLID_PROPS { m[y][x]=material; }
    m[12][13]=b'.';
    for secret in SECRETS {
        for &(x,y) in secret.doors { m[y][x]=secret.material; }
    }
    for (x,y) in GATES { m[y][x]=b'F'; }
    m
}

pub const PATROLS:&[((Point,Point),std::ops::Range<usize>)]=&[
    ((point(22.3,7.5),point(22.7,7.5)),13..21),
    ((point(23.3,3.5),point(23.7,3.5)),21..29),
    ((point(28.3,6.5),point(28.7,6.5)),29..37),
    ((point(29.3,9.5),point(29.7,9.5)),37..45),
];

const SPAWNS:&[Spawn]=&[
    Spawn::spitter(EAST_SPITTERS[0],Always),
    Spawn::guard(WEST_GUARD,Always),
    Spawn::spitter(EAST_SPITTERS[1],Always),
    Spawn::worker(point(12.35,15.5),Always),
    Spawn::worker(point(22.5,13.5),ExitOpen),
    Spawn::guard(point(24.5,13.5),ExitOpen),
    Spawn::worker(point(7.5,15.5),Always),
    Spawn::worker(point(13.45,10.5),Always),
    Spawn::guard(point(18.5,16.5),Always),
    Spawn::spitter(point(21.5,13.5),ExitOpen),
    Spawn::guard(point(27.5,18.5),ExitOpen),
    Spawn::worker(point(25.5,5.5),Always),
    Spawn::spitter(point(28.5,10.5),Always),
    Spawn::worker(point(22.5,4.5),Nearby),
    Spawn::worker(point(24.5,4.5),Nearby),
    Spawn::worker(point(26.5,4.5),Nearby),
    Spawn::worker(point(28.5,4.5),Nearby),
    Spawn::worker(point(22.5,5.5),Nearby),
    Spawn::worker(point(26.5,5.5),Nearby),
    Spawn::guard(point(28.5,5.5),Nearby),
    Spawn::worker(point(29.5,5.5),Buried),
    Spawn::worker(point(23.5,2.5),Nearby),
    Spawn::worker(point(25.5,2.5),Nearby),
    Spawn::worker(point(27.5,2.5),Nearby),
    Spawn::worker(point(29.5,2.5),Nearby),
    Spawn::worker(point(24.5,3.5),Nearby),
    Spawn::worker(point(26.5,3.5),Nearby),
    Spawn::guard(point(28.5,3.5),Nearby),
    Spawn::spitter(point(29.5,3.5),Nearby),
    Spawn::worker(point(26.5,6.5),Nearby),
    Spawn::worker(point(27.5,7.5),Nearby),
    Spawn::worker(point(28.5,7.5),Nearby),
    Spawn::worker(point(29.5,7.5),Nearby),
    Spawn::worker(point(30.5,5.5),Nearby),
    Spawn::worker(point(30.5,6.5),Nearby),
    Spawn::guard(point(30.5,8.5),Nearby),
    Spawn::worker(point(29.5,8.5),Nearby),
    Spawn::worker(point(24.5,9.5),Nearby),
    Spawn::worker(point(26.5,9.5),Nearby),
    Spawn::worker(point(28.5,9.5),Nearby),
    Spawn::worker(point(30.5,10.5),Nearby),
    Spawn::worker(point(24.5,11.5),Nearby),
    Spawn::worker(point(26.5,11.5),Nearby),
    Spawn::guard(point(28.5,11.5),Nearby),
    Spawn::spitter(point(30.5,11.5),Nearby),
];

// The high entrance, firing step and raised service floor overlook the foundry.
static GEOMETRY:Geometry=Geometry::flat()
    .floor_region((6,4,6,6),0.22).floor_region((7,4,7,6),0.44).floor_region((8,4,13,6),0.66)
    .floor_region((11,7,19,7),0.44)
    .floor_region((20,6,20,7),0.22)
    .floor_region((11,8,13,8),0.22).floor_region((16,8,19,8),0.22)
    .floor_region((16,4,19,6),0.66)
    .floor_region((9,12,11,14),0.22).floor_region((9,13,10,14),0.44)
    .ceiling_region((9,3,20,15),1.72);

pub const DEFINITION:MapDefinition=MapDefinition {
    map_extent: (32, 27),
    geometry:&GEOMETRY,
    save_id:"foundry",
    title:"THE MOLTING WORKS",score:music::Track::Foundry,par:65,
    tiles,entry:ENTRY,angle:0.0,loadout,carry_min_cells:9,radio:Some(radio),
    enemy_tactics:EnemyTactics::Tactical,
    spawns:SPAWNS, waves:&[],pickups:PICKUPS,
    exit:Exit {control:LEVER, tiles:&GATES, lever:true, requires:Always,
        reached:|pos|pos.y>22.35 && pos.x>23.0, required_label:"",status:"SHAFT GATE",results:"SHAFT REACHED"},
    update:None,secret_total:SECRETS.len(),secrets:SECRETS,burrow_mechanisms:false,
    shade:|color,pos,depth,_|heat(color,pos,depth),
};

fn loadout(g:&mut Game) {
    g.owned=true;
    g.tool=Tool::Resonator;
    g.ammo=18;
}

pub fn begin(previous:Option<&Game>)->Game { Chapter::FOUNDRY.begin(previous) }

pub fn secret_panel(material:u8,u:f32,v:f32)->u32 {
    let edge=u.min(1.0-u).min(v).min(1.0-v);
    let base=mine_material(if material==b'2' {1} else {0},u,v,if edge<0.035 {0.72} else {1.0});
    let handle=(u-0.72).abs()<0.027 && (0.50..0.62).contains(&v);
    let rivet=((u-0.16).abs()<0.020 || (u-0.84).abs()<0.020) && (v-0.24).abs()<0.021;
    if handle { 0x7d6856 } else if rivet { 0x605750 } else { base }
}

pub fn wall_lamp(u:f32,v:f32)->u32 {
    let x=(u-0.5).abs();
    if x<0.085 && (0.32..0.54).contains(&v) {
        if x>0.066 || (v*26.0).fract()<0.20 { return 0x594037; }
        return if x<0.032 {0xffcf82} else {0xba6b36};
    }
    if x<0.116 && (0.28..0.33).contains(&v) { return 0x815439; }
    mine_material(0,u,v,1.0+((0.3-x)*0.45-(v-0.45).abs()*0.43).max(0.0))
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

pub fn furnace(u:f32,v:f32)->u32 {
    if !(0.10..=0.90).contains(&u) || !(0.20..=0.79).contains(&v) {
        return mine_material(0,u,v,1.08);
    }
    let bars=(u*12.0).fract()<0.22 || (v-0.44).abs()<0.023 || (v-0.62).abs()<0.023;
    if bars { return if (u*12.0).fract()<0.07 {0xa06448} else {0x473238}; }
    let ember=((u*73.0).floor() as i32*11+(v*49.0).floor() as i32*29).rem_euclid(17);
    let heat=((v-0.32)*1.6).clamp(0.0,1.0);
    rgb((96.0+heat*107.0+ember as f32*2.0) as u32,(31.0+heat*67.0) as u32,17)
}

pub fn heat(color:u32,pos:Point,depth:f32)->u32 {
    let warm=light_pool(pos.x,pos.y,point(15.7,14.7),7.6);
    let service=if pos.x<11.4 {light_pool(pos.x,pos.y,point(7.7,13.6),3.7)} else {0.0};
    let gallery=if pos.y<12.3 {light_pool(pos.x,pos.y,point(16.5,7.1),5.2)} else {0.0};
    let lamp=light_pool(pos.x,pos.y,point(24.1,17.5),5.0);
    let scale=(0.79/(1.0+depth*0.058)).max(0.35);
    let channel=|shift:u32,tint:f32,fill:f32| {
        ((((color>>shift)&255) as f32)*scale*(1.0+tint)+fill).min(255.0) as u32
    };
    rgb(channel(16,warm*0.67,55.0*warm+18.0*lamp+28.0*service),
        channel(8,warm*0.31,23.0*warm+15.0*lamp+16.0*gallery+9.0*service),
        channel(0,lamp*0.35,7.0*warm+29.0*lamp+28.0*gallery))
}

pub fn route_plate(material:u8,u:f32,v:f32)->u32 {
    if !(0.13..=0.87).contains(&u) || !(0.27..=0.65).contains(&v) {
        return mine_material(0,u,v,1.08);
    }
    if u<0.17 || u>0.83 || v<0.31 || v>0.61 { return 0x91694c; }
    let x=u-0.5;
    let y=v-0.46;
    if material==b'Y' {
        let channel=(x-(y*11.0).sin()*0.06).abs()<0.025;
        let branch=(x.abs()+y*1.35-0.085).abs()<0.025 && y> -0.02 && x.abs()<0.19;
        if channel || branch {0xafbb79} else {0x34362b}
    } else if material==b'J' {
        let ring=(x*x+(y*1.35).powi(2)).sqrt();
        if (0.105..=0.136).contains(&ring) || (x.abs()<0.018 && y.abs()<0.13)
            || (y.abs()<0.013 && x.abs()<0.22) { 0x86c5bd } else { 0x20363a }
    } else {
        let rivet=[-0.18,0.0,0.18].into_iter().any(|offset| ((x-offset)/0.044).powi(2)+(y/0.064).powi(2)<1.0);
        if rivet { 0xf3b772 } else { 0x50342b }
    }
}

pub fn check()->Result<(Map,Game,Game,Game),String> {
    let map=layout();
    let mut g=begin(None);
    let require=|pass,message:&str| if pass {Ok(())} else {Err(message.to_string())};
    for (index,(stand,panel,entry)) in [
        (point(17.5,7.4),GALLERY_PANEL,point(17.5,5.5)),
        (point(5.5,13.5),STORE_PANEL,STORE_RIVETS),
        (point(12.5,13.5),BYPASS_PANEL,point(13.5,13.5)),
    ].into_iter().enumerate() {
        let mut secret_game=begin(None);
        secret_game.pos=stand;
        secret_game.angle=(panel.1 as f32+0.5-stand.y).atan2(panel.0 as f32+0.5-stand.x);
        require(solid(&map,panel.0 as i32,panel.1 as i32,false) && secret_game.use_control(&map),
            "A secret panel cannot be opened from its clue side")?;
        secret_game.tick_world(&map,OPEN_TIME/2.0);
        require(solid(&secret_game.level(&map),panel.0 as i32,panel.1 as i32,false),
            "A moving secret door admits the player too early")?;
        secret_game.tick_world(&map,OPEN_TIME/2.0);
        secret_game.objective();
        require(!secret_game.secret_progress[index].1,"A secret counts before entering the room")?;
        secret_game.pos=entry;
        secret_game.objective();
        secret_game.objective();
        require(secret_game.secret_progress[index].1 && secret_game.secrets()==1,
            "Entering a secret does not count exactly once")?;
    }
    let mut bypass=begin(None);
    bypass.secret_progress[2].0=OPEN_TIME;
    require(!route(&bypass.level(&map),point(12.5,13.5),point(15.5,13.5),false).is_empty()
        && visible(&bypass.level(&map),point(12.5,13.5),point(15.5,13.5),false),
        "The furnace bypass fails to connect both sides of the partition")?;
    println!("Three animated secret panels, discovery triggers, and the two-way furnace shortcut verified.");
    let lever_stand=point(25.5,17.5);
    let shaft=point(23.5,22.5);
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
        require(!visible(&map,point(18.5,7.5),target,false) && !visible(&map,SERVICE_BEND,target,false),
            "Gallery or service cover fails to block the spit lane")?;
    }
    require(distance(SERVICE_BEND,WEST_GUARD)<2.15 && visible(&map,SERVICE_BEND,WEST_GUARD,false),
        "Service bend lacks a close-range shot")?;
    let mut pursuit=begin(None);
    for ant in &mut pursuit.ants { ant.hp=0; }
    pursuit.pos=point(8.5,16.5);
    let distant=point(16.8,16.5);
    pursuit.ants[1]=Ant::new(distant,false);
    pursuit.angle=0.0;
    pursuit.tick_world(&map,0.02);
    require(!pursuit.ants[1].alerted,"The distant worker notices the player outside sight range")?;
    pursuit.attack(&map);
    require(pursuit.ants[1].alerted && pursuit.ants[1].last_seen==Some(pursuit.pos),
        "A distant hit does not alert the worker")?;
    for _ in 0..28 { pursuit.tick_world(&map,0.02); }
    require(distance(pursuit.ants[1].pos,distant)>0.25,"An alerted distant worker never pursues")?;
    pursuit.ants[1]=Ant::new(point(15.6,16.5),false);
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
                require(frame-last_volley>=71,"Spitters release their attacks too close together")?;
                require(frame-last_release[i]>=141,"A spitter fires again before its personal cooldown")?;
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
    reposition.pos=point(18.5,7.5);
    for _ in 0..210 { reposition.tick_world(&map,0.02); }
    require(distance(from,reposition.ants[0].pos)>1.0 && clear(&map,reposition.ants[0].pos,false),
        "The spitter does not reposition around gallery cover")?;
    let mut flank=begin(None);
    for i in (0..FOES).filter(|&i| i!=3) { flank.ants[i].hp=0; }
    flank.ants[3]=Ant::new(point(16.5,13.3),false);
    flank.pos=point(17.5,13.8);
    flank.tick_world(&map,0.02);
    flank.pos=point(16.5,16.5);
    let mut used_side=false;
    for _ in 0..220 {
        flank.tick_world(&map,0.02);
        used_side|=(flank.ants[3].pos.x-16.5).abs()>0.68;
    }
    if !used_side || flank.ants[3].pos.y<14.5 || !clear(&map,flank.ants[3].pos,false) {
        return Err(format!("The worker doesn't get around the furnace cover: {:?}",flank.ants[3].pos));
    }
    g.pos=RIVETER;
    g.objective();
    g.objective();
    g.tick_equip(SWAP_TIME);
    require(g.tool==Tool::Riveter && g.rivets==5 && g.ammo==18,"Riveter pickup changes the wrong ammo pool")?;
    g.pos=point(15.15,12.5);
    g.view_floor=map.floor(g.pos);
    g.angle=0.0;
    for ant in &mut g.ants { ant.hp=0; }
    g.ants[2]=Ant::new(point(16.5,12.5),true);
    let mut pistol=g.clone();
    pistol.equip(Tool::Resonator);
    pistol.tick_equip(SWAP_TIME);
    pistol.attack(&map);
    require(pistol.ants[2].hp==GUARD_HP-PULSE_DAMAGE && pistol.ammo==17 && pistol.rivets==5,
        "Resonator changes the wrong ammo pool or damage")?;
    let mut riveter=g.clone();
    riveter.attack(&map);
    require(riveter.ants[2].hp<GUARD_HP-PULSE_DAMAGE*2 && riveter.rivets==4 && riveter.ammo==18,
        "Riveter fails close-range advantage")?;
    let mut reload=riveter.clone();
    reload.attack(&map);
    require(reload.rivets==4,"Riveter fires during its reload")?;
    reload.sound=None;
    reload.tick_world(&map,0.44);
    require(reload.sound==Some(Sound::RivetRack),"Riveter reload sound is missing")?;

    let mut far=g.clone();
    far.pos=point(18.5,15.5);
    far.angle=-FRAC_PI_2;
    far.ants[2].pos=point(18.5,10.5);
    far.attack(&map);
    let scattered=GUARD_HP-far.ants[2].hp;
    far.equip(Tool::Resonator);
    far.tick_equip(SWAP_TIME);
    far.attack(&map);
    require(scattered>0 && scattered<PULSE_DAMAGE && GUARD_HP-far.ants[2].hp-scattered==PULSE_DAMAGE,
        "Resonator does not win over the spread at longer range")?;

    g.pos=lever_stand;
    g.angle=0.0;
    g.ants[4]=SPAWNS[4].create();
    g.ants[5]=SPAWNS[5].create();
    require(!g.enemy_active(5) && g.use_control(&map),"The service lever or ambush is unavailable")?;
    require(solid(&g.level(&map),EXIT.0 as i32,EXIT.1 as i32,false),"Service gate skips its animation")?;
    let red=|color:u32| (color>>16)&255;
    let green=|color:u32| (color>>8)&255;
    let opening_lamp=control_surface(0.5,0.3,LeverState::new(OPEN_TIME*0.75,true));
    let open_lamp=control_surface(0.5,0.3,LeverState::new(OPEN_TIME,true));
    require(red(opening_lamp)>green(opening_lamp) && green(open_lamp)>red(open_lamp),
        "Lever turns green before the service gate opens")?;
    for _ in 0..45 { g.tick_world(&map,0.02); }
    let open=g.level(&map);
    require(g.enemy_active(4) && !g.enemy_active(5) && !route(&open,lever_stand,shaft,false).is_empty(),
        "The service gate fails to expose the exit or staggers its ambush incorrectly")?;
    g.tick_world(&open,enemy_ai::ENCOUNTER_INTERVAL);
    require(g.enemy_active(5),"The second service gate reinforcement never joins")?;
    g.pos=shaft;
    g.objective();
    require(g.finished,"The foundry cannot be completed")?;
    println!("Foundry layout, stair collision, loadout, separate ammo, close spread, long-range pistol and service gate verified.");
    println!("Verified both route firing lanes, solid cover and pursuit after sight or a distant hit.");
    println!("Verified relocation behind cover, melee flanking and {releases} spaced spitter volleys.");
    println!("Same guard: pistol deals {PULSE_DAMAGE} at either test range, riveter deals {} up close and {scattered} farther away.",
        GUARD_HP-riveter.ants[2].hp);
    Ok((map,pistol,riveter,reload))
}

fn radio(g: &Game) -> Option<maps::RadioCue> {
    (g.time < 4.5).then_some(maps::RadioCue {
        speaker: "CELINE",
        message: "THE CONTROL PANEL IS DAMAGED. WATCH THE FOUNDRY.",
        portrait: if (0.35..1.60).contains(&g.time) {
            maps::PortraitCue::Concern
        } else {
            maps::PortraitCue::None
        },
    })
}
