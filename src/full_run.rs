use super::*;
use std::collections::VecDeque;
use std::io::{BufWriter,Write};
use std::process::{Command,Stdio};

const FPS:usize=30;
const DT:f32=1.0/FPS as f32;

enum Goal {
    Pickup(Point),
    Enemy(usize),
    Control { stand:Point, tile:(usize,usize) },
    BoardLift,
    Exit,
}
impl Goal {
    fn target(&self,g:&Game)->Point {
        match *self {
            Self::Pickup(p)=>p,
            Self::Enemy(i)=>g.ants[i].pos,
            Self::Control {stand,..}=>stand,
            Self::BoardLift=>point(21.5,20.5),
            Self::Exit=>if g.door_open() { EXIT_LANDING } else { EXIT_APPROACH },
        }
    }

    fn reached(&self,g:&Game)->bool {
        match *self {
            Self::Pickup(p)=>distance(g.pos,p)<0.40,
            Self::Enemy(i)=>g.ants[i].hp==0,
            Self::Control {tile:ARMORY_SWITCH,..}=>g.armory_open(),
            Self::Control {tile:CACHE_DOOR,..}=>g.cache_open(),
            Self::Control {tile:LIFT_SWITCH,..}=>g.lift_boarding() || g.lift_ride>0.0,
            Self::Control {..}=>false,
            Self::BoardLift=>g.lift_ride>=LIFT_ASCENT,
            Self::Exit=>g.finished,
        }
    }
}

fn turn(g:&mut Game,target:Point,dt:f32)->f32 {
    let desired=(target.y-g.pos.y).atan2(target.x-g.pos.x);
    let delta=(desired-g.angle+std::f32::consts::PI)
        .rem_euclid(std::f32::consts::TAU)-std::f32::consts::PI;
    let max_turn=0.085*(dt/DT);
    g.angle+=delta.clamp(-max_turn,max_turn);
    delta.abs()
}

fn follow(g:&mut Game,map:&Map,path:&mut VecDeque<Point>,target:Point,speed:f32,dt:f32) {
    if path.is_empty() {
        *path=route(map,g.pos,target,g.core).into();
        path.push_back(target);
    }
    if let Some(&next)=path.front() {
        let d=distance(g.pos,next);
        if d<0.013 { path.pop_front(); }
        else if turn(g,next,dt)<0.78 {
            let ratio=(speed*dt/d).min(1.0);
            let delta=point((next.x-g.pos.x)*ratio,(next.y-g.pos.y)*ratio);
            g.walk_player(map,delta.x,delta.y);
        }
    }
}

pub fn playthrough(map:&Map)->Result<Vec<Game>,String> { run(map,true,FPS) }

pub fn check_main_route(map:&Map)->Result<(),String> {
    run(map,false,FPS).map(|_|())
}

fn run(map:&Map,all_secrets:bool,fps:usize)->Result<Vec<Game>,String> {
    let mut goals=vec![
        Goal::Pickup(PISTOL),
        Goal::Enemy(4),
        Goal::Control {stand:point(7.5,13.5),tile:ARMORY_SWITCH},
        Goal::Enemy(11),
        Goal::Pickup(VEST),
        Goal::Pickup(CELL),
        Goal::Enemy(0),
        Goal::Enemy(5),
        Goal::Enemy(6),
        Goal::Pickup(MEDKIT),
        Goal::Enemy(3),
        Goal::Control {stand:point(18.5,5.5),tile:CACHE_DOOR},
        Goal::Pickup(CACHE),
        Goal::Pickup(VAULT_CELLS),
        Goal::Enemy(1),
        Goal::Enemy(7),
        Goal::Enemy(8),
        Goal::Pickup(VAULT_MEDKIT),
        Goal::Pickup(AMBER),
        Goal::Enemy(2),
        Goal::Pickup(RAIL_CELLS),
        Goal::Enemy(9),
        Goal::Enemy(10),
        Goal::Control {stand:point(16.5,19.5),tile:LIFT_SWITCH},
        Goal::BoardLift,
        Goal::Pickup(LIFT_CELLS),
        Goal::Pickup(LIFT_MEDKIT),
        Goal::Exit,
    ];
    if !all_secrets {
        goals.retain(|goal|match goal {
            Goal::Control {..}|Goal::Enemy(9..=11)|Goal::BoardLift=>false,
            Goal::Pickup(p)=>[VEST,CACHE,LIFT_CELLS,LIFT_MEDKIT].into_iter()
                .all(|hidden|distance(hidden,*p)>0.01),
            _=>true,
        });
    }
    let dt=1.0/fps as f32;
    let mut g=Game::new();
    let mut frames=vec![g.clone();fps];
    let mut stage=0;
    let mut path=VecDeque::new();
    let mut next_shot=0;
    let mut pause=0;
    for frame in 0..fps*210 {
        if stage==goals.len() || g.hp==0 || g.finished { break; }
        if goals[stage].reached(&g) {
            stage+=1;
            path.clear();
            pause=if stage<goals.len() && matches!(goals[stage],Goal::BoardLift) {0} else {fps/3};
            continue;
        }
        let old=g.pos;
        let level=g.level(map);
        let boarding=matches!(goals[stage],Goal::BoardLift);
        let target=g.ants.iter().enumerate()
            .filter(|(i,a)| a.hp>0 && g.enemy_active(*i) && !boarding
                && (all_secrets || !matches!(goals[stage],Goal::Exit)))
            .map(|(_,a)| (a.pos,distance(g.pos,a.pos)))
            .filter(|(p,d)| *d<if g.ammo>0 && g.owned {8.1} else {2.35} && visible(&level,g.pos,*p,g.core))
            .min_by(|a,b| a.1.total_cmp(&b.1));
        if let Some((pos,_))=target {
            if g.owned && g.ammo>0 && g.tool!=Tool::Resonator { g.equip(Tool::Resonator); }
            if g.ammo==0 && g.tool!=Tool::Tongue { g.equip(Tool::Tongue); }
            if turn(&mut g,pos,dt)<0.06 && frame>=next_shot && g.swap<=0.0 {
                g.attack(&level);
                next_shot=frame+if g.tool==Tool::Resonator { (fps*3).div_ceil(4) } else { fps*2/5 };
            }
        } else if let Goal::Control {stand,tile}=goals[stage] {
            if distance(g.pos,stand)<0.14 {
                if turn(&mut g,point(tile.0 as f32+0.5,tile.1 as f32+0.5),dt)<0.08 {
                    g.use_control(&level);
                    path.clear();
                }
            } else {
                follow(&mut g,&level,&mut path,stand,3.55,dt);
            }
        } else if boarding && g.on_lift() {
            path.clear();
        } else if matches!(goals[stage],Goal::Exit) && !g.door_open() && distance(g.pos,EXIT_APPROACH)<0.14 {
            if turn(&mut g,point(EXIT_APPROACH.x,23.0),dt)<0.08 && g.door==0.0 {
                g.use_exit(&level);
                path.clear();
            }
        } else if pause>0 {
            pause-=1;
        } else {
            let target=goals[stage].target(&g);
            follow(&mut g,&level,&mut path,target,if boarding {5.6} else {3.55},dt);
        }
        g.update_gait(old,dt);
        g.finish_step(&level,dt);
        frames.push(g.clone());
        g.sound=None;
        g.ant_sound=None;
    }
    let success=if all_secrets {g.complete_clear()}
        else {g.finished && g.hp>0 && g.secrets()==0 && g.items()==Chapter::BURROW.item_total()-4};
    if !success {
        return Err(format!("Clear failed, stage {}, position {:?}, HP {}, kills {}, items {}, current goal {:?}, waypoint {:?}, foes {:?}",
            stage,g.pos,g.hp,g.kills(),g.items(),goals.get(stage).map(|p|p.target(&g)),path.front(),
            g.ants.iter().map(|a|(a.pos,a.hp)).collect::<Vec<_>>()));
    }
    let result=if all_secrets {"100% CLEAR"} else {"MAIN ROUTE"};
    println!("{result}. Kills {}/{}, items {}/{}, secrets {}/{}, time {:.1}s, health {}%.",
        g.kills(),g.ants.len(),g.items(),Chapter::BURROW.item_total(),g.secrets(),SECRET_TOTAL,g.time,g.hp);
    g.sound=None;
    g.ant_sound=None;
    append_results(&mut frames,g,fps*5,fps);
    Ok(frames)
}

fn append_results(frames:&mut Vec<Game>,mut g:Game,count:usize,fps:usize) {
    for index in 1..=count {
        g.results_age=index as f32/fps as f32;
        frames.push(g.clone());
    }
}

pub fn record(map:&Map,discord:bool)->Result<(),String> {
    let frames=playthrough(map)?;
    let (rate,buffer,file)=if discord {
        ("1300k","2200k","AmberRun-100-Discord.mp4")
    } else {
        ("1800k","3000k","AmberRun-First-Burrow-100.mp4")
    };
    encode_frames(map,&frames,file,rate,buffer,FPS)
}

pub fn record_clear_60(map:&Map)->Result<(),String> {
    const CAPTURE_FPS:usize=60;
    let frames=run(map,true,CAPTURE_FPS)?;
    let bitrate=discord_rate(frames.len(),CAPTURE_FPS);
    encode_frames(map,&frames,"AmberRun-First-Burrow-100-60FPS.mp4",&bitrate,&bitrate,CAPTURE_FPS)
}

fn discord_rate(frame_count:usize,fps:usize)->String {
    let seconds=frame_count.div_ceil(fps);
    format!("{}k",(145_000/seconds).saturating_sub(96).min(3200))
}

#[derive(Clone,Copy,Debug)]
enum FoundryAction {
    Walk(Point),
    Fight(usize,bool),
    Secret(usize,(usize,usize)),
    Lever,
    InspectLever,
}

fn arena_run(map:&Map,chapter:Chapter,previous:Option<&Game>)->Result<Vec<Game>,String> {
    use FoundryAction::*;
    const CAPTURE_FPS:usize=60;
    const STEP:f32=1.0/CAPTURE_FPS as f32;
    let mut g=chapter.begin(previous);
    let mut actions=if chapter==Chapter::FOUNDRY {
        vec![
            Walk(foundry::CELLS),Walk(point(12.5,7.5)),Walk(foundry::SUPPLIES[0].pos),
            Walk(foundry::FIRING_STEP),Fight(0,false),Fight(2,false),Fight(7,false),
            Walk(point(17.5,7.4)),Secret(0,foundry::GALLERY_PANEL),Walk(foundry::GALLERY_CACHE),
            Walk(foundry::SUPPLIES[1].pos),Fight(1,false),Walk(foundry::SERVICE_BEND),Fight(6,true),
            Walk(point(5.5,13.5)),Secret(1,foundry::STORE_PANEL),Walk(foundry::STORE_RIVETS),Walk(foundry::STORE_ARMOR),
            Walk(point(8.5,16.5)),Walk(foundry::SUPPLIES[3].pos),Fight(3,true),
            Walk(point(12.5,13.5)),Secret(2,foundry::BYPASS_PANEL),Walk(foundry::BYPASS_CACHE),Walk(point(15.5,13.5)),
            Walk(foundry::SUPPLIES[2].pos),Walk(foundry::AMMO),Fight(8,true),Walk(foundry::AID),
            Fight(11,true),Fight(12,false),Walk(point(24.85,17.5)),
            Lever,InspectLever,Fight(10,true),Fight(5,true),Fight(4,true),Fight(9,false),Walk(point(23.5,22.55)),
        ]
    } else if chapter==Chapter::RELAY {
        vec![
            Walk(relay::SUPPLIES[0].pos),Fight(0,false),
            Walk(point(8.5,20.5)),Secret(0,relay::LISTENING_PANEL),Walk(relay::LISTENING_AID),Walk(relay::LISTENING_CELLS),
            Walk(relay::SUPPLIES[1].pos),
            Walk(relay::PATROLS[0].0.0),Walk(relay::PATROLS[0].0.1),
            Fight(1,true),Fight(3,true),Fight(2,false),
            Walk(relay::SUPPLIES[2].pos),Walk(relay::SUPPLIES[3].pos),
            Fight(13,true),Fight(14,true),
            Walk(point(14.5,15.5)),Secret(1,relay::INSULATOR_PANEL),Walk(relay::CACHE_ARMOR),
            Fight(4,true),Walk(relay::SUPPLIES[4].pos),Walk(point(23.5,19.5)),Walk(relay::SUPPLIES[5].pos),
            Fight(5,false),Fight(7,true),Fight(8,true),Walk(point(26.5,12.5)),Secret(2,relay::DEAD_DROP_PANEL),Fight(6,true),
            Walk(relay::DROP_RIVETS),Walk(relay::DROP_ARMOR),
            Walk(relay::SUPPLIES[6].pos),Walk(relay::LEDGER),
            Fight(10,false),Walk(relay::SUPPLIES[8].pos),Fight(9,true),Fight(11,true),
            Walk(point(20.5,13.5)),Walk(point(20.5,15.5)),Walk(point(5.35,17.5)),
            Lever,InspectLever,Fight(12,true),Walk(relay::SUPPLIES[9].pos),Walk(point(6.5,13.23)),
        ]
    } else {
        vec![
            Walk(roots::HEAL),Fight(6,true),Fight(0,true),Fight(5,true),Fight(1,false),Fight(2,false),Walk(roots::HEAL),Walk(roots::SUPPLIES[0].pos),Walk(roots::CELLS),
            Walk(point(26.5,21.5)),Secret(0,roots::HOLLOW_PANEL),Walk(roots::HOLLOW_ARMOR),
            Walk(point(27.5,17.5)),Secret(3,roots::BONUS_PANEL),Fight(13,true),Walk(roots::BONUS_ARMOR),Walk(roots::BONUS_AID),
            Walk(roots::SUPPLIES[1].pos),
            Walk(roots::RIVETS),Fight(7,true),Fight(8,true),Walk(roots::SUPPLIES[2].pos),
            Fight(14,false),Fight(15,true),
            Walk(point(21.5,19.5)),Secret(1,roots::SAP_PANEL),Walk(roots::SAP_CELLS),
            Fight(3,false),Walk(roots::SUPPLIES[3].pos),
            Walk(point(12.5,16.5)),Secret(2,roots::SURVEY_PANEL),Walk(roots::SURVEY_RIVETS),
            Fight(4,true),Walk(point(11.5,21.5)),Walk(point(11.5,22.5)),Walk(roots::SEED),Fight(11,false),Fight(12,true),Walk(point(9.5,22.5)),Walk(point(9.5,21.5)),
            Walk(point(9.5,17.5)),Lever,InspectLever,Walk(point(9.5,18.5)),Fight(9,true),Walk(point(7.5,18.5)),
            Fight(10,true),Walk(roots::SUPPLIES[4].pos),Walk(point(6.5,20.5)),
        ]
    };
    let (patrols,previous)=match chapter {
        Chapter::FOUNDRY=>(foundry::PATROLS,11),
        Chapter::ROOTS=>(roots::PATROLS,14),
        Chapter::RELAY=>(relay::PATROLS,13),
        _=>unreachable!("arena needs patrol routes"),
    };
    let after=actions.iter().position(|action|matches!(action,Fight(i,_) if *i==previous))
        .expect("patrol approach");
    let patrol_end=after+patrols.iter().map(|(_,foes)|2+foes.len()).sum::<usize>();
    actions.splice(after..after,patrols.iter().flat_map(|&((ammo,aid),ref foes)| {
        [Walk(ammo),Walk(aid)].into_iter().chain(foes.clone().map(|index|Fight(index,true)))
    }));
    let (lever_x,lever_y)=chapter.lever().expect("arena needs a lever");
    let mut frames=vec![g.clone();CAPTURE_FPS/2];
    let mut path=VecDeque::new();
    let mut action=0;
    let mut action_frames=0;
    let mut ranged_hits=0;
    let mut close_hits=0;
    let mut moved_spitter=None;
    let mut flanked=None;
    let mut lever_red=None;
    let mut lever_green=None;
    let mut pulses=Vec::new();
    for _ in 0..CAPTURE_FPS*420 {
        if g.finished || g.hp==0 || action==actions.len() { break; }
        let level=g.level(map);
        let old=g.pos;
        let dodge=g.acid.iter().filter(|acid| !acid.splash).find_map(|acid| {
            let approach=point(g.pos.x-acid.pos.x,g.pos.y-acid.pos.y);
            let facing=approach.x*acid.velocity.x+approach.y*acid.velocity.y;
            let cross=approach.x*acid.velocity.y-approach.y*acid.velocity.x;
            (facing>0.0 && distance(g.pos,acid.pos)<1.9 && cross.abs()<1.55)
                .then_some(point(-acid.velocity.y,acid.velocity.x))
        });
        let mut dodged=false;
        if matches!(actions[action],Fight(..)) {
            if let Some(side)=dodge {
                for direction in [1.0,-1.0] {
                    let step=point(side.x*direction,side.y*direction);
                    let landing=point(old.x+step.x*0.17,old.y+step.y*0.17);
                    if !clear(&level,landing,g.core) || !level.legal_step(old,landing) { continue; }
                    g.walk_player(&level,step.x*STEP,step.y*STEP);
                    dodged=g.pos!=old;
                    if dodged { path.clear(); break; }
                }
            }
        }
        let first_patrol=patrols[0].1.start;
        let first_threat=if (after..patrol_end).contains(&action) {0} else {first_patrol};
        let nearby_patrol=(first_threat..g.ants.len())
            .filter(|&i|g.enemy_active(i) && g.ants[i].hp>0 && g.ants[i].alerted)
            .map(|i|(g.ants[i].pos,distance(g.pos,g.ants[i].pos)))
            .filter(|&(target,range)|range<3.0 && visible(&level,g.pos,target,g.core))
            .min_by(|a,b|a.1.total_cmp(&b.1));
        let done=if dodged { false } else if let Some((target,range))=nearby_patrol {
            path.clear();
            let tool=if g.riveter && g.rivets>0 && range<=2.65 {Tool::Riveter}
                else if g.ammo>0 {Tool::Resonator} else {Tool::Tongue};
            if tool!=g.tool && g.swap==0.0 { g.equip(tool); }
            if turn(&mut g,target,STEP)<0.042 && g.swap==0.0 { g.attack(&level); }
            false
        } else {match actions[action] {
            Walk(target)=>{
                follow(&mut g,&level,&mut path,target,2.95,STEP);
                distance(g.pos,target)<0.14
            }
            Fight(index,close)=>{
                if g.ants[index].hp==0 { true } else {
                    let target=g.ants[index].pos;
                    let tool=if close && g.riveter && g.rivets>0 {Tool::Riveter}
                        else if g.ammo>0 {Tool::Resonator} else {Tool::Tongue};
                    if tool!=g.tool && g.swap==0.0 { g.equip(tool); }
                    let reach=match tool {Tool::Riveter=>1.70,Tool::Tongue=>2.30,Tool::Resonator=>8.55};
                    let range=distance(g.pos,target);
                    let enemy=&g.ants[index];
                    if enemy.warden && enemy.charge>0.0 && range<2.1 {
                        let heading=enemy.heading;
                        let side=point(-heading.sin(),heading.cos());
                        let original=g.pos;
                        for sign in [1.0,-1.0] {
                            g.walk_player(&level,side.x*sign*STEP*4.5,side.y*sign*STEP*4.5);
                            if distance(g.pos,original)>0.025 { break; }
                        }
                    }
                    if g.enemy_active(index) && range<=reach && visible(&level,g.pos,target,g.core) {
                        path.clear();
                        if turn(&mut g,target,STEP)<0.042 && g.swap==0.0 {
                            let before=g.ants[index].hp;
                            g.attack(&level);
                            if g.ants[index].hp<before {
                                if g.tool==Tool::Riveter && range<=2.15 { close_hits+=1; }
                                if g.tool==Tool::Resonator && range>=4.1 && g.ants[index].spitter { ranged_hits+=1; }
                            }
                        }
                    } else {
                        if action_frames%20==0 {path.clear();}
                        follow(&mut g,&level,&mut path,target,2.90,STEP);
                    }
                    false
                }
            }
            Secret(index,(x,y))=>{
                if turn(&mut g,point(x as f32+0.5,y as f32+0.5),STEP)<0.05 {
                    g.use_control(&level);
                }
                g.secret_progress[index].0>=OPEN_TIME
            }
            Lever=>{
                if turn(&mut g,point(lever_x as f32+0.5,lever_y as f32+0.5),STEP)<0.05 && g.use_control(&level) {
                    lever_red.get_or_insert(frames.len());
                }
                g.door_open()
            }
            InspectLever=>{
                lever_green.get_or_insert(frames.len());
                action_frames>=CAPTURE_FPS*2/3
            }
        }};
        if done { action+=1; action_frames=0; path.clear(); } else { action_frames+=1; }
        g.update_gait(old,STEP);
        g.finish_step(&level,STEP);
        if g.sound==Some(Sound::Pulse) { pulses.push(frames.len()); }
        for ant in &g.ants[..chapter.foes()] {
            if !ant.moving || ant.combat_position.is_none() { continue; }
            if ant.spitter { moved_spitter.get_or_insert(g.time); } else { flanked.get_or_insert(g.time); }
        }
        frames.push(g.clone());
        g.sound=None;
        g.ant_sound=None;
    }
    let showed_tactics=close_hits>0 && ranged_hits>0;
    if !g.finished || g.kills()!=chapter.foes() || !g.complete_clear() || (chapter==Chapter::FOUNDRY && !showed_tactics) {
        println!("Uncollected items: {:?}",chapter.definition().pickups.iter().zip(&g.collected)
            .filter(|(_,taken)|!**taken).map(|(pickup,_)|pickup.pos).collect::<Vec<_>>());
        println!("Remaining foes: {:?}",g.ants.iter().enumerate().filter(|(i,ant)|ant.hp>0 && g.enemy_active(*i))
            .map(|(i,ant)|(i,ant.pos,ant.hp)).collect::<Vec<_>>());
        return Err(format!("{} failed at {:?}, position {:?}, HP {}, kills {}, items {}, secrets {}, ammunition {}/{}, hits at range {ranged_hits}, close hits {close_hits}, relocation {moved_spitter:?}, flank {flanked:?}",
            chapter.title(),actions.get(action),g.pos,g.hp,g.kills(),g.items(),g.secrets(),g.ammo,g.rivets));
    }
    println!("{}: {}/{} foes, {}/{} items, {}/{} secrets, {:.1} s, {}% HP, total {:.1} s.",chapter.title(),
        g.kills(),chapter.foes(),g.items(),chapter.item_total(),g.secrets(),chapter.definition().secret_total,
        g.time,g.hp,g.episode_time+g.time);
    if let (Some(spitter),Some(melee))=(moved_spitter,flanked) {
        println!("Tactical movement at {:.2} s (spitter) and {:.2} s (melee).",spitter+0.5,melee+0.5);
    }
    if let Some(min_pulse_gap)=pulses.windows(2).map(|pair|pair[1]-pair[0]).min() {
        if min_pulse_gap<CAPTURE_FPS*3/4 { return Err("The pistol fires before 0.75 seconds".into()); }
        println!("Minimum pistol spacing {:.2} s.",min_pulse_gap as f32/CAPTURE_FPS as f32);
    }
    if let (Some(red),Some(green))=(lever_red,lever_green) {
        println!("Lever at {:.2} s, green at {:.2} s.",red as f32/CAPTURE_FPS as f32,green as f32/CAPTURE_FPS as f32);
    }
    append_results(&mut frames,g,CAPTURE_FPS*3,CAPTURE_FPS);
    Ok(frames)
}

pub fn check_foundry_arena()->Result<(),String> {
    arena_run(&foundry::layout(),Chapter::FOUNDRY,None).map(|_|())
}

pub fn record_foundry_arena()->Result<(),String> {
    const CAPTURE_FPS:usize=60;
    let map=foundry::layout();
    let frames=arena_run(&map,Chapter::FOUNDRY,None)?;
    let bitrate=discord_rate(frames.len(),CAPTURE_FPS);
    encode_frames(&map,&frames,"previews/Aardvarkland-The-Molting-Works-100percent.mp4",&bitrate,&bitrate,CAPTURE_FPS)
}

fn check_carry(previous:&Game,entry:&Game)->Result<(),String> {
    let definition=entry.chapter.definition();
    if entry.pos!=definition.entry || entry.hp!=previous.hp || entry.armor!=previous.armor
        || entry.ammo!=previous.ammo.max(definition.carry_min_cells) || entry.owned!=previous.owned
        || entry.riveter!=previous.riveter || entry.rivets!=previous.rivets || entry.tool!=previous.tool
        || (entry.episode_time-previous.episode_time-previous.time).abs()>0.001
        || entry.items()!=0 || entry.secrets()!=0 || entry.core {
        return Err(format!("{} fails campaign carry-over",entry.chapter.title()));
    }
    Ok(())
}

fn descent(previous:Option<&Game>)->Result<Vec<Game>,String> {
    let foundry=Chapter::FOUNDRY;
    let roots=foundry.next().ok_or("Missing map after the foundry")?;
    let mut frames=arena_run(&foundry.layout(),foundry,previous)?;
    if let Some(old)=previous { check_carry(old,&frames[0])?; }
    let exit=frames.last().expect("foundry contains frames");
    let next=arena_run(&roots.layout(),roots,Some(exit))?;
    check_carry(exit,&next[0])?;
    println!("Whispering Roots starts {:.2} s into the foundry recording.",frames.len() as f32/60.0);
    frames.extend(next);
    Ok(frames)
}

fn campaign_to_roots()->Result<Vec<Game>,String> {
    let opening=Chapter::BURROW;
    let opening_run=playthrough(&opening.layout())?;
    if opening.next()!=Some(Chapter::FOUNDRY) {
        return Err("The chapter list does not lead from The Amber Run into the foundry".into());
    }
    check_actor_spacing(&opening_run)?;
    let later=descent(opening_run.last())?;
    check_actor_spacing(&later)?;
    Ok(later)
}

fn relay_continuation()->Result<Vec<Game>,String> {
    let earlier=campaign_to_roots()?;
    let previous=earlier.last().ok_or("Whispering Roots contains no frames")?;
    let chapter=previous.chapter.next().filter(|chapter|*chapter==Chapter::RELAY)
        .ok_or("Whispering Roots does not lead into The Echo Relay")?;
    let frames=arena_run(&chapter.layout(),chapter,Some(previous))?;
    check_carry(previous,&frames[0])?;
    check_actor_spacing(&frames)?;
    println!("Campaign carry verified on all three transitions.");
    Ok(frames)
}

pub fn check_campaign_saves()->Result<(),String> {
    use checkpoint::Checkpoint;
    let path=Checkpoint::path().map_err(|error|error.to_string())?;
    let opening=playthrough(&Chapter::BURROW.layout())?;
    let mut previous=opening.last().ok_or("Missing E1M1 result")?.clone();
    for chapter in Chapter::all().skip(1) {
        let map=chapter.layout();
        let entry=chapter.begin(Some(&previous));
        let expected=Checkpoint::from_entry(&entry);
        expected.write(&path).map_err(|error|error.to_string())?;
        checkpoint::verify_new_process(expected)?;
        let restored=Checkpoint::load(&path).map_err(|error|error.to_string())?.ok_or("Missing checkpoint")?.resume();
        check_carry(&previous,&restored)?;
        let replay=arena_run(&map,chapter,Some(&previous))?;
        if replay.first().is_none_or(|frame|Checkpoint::from_entry(frame)!=Checkpoint::from_entry(&restored)) {
            return Err("Saved and live entry differ".into());
        }
        check_actor_spacing(&replay)?;
        previous=replay.last().ok_or("Empty checkpoint playthrough")?.clone();
        println!("{} resumes after process exit with entry HP {}, armor {}, cells {}, rivets {}.",
            chapter.title(),restored.hp,restored.armor,restored.ammo,restored.rivets);
    }
    Ok(())
}

pub fn check_descent()->Result<(),String> { relay_continuation().map(|_|()) }

pub fn check_roots()->Result<(),String> {
    let frames=arena_run(&roots::layout(),Chapter::ROOTS,None)?;
    let gate=roots::SEED_GATE;
    let base=roots::layout();
    if frames.iter().any(|g| {
        let map=g.level(&base);
        solid(&map,gate.0 as i32,gate.1 as i32,g.core)!=(g.core_gate<OPEN_TIME)
            || (!g.core && (g.enemy_active(11) || g.enemy_active(12)))
    }) {
        return Err("The seed shortcut or its encounter activates before collection".into());
    }
    check_actor_spacing(&frames)
}

fn check_actor_spacing(frames:&[Game])->Result<(),String> {
    for g in frames {
        for (index,ant) in g.ants.iter().enumerate().filter(|(i,ant)|ant.hp>0 && g.enemy_active(*i)) {
            if distance(g.pos,ant.pos)+0.001<PLAYER_RADIUS+ant.radius() {
                return Err(format!("Player and enemy {index} overlap at {:.2} s",g.time));
            }
            if g.ants[..index].iter().enumerate().any(|(other_index,other)|
                other.hp>0 && g.enemy_active(other_index) && distance(ant.pos,other.pos)+0.001<ant.radius()+other.radius()) {
                return Err(format!("Enemy {index} overlaps another at {:.2} s",g.time));
            }
        }
    }
    Ok(())
}

pub fn check_bodies()->Result<(),String> {
    let map=Chapter::BURROW.layout();
    let mut g=Game::new();
    for ant in &mut g.ants { ant.hp=0; }
    g.pos=point(4.5,17.5);
    g.angle=0.0;
    g.ants[0]=Ant::new(point(5.5,17.5),true);
    g.walk_player(&map,2.4,0.0);
    if g.pos.x>=5.5 || distance(g.pos,g.ants[0].pos)<PLAYER_RADIUS+g.ants[0].radius() {
        return Err("Player movement tunnels through a living ant".into());
    }
    g.ants[0].hp=0;
    g.walk_player(&map,2.4,0.0);
    if g.pos.x<=5.5 { return Err("A defeated ant blocks the passage".into()); }
    g.ants[0]=Ant::new(point(5.1,17.5),true);
    g.ants[1]=Ant::new(point(6.0,17.5),true);
    g.ants[0].heading=0.0;
    g.ants[0].charge=0.4;
    for _ in 0..45 {
        g.tick_world(&map,1.0/120.0);
        check_actor_spacing(std::slice::from_ref(&g))?;
    }
    if g.ants[0].pos.x<5.2 || g.ants[0].pos.x>=g.ants[1].pos.x {
        return Err("Ant charge fails to stop behind another live ant".into());
    }
    let map=Chapter::RELAY.layout();
    let mut relay=Chapter::RELAY.begin(None);
    let spawn=9;
    for (index,ant) in relay.ants.iter_mut().enumerate() {
        if index!=spawn {ant.hp=0;}
    }
    let position=relay.ants[spawn].pos;
    relay.pos=point(position.x-0.8,position.y);
    relay.walk_player(&map,0.8,0.0);
    if distance(relay.pos,position)>0.01 || relay.enemy_active(spawn) {
        return Err("A dormant ant blocks the relay passage".into());
    }
    relay.core=true;
    relay.activate_ants();
    if relay.enemy_active(spawn) {return Err("An ant wakes up on top of the player".into());}
    relay.walk_player(&map,-0.8,0.0);
    relay.activate_ants();
    if !relay.enemy_active(spawn) {return Err("Unblocked relay ant failed to activate".into());}
    relay.walk_player(&map,0.8,0.0);
    check_actor_spacing(&[relay])?;
    println!("Swept movement, ant charge, dormant activation and passage over defeated ants verified.");
    Ok(())
}

pub fn check_relay()->Result<(),String> {
    let base=relay::layout();
    let mut trial=Chapter::RELAY.begin(None);
    trial.ants[1]=Ant::warden(point(13.5,16.5));
    trial.ants[1].heading=0.0;
    trial.pos=point(15.0,16.5);
    trial.hit_ant(1,30);
    if trial.ants[1].hp!=80 || trial.ants[1].flinch!=0.0 {
        return Err("The Warden cannot brace against frontal fire".into());
    }
    trial.ants[1].recovery=1.0;
    trial.hit_ant(1,30);
    trial.ants[1].recovery=0.0;
    trial.pos=point(13.5,18.0);
    trial.hit_ant(1,30);
    if trial.ants[1].hp!=20 {
        return Err("The Warden remains armored after a lunge or from the side".into());
    }
    if !solid(&trial.level(&base),19,14,false) || trial.enemy_active(9) {
        return Err("The relay ambush starts before the ledger is found".into());
    }
    trial.pos=relay::LEDGER;
    trial.objective();
    if !trial.core || !trial.enemy_active(9) || !solid(&trial.level(&base),19,14,true) {
        return Err("The ledger fails to start the return passage encounter".into());
    }
    trial.core_gate=OPEN_TIME;
    if solid(&trial.level(&base),19,14,true) || solid(&trial.level(&base),20,14,true) {
        return Err("The relay return gate fails to open".into());
    }
    let frames=arena_run(&base,Chapter::RELAY,None)?;
    if !frames.iter().any(|g|g.ants.iter().any(|ant|ant.warden && ant.charge>0.0)) {
        return Err("The Relay route never exercises a Warden charge".into());
    }
    println!("Warden armor, open flanks, charge and ledger ambush verified.");
    check_actor_spacing(&frames)
}

pub fn record_relay_routes()->Result<(),String> {
    const FPS:usize=60;
    const STEP:f32=1.0/FPS as f32;
    let map=relay::layout();
    let mut frames=Vec::new();
    for (tool,waypoints) in [
        (Tool::Resonator,&[relay::FRONT_LANE][..]),
        (Tool::Riveter,&[point(13.5,20.5),point(16.5,20.5),relay::FLANK_LANE][..]),
    ] {
        let mut g=Chapter::RELAY.begin(None);
        g.pos=point(10.5,19.5);
        g.angle=0.0;
        g.time=10.0;
        g.tool=tool;
        g.ammo=60;
        g.rivets=16;
        for (i,ant) in g.ants.iter_mut().enumerate() {
            if !matches!(i,1|2) { ant.hp=0; ant.shattered=true; }
        }
        let start=frames.len();
        let mut tick=|g:&mut Game,old:Point| {
            g.update_gait(old,STEP);
            g.tick_world(&map,STEP);
            frames.push(g.clone());
            g.sound=None;
            g.ant_sound=None;
        };
        for &target in waypoints {
            let mut path=VecDeque::new();
            for _ in 0..FPS*5 {
                if distance(g.pos,target)<0.10 { break; }
                let old=g.pos;
                follow(&mut g,&map,&mut path,target,4.2,STEP);
                tick(&mut g,old);
            }
            if distance(g.pos,target)>=0.10 { return Err(format!("Relay route blocked at {target:?}")); }
        }
        for index in [1,2] {
            let mut path=VecDeque::new();
            for frame in 0..FPS*18 {
                if g.ants[index].hp==0 || g.hp==0 { break; }
                let old=g.pos;
                let target=g.ants[index].pos;
                let sight=visible(&map,g.pos,target,g.core);
                let distance=distance(g.pos,target);
                if !sight || (tool==Tool::Riveter && distance>2.6) {
                    if frame%15==0 { path.clear(); }
                    follow(&mut g,&map,&mut path,target,3.8,STEP);
                } else if turn(&mut g,target,STEP)<0.05 {
                    g.attack(&map);
                }
                tick(&mut g,old);
            }
            if g.ants[index].hp!=0 || g.hp==0 { return Err(format!("Relay route failed at ant {index}")); }
        }
        for _ in 0..FPS { let old=g.pos; tick(&mut g,old); }
        println!("Relay route cleared in {:.2} s, {} HP.",(frames.len()-start) as f32/FPS as f32,g.hp);
    }
    let rate=discord_rate(frames.len(),FPS);
    encode_frames(&map,&frames,"E1M4-Two-Routes.mp4",&rate,&rate,FPS)
}

pub fn record_new_galleries()->Result<(),String> {
    const FPS:usize=60;
    const STEP:f32=1.0/FPS as f32;
    let mut frames=Vec::new();
    for (chapter,stops) in [
        (Chapter::FOUNDRY,&[point(19.5,7.5),point(22.5,5.5),point(27.5,5.5),point(29.5,10.5),point(19.5,9.5)][..]),
        (Chapter::ROOTS,&[point(16.5,16.5),point(16.5,10.5),point(17.5,8.5),point(23.5,9.5),point(25.5,12.5),point(24.5,16.5)][..]),
        (Chapter::RELAY,&[point(8.5,17.5),point(8.5,11.5),point(11.5,9.5),point(16.5,7.5),point(16.5,12.5),point(11.5,15.5)][..]),
    ] {
        let map=chapter.layout();
        let mut g=chapter.begin(None);
        g.pos=stops[0];
        g.view_floor=map.floor(g.pos);
        g.time=10.0;
        g.angle=(stops[1].y-g.pos.y).atan2(stops[1].x-g.pos.x);
        for ant in &mut g.ants { ant.hp=0; ant.shattered=true; }
        frames.extend(std::iter::repeat_n(g.clone(),FPS/2));
        for &target in &stops[1..] {
            let mut path=VecDeque::new();
            for _ in 0..FPS*8 {
                if distance(g.pos,target)<0.10 { break; }
                let old=g.pos;
                follow(&mut g,&map,&mut path,target,4.0,STEP);
                g.update_gait(old,STEP);
                g.tick_world(&map,STEP);
                frames.push(g.clone());
            }
            if distance(g.pos,target)>=0.10 { return Err(format!("Gallery route blocked at {target:?}")); }
        }
    }
    let rate=discord_rate(frames.len(),FPS);
    encode_frames(&foundry::layout(),&frames,"E1M2-E1M4-New-Galleries.mp4",&rate,&rate,FPS)
}

fn relay_death_capture(map:&Map,fps:usize,starting_health:u8)->Result<Vec<Game>,String> {
    let mut g=Chapter::RELAY.begin(None);
    g.time=20.0;
    g.pos=point(16.5,19.5);
    g.view_floor=map.floor(g.pos);
    g.angle=0.0;
    g.hp=starting_health;
    g.armor=0;
    for ant in &mut g.ants { ant.hp=0; ant.shattered=true; }
    g.ants[1]=Ant::warden(point(18.35,19.5));
    g.ants[1].heading=std::f32::consts::PI;
    let mut frames=Vec::new();
    let mut low_frames=0;
    let mut first_hit=None;
    let mut death=None;
    let dt=1.0/fps as f32;
    for i in 0..fps*12 {
        if g.hp>0 {
            let previous_hp=g.hp;
            g.tick_world(map,dt);
            if g.hp<previous_hp && g.hurt>0.0 { first_hit.get_or_insert(i); }
            if (1..=25).contains(&g.hp) { low_frames+=1; }
        }
        if g.hp==0 {
            death.get_or_insert(i);
            g.death_age=(g.death_age+dt).min(1.0);
        }
        frames.push(g.clone());
        g.sound=None;
        g.ant_sound=None;
        if death.is_some_and(|start|i-start>=fps*2) { break; }
    }
    let first_hit=first_hit.ok_or("The damage capture never takes a real hit")?;
    let death=death.ok_or("The damage capture never reaches death")?;
    if low_frames<fps || frames.last().is_none_or(|frame|frame.death_age<1.0) {
        return Err("The damage capture misses low health or the completed camera fall".into());
    }
    println!("Damage reel: first hit at {:.2} s, death at {:.2} s, low HP shown for {:.2} s.",
        first_hit as f32/fps as f32,death as f32/fps as f32,low_frames as f32/fps as f32);
    Ok(frames)
}

pub fn record_portrait_damage()->Result<(),String> {
    const FPS:usize=60;
    let map=relay::layout();
    let frames=relay_death_capture(&map,FPS,100)?;
    let mut health:Vec<_>=frames.iter().map(|g|g.hp).collect();
    health.dedup();
    println!("Health progression: {health:?}");
    encode_frames(&map,&frames,"Anthill-Portrait-Damage-100-to-0.mp4","3800k","3800k",FPS)
}

pub fn record_portrait_idle()->Result<(),String> {
    const FPS:usize=60;
    let map=relay::layout();
    let mut g=Chapter::RELAY.begin(None);
    g.time=3.2;
    for ant in &mut g.ants { ant.hp=0; ant.shattered=true; }
    let frames:Vec<_>=(0..6*FPS).map(|_| {
        let frame=g.clone();
        g.tick_world(&map,1.0/FPS as f32);
        frame
    }).collect();
    encode_frames(&map,&frames,"Anthill-Portrait-Idle-Source.mp4","3800k","3800k",FPS)
}

pub fn record_portrait_sequence()->Result<(),String> {
    const FPS:usize=60;
    const SEGMENT_FRAMES:usize=192;
    let map=relay::layout();
    let mut scene=Chapter::RELAY.begin(None);
    for ant in &mut scene.ants { ant.hp=0; ant.shattered=true; }
    let mut frames=Vec::new();
    for hp in [100,85,70,55,40,25,9] {
        let mut g=scene.clone();
        g.hp=hp;
        g.time=5.85;
        for i in 0..SEGMENT_FRAMES {
            if i==127 {
                g.hurt=combat::PLAYER_HURT_TIME;
                g.portrait_hurt=combat::PORTRAIT_HURT_TIME;
                g.hurt_side=1.0;
            }
            frames.push(g.clone());
            g.tick_world(&map,1.0/FPS as f32);
        }
    }
    scene.hp=0;
    for i in 0..FPS*2 {
        scene.death_age=(i as f32/FPS as f32).min(1.0);
        frames.push(scene.clone());
    }
    encode_frames(&map,&frames,"Anthill-Portrait-Sequence-Source.mp4","3800k","3800k",FPS)
}

fn relay_profile_capture(map:&Map,fps:usize)->Result<Vec<Game>,String> {
    relay_spitter_capture(map,fps,false)
}

fn relay_spitter_capture(map:&Map,fps:usize,front:bool)->Result<Vec<Game>,String> {
    let mut g=Chapter::RELAY.begin(None);
    g.time=20.0;
    g.pos=point(16.5,19.65);
    g.view_floor=map.floor(g.pos);
    g.angle=-FRAC_PI_2;
    for ant in &mut g.ants { ant.hp=0; ant.shattered=true; }
    g.ants[2]=Ant::spitter(point(16.5,17.8));
    g.ants[2].heading=if front {FRAC_PI_2} else {0.0};
    g.ants[2].spit_target=Some(if front {g.pos} else {point(20.3,17.8)});
    g.ants[2].windup=0.79;
    let mut frames=Vec::new();
    let mut fired=false;
    for _ in 0..fps*2 {
        g.tick_world(map,1.0/fps as f32);
        fired|=g.acid.iter().any(|drop|!drop.splash);
        frames.push(g.clone());
        g.sound=None;
        g.ant_sound=None;
    }
    if !fired { return Err("The side-view spitter capture never launches acid".into()); }
    Ok(frames)
}

pub fn record_spitter_motion()->Result<(),String> {
    const FPS:usize=60;
    let map=relay::layout();
    let mut frames=relay_spitter_capture(&map,FPS,true)?;
    frames.extend(relay_profile_capture(&map,FPS)?);
    encode_frames(&map,&frames,"Spitter-motion.mp4","2600k","3800k",FPS)
}

pub fn record_warden_motion()->Result<(),String> {
    let map=relay::layout();
    let frames=ant_reaction_capture(&map,3,false)?;
    encode_frames(&map,&frames,"Warden-E1M4.mp4","2600k","3800k",60)
}

pub fn record_ant_reactions()->Result<(),String> {
    let map=relay::layout();
    let mut frames=Vec::new();
    for species in 0..4 {
        frames.extend(ant_reaction_capture(&map,species,species%2==1)?);
    }
    let rate=discord_rate(frames.len(),60);
    encode_frames(&map,&frames,"E1M4-Ant-Reactions.mp4",&rate,&rate,60)
}

fn ant_reaction_capture(map:&Map,species:usize,side:bool)->Result<Vec<Game>,String> {
    const FPS:usize=60;
    let mut g=Chapter::RELAY.begin(None);
    g.pos=point(16.5,19.65);
    g.view_floor=map.floor(g.pos);
    g.angle=-FRAC_PI_2;
    g.owned=true;
    g.riveter=true;
    g.rivets=8;
    g.ammo=30;
    for ant in &mut g.ants { ant.hp=0; ant.shattered=true; }
    let position=point(16.5,17.8);
    g.ants[2]=match species {
        0=>Ant::new(position,false),
        1=>Ant::new(position,true),
        2=>Ant::spitter(position),
        _=>Ant::warden(position),
    };
    // Keep the preview subject in frame for both hits and an intact fall.
    g.ants[2].hp=90;
    g.ants[2].heading=if side {0.0} else {FRAC_PI_2};
    g.ants[2].recovery=20.0;
    let mut frames=Vec::new();
    for (tool, shots) in [(Tool::Resonator,1),(Tool::Riveter,1),(Tool::Resonator,8)] {
        g.equip(tool);
        for i in 0..FPS*(shots+1) {
            if i>=FPS && i%FPS==0 && g.ants[2].hp>0 {
                let before=g.ants[2].hp;
                g.attack(map);
                if g.ants[2].hp>=before { return Err(format!("Ant {species} shot missed: {before} HP")); }
            }
            frames.push(g.clone());
            g.sound=None;
            g.ant_sound=None;
            g.tick_world(map,1.0/FPS as f32);
        }
    }
    if g.ants[2].hp>0 || g.ants[2].shattered { return Err(format!("Ant {species} reel missed intact death")); }
    let end=frames.iter().position(|g|g.ants[2].hp==0).unwrap()+FPS*2;
    frames.truncate(end);
    Ok(frames)
}

pub fn record_relay_remains()->Result<(),String> {
    const FPS:usize=60;
    const STEP:f32=1.0/FPS as f32;
    let map=relay::layout();
    let mut g=Chapter::RELAY.begin(None);
    g.time=20.0;
    let overlook=point(16.5,20.45);
    let focus=point(16.80,18.4);
    g.pos=overlook;
    g.view_floor=map.floor(g.pos);
    g.angle=-FRAC_PI_2;
    for ant in &mut g.ants { ant.hp=0; ant.shattered=true; }
    g.ants[0]=Ant::new(point(16.15,18.65),false);
    g.ants[3]=Ant::new(point(17.25,19.05),true);
    // Keep both subjects within one camera view while exercising the normal weapons.
    for index in [0,3] { g.ants[index].recovery=9.0; }
    let mut frames=Vec::new();
    let mut tick=|g:&mut Game,old:Point| {
        g.update_gait(old,STEP);
        g.tick_world(&map,STEP);
        frames.push(g.clone());
        g.sound=None;
        g.ant_sound=None;
    };
    for _ in 0..FPS {
        let old=g.pos;
        turn(&mut g,focus,STEP);
        tick(&mut g,old);
    }
    for (index,tool) in [(0,Tool::Resonator),(3,Tool::Riveter)] {
        g.equip(tool);
        let mut shot=0;
        for _ in 0..FPS*7 {
            let old=g.pos;
            let target=g.ants[index].pos;
            if turn(&mut g,target,STEP)<0.035 {
                g.attack(&map);
                if matches!(g.sound,Some(Sound::Pulse|Sound::RivetShot)) { shot+=1; }
            }
            tick(&mut g,old);
            if g.ants[index].hp==0 { break; }
        }
        if shot==0 || g.ants[index].hp>0 || g.ants[index].shattered!=(tool==Tool::Riveter) {
            return Err(format!("The remains capture misses the expected kill for ant {index}: shots {shot}, HP {}, shattered {}",g.ants[index].hp,g.ants[index].shattered));
        }
        println!("{} kill at {:.2} s.",if index==0 {"Pistol"} else {"Riveter"},(g.time-20.0));
        for _ in 0..FPS*2 { let old=g.pos; turn(&mut g,focus,STEP); tick(&mut g,old); }
    }
    let corpse=g.ants[0].pos;
    let pieces=g.blood.iter().filter(|drop|drop.fragment>0 && drop.pattern!=255)
        .map(|drop|(drop.pos,drop.fragment,drop.landed)).collect::<Vec<_>>();
    if !(1..=3).all(|kind|pieces.iter().any(|&(_,fragment,landed)|landed && fragment==kind)) {
        return Err("The remains capture lost a kind of fragment before leaving".into());
    }
    let corner=point(6.5,22.45);
    for waypoint in [point(12.5,20.5),point(6.5,20.5),corner,
                     point(6.5,20.5),point(12.5,20.5),overlook] {
        let mut path=VecDeque::new();
        for _ in 0..FPS*8 {
            let old=g.pos;
            follow(&mut g,&map,&mut path,waypoint,3.8,STEP);
            tick(&mut g,old);
            if distance(g.pos,waypoint)<0.10 { break; }
        }
        if distance(g.pos,waypoint)>=0.10 { return Err(format!("Could not reach {waypoint:?}")); }
        if waypoint==corner && visible(&map,g.pos,corpse,g.core) {
            return Err("The remains never go out of sight".into());
        }
    }
    if g.ants[0].pos!=corpse || g.ants[0].shattered || g.ants[0].hp>0
        || !g.blood.iter().filter(|drop|drop.fragment>0 && drop.pattern!=255)
            .map(|drop|(drop.pos,drop.fragment,drop.landed)).eq(pieces) {
        return Err("Corpse or landed fragments moved while the player was away".into());
    }
    println!("Returned at {:.2} s. Corpse and all landed fragments persist.",g.time-20.0);
    g.equip(Tool::Tongue);
    for _ in 0..FPS*4 { let old=g.pos; turn(&mut g,focus,STEP); tick(&mut g,old); }
    let rate=discord_rate(frames.len(),FPS);
    encode_frames(&map,&frames,"previews/Aardvarkland-E1M4-Battle-Remains.mp4",&rate,&rate,FPS)
}

pub fn capture_store()->Result<(),String> {
    let area=relay::layout();
    let relay=relay_continuation()?;
    let profile=relay_profile_capture(&area,60)?;
    for (number,seconds) in [2.4,2.7,12.9,13.3,13.7,14.2,15.9,16.3,17.1,38.8,53.8,54.7,57.0,77.4,78.4,92.9].into_iter().enumerate() {
        let g=&relay[(seconds*60.0) as usize];
        let mut frame=vec![0;WIDTH*HEIGHT];
        render(&g.level(&area),g,&mut frame,false,true);
        write_preview(&format!("relay-{number:02}.bmp"),frame).map_err(|error|error.to_string())?;
    }
    for (number,index) in [33,46,49,56].into_iter().enumerate() {
        let g=&profile[index];
        let mut frame=vec![0;WIDTH*HEIGHT];
        render(&g.level(&area),g,&mut frame,false,true);
        write_preview(&format!("spitter-{number:02}.bmp"),frame).map_err(|error|error.to_string())?;
    }
    let first=playthrough(&Chapter::BURROW.layout())?;
    let base=Chapter::BURROW.layout();
    for (number,seconds) in [10.5,15.3,23.5,33.2,42.4,48.5,58.8,73.4].into_iter().enumerate() {
        let g=&first[(seconds*30.0) as usize];
        let mut frame=vec![0;WIDTH*HEIGHT];
        render(&g.level(&base),g,&mut frame,false,true);
        write_preview(&format!("burrow-{number:02}.bmp"),frame).map_err(|error|error.to_string())?;
    }
    let mut trailer=Vec::new();
    for (start,end) in [(0.8,4.0),(11.5,17.8),(37.0,40.8),(52.2,56.9)] {
        trailer.extend_from_slice(&relay[(start*60.0) as usize..(end*60.0) as usize]);
    }
    trailer.extend(profile);
    encode_frames(&area,&trailer,"Aardvarkland-Gameplay.mp4","3800k","3800k",60)
}

pub fn record_relay()->Result<(),String> {
    const CAPTURE_FPS:usize=60;
    let chapter=Chapter::RELAY;
    let map=chapter.layout();
    let mut frames=relay_continuation()?;
    let first_shatter=frames.iter().position(|g|g.ants.iter().any(|ant|ant.shattered))
        .ok_or("The 100% run never shows a lethal close-range Riveter blast")?;
    for (i,pair) in frames.windows(2).enumerate() {
        for (before,after) in pair[0].ants.iter().zip(&pair[1].ants) {
            if !before.shattered && after.shattered {
                let kind=if after.warden {"Warden"} else if after.spitter {"spitter"}
                    else if after.guard {"guard"} else {"worker"};
                println!("Riveter shatters {kind} at {:.2} s.",(i+1) as f32/CAPTURE_FPS as f32);
            }
        }
    }
    println!("First shatter at {:.2} s. Side-view attack starts at {:.2} s.",
        first_shatter as f32/CAPTURE_FPS as f32,frames.len() as f32/CAPTURE_FPS as f32);
    frames.extend(relay_profile_capture(&map,CAPTURE_FPS)?);
    println!("Damage reel starts at {:.2} s.",frames.len() as f32/CAPTURE_FPS as f32);
    frames.extend(relay_death_capture(&map,CAPTURE_FPS,45)?);
    let bitrate=discord_rate(frames.len(),CAPTURE_FPS);
    encode_frames(&map,&frames,"previews/Aardvarkland-The-Echo-Relay-Species-100percent.mp4",&bitrate,&bitrate,CAPTURE_FPS)
}

pub fn record_roots()->Result<(),String> {
    const CAPTURE_FPS:usize=60;
    let map=roots::layout();
    let frames=arena_run(&map,Chapter::ROOTS,None)?;
    let bitrate=discord_rate(frames.len(),CAPTURE_FPS);
    encode_frames(&map,&frames,"previews/Aardvarkland-Whispering-Roots-100percent.mp4",&bitrate,&bitrate,CAPTURE_FPS)
}

pub fn record_descent()->Result<(),String> {
    const CAPTURE_FPS:usize=60;
    let frames=descent(None)?;
    let bitrate=discord_rate(frames.len(),CAPTURE_FPS);
    encode_frames(&foundry::layout(),&frames,"Aardvarkland-Whispering-Roots-60FPS.mp4",&bitrate,&bitrate,CAPTURE_FPS)
}

pub fn record_campaign_clear()->Result<(),String> {
    const FPS:usize=60;
    let mut previous=None;
    for (index,chapter) in Chapter::all().enumerate() {
        let map=chapter.layout();
        let frames=if chapter==Chapter::BURROW { run(&map,true,FPS)? }
            else { arena_run(&map,chapter,previous.as_ref())? };
        if let Some(old)=&previous { check_carry(old,&frames[0])?; }
        check_actor_spacing(&frames)?;
        previous=frames.last().cloned();
        let rate=discord_rate(frames.len(),FPS);
        encode_frames(&map,&frames,&format!("Anthill-E1M{}-100.mp4",index+1),&rate,&rate,FPS)?;
    }
    Ok(())
}

pub fn record_weapons()->Result<(),String> {
    const CAPTURE_FPS:usize=60;
    let map=foundry::layout();
    let frames=weapon_capture(CAPTURE_FPS);
    encode_frames(&map,&frames,"AmberRun-Riveter-Arcade-Cycle.mp4","2800k","3800k",CAPTURE_FPS)
}

pub fn check_fps()->Result<(),String> {
    let map=foundry::layout();
    let frames=weapon_capture(FPS);
    let first_map=Chapter::BURROW.layout();
    let first_run=playthrough(&first_map)?;
    let mut window=desktop::Window::create(false)?;
    let mut pixels=vec![0;WIDTH*HEIGHT];
    render(&map,&frames[0],&mut pixels,false,true);
    for (name,level_map,gameplay,range,tab) in [
        ("Resonator",&map,&frames,18..78,false),
        ("Riveter",&map,&frames,FPS*4+18..FPS*4+78,false),
        ("Tab",&map,&frames,0..60,true),
        ("First burrow",&first_map,&first_run,FPS*14..FPS*18,false),
    ] {
        let mut fingerprint=0u64;
        for i in range.clone() {
            let g=&gameplay[i];
            render(&g.level(level_map),g,&mut pixels,tab,true);
            for &pixel in pixels.iter().step_by(17) {
                fingerprint=fingerprint.rotate_left(7)^u64::from(pixel);
            }
        }
        let start=Instant::now();
        let mut pacer=desktop::FramePacer::new();
        let mut frame_times=Vec::new();
        let mut world_time=0.0;
        let mut foreground_time=0.0;
        let mut present_time=0.0;
        let mut missed=0;
        loop {
            let frame_start=Instant::now();
            let index=(start.elapsed().as_secs_f64()*FPS as f64) as usize;
            if index>=range.len() { break; }
            if !window.poll() { return Err("FPS benchmark was closed".into()); }
            let g=&gameplay[range.start+index];
            let level=g.level(level_map);
            let render_start=Instant::now();
            if tab {
                automap::render(&level,g,&mut pixels,1);
                world_time+=render_start.elapsed().as_secs_f64();
            } else {
                let (cy,wall)=scene::render(&level,g,&mut pixels,true);
                let foreground_start=Instant::now();
                world_time+=(foreground_start-render_start).as_secs_f64();
                render_foreground(&level,g,&mut pixels,true,1,cy,wall);
                foreground_time+=foreground_start.elapsed().as_secs_f64();
            }
            let present_start=Instant::now();
            window.present(&pixels,WIDTH,HEIGHT);
            present_time+=present_start.elapsed().as_secs_f64();
            if frame_start.elapsed().as_secs_f64()>1.0/60.0 { missed+=1; }
            pacer.wait();
            frame_times.push(frame_start.elapsed().as_secs_f64()*1000.0);
        }
        frame_times.sort_by(f64::total_cmp);
        let count=frame_times.len();
        println!("{name}: {:.1} FPS, p95 {:.1} ms ({WIDTH}x{HEIGHT}, CPU)",
            count as f64/start.elapsed().as_secs_f64(),frame_times[(count-1)*95/100]);
        let ms=1000.0/count as f64;
        println!("  scene/map {:.2} ms, weapon/UI {:.2} ms, present {:.2} ms; late {missed}/{count}; image {fingerprint:016x}",
            world_time*ms,foreground_time*ms,present_time*ms);
    }
    Ok(())
}

fn weapon_capture(fps:usize)->Vec<Game> {
    let map=foundry::layout();
    let mut frames=Vec::new();
    for tool in [Tool::Resonator,Tool::Riveter] {
        let mut g=foundry::begin(None);
        g.owned=true;
        g.riveter=true;
        g.rivets=5;
        g.tool=tool;
        if let Some(index)=g.chapter.definition().pickups.iter().position(|pickup| pickup.pos==foundry::AMMO) {
            g.collected[index]=true;
        }
        for ant in &mut g.ants { ant.pos=foundry::ENTRY; ant.hp=0; }
        let melee=tool==Tool::Riveter;
        let target=if melee {point(16.85,12.5)} else {point(18.5,10.5)};
        g.pos=if melee {point(15.15,12.5)} else {point(18.5,15.5)};
        g.angle=if melee {0.0} else {-FRAC_PI_2};
        g.view_floor=map.floor(g.pos);
        g.ants[2]=Ant::new(target,true);
        g.ants[2].recovery=1.35;
        for frame in 0..fps*4 {
            if frame==20*fps/FPS || frame==(if melee {64} else {40})*fps/FPS { g.attack(&map); }
            frames.push(g.clone());
            g.sound=None;
            g.ant_sound=None;
            g.tick_world(&map,1.0/fps as f32);
        }
    }
    frames
}

fn encode_frames(map:&Map,frames:&[Game],file:&str,rate:&str,buffer:&str,fps:usize)->Result<(),String> {
    let nonce=std::process::id();
    let silent=std::env::temp_dir().join(format!("aardvark-full-{nonce}.mp4"));
    let wavefile=std::env::temp_dir().join(format!("aardvark-full-{nonce}.wav"));
    let result=(||->std::io::Result<()> {
        let options=format!("{WIDTH}x{HEIGHT}");
        let mut encoder=Command::new("ffmpeg").args([
            "-hide_banner","-loglevel","error","-y","-f","rawvideo","-pixel_format","bgr0",
            "-video_size",&options,"-framerate",&fps.to_string(),"-i","pipe:0","-c:v","libx264",
            "-preset","fast","-crf","23","-maxrate",rate,"-bufsize",buffer,
            "-vf","scale=out_color_matrix=bt709:out_range=tv,format=yuv420p",
            "-pix_fmt","yuv420p","-colorspace","bt709","-color_primaries","bt709","-color_trc","bt709","-color_range","tv",
        ]).arg(&silent).stdin(Stdio::piped()).spawn()?;
        let mut stdin=BufWriter::new(encoder.stdin.take().ok_or_else(||std::io::Error::other("Missing video input"))?);
        let mut pixels=vec![0;WIDTH*HEIGHT];
        let mut raw=vec![0;WIDTH*HEIGHT*4];
        let mut audio_track=vec![0i16;frames.len()*audio::RATE/fps];
        let encode=(||->std::io::Result<()> {
            let maps=Chapter::all().map(Chapter::layout).collect::<Vec<_>>();
            for (i,g) in frames.iter().enumerate() {
                let base=if g.chapter==frames[0].chapter {map} else {&maps[g.chapter.index()]};
                let level=g.level(base);
                render(&level,g,&mut pixels,false,true);
                for (bytes,pixel) in raw.chunks_exact_mut(4).zip(&pixels) {
                    bytes.copy_from_slice(&pixel.to_le_bytes());
                }
                stdin.write_all(&raw)?;
                let start=i*audio::RATE/fps;
                audio::mix(&mut audio_track[start..],g.sound.into_iter().chain(g.ant_sound));
            }
            stdin.flush()
        })();
        drop(stdin);
        let status=encoder.wait()?;
        encode?;
        if !status.success() { return Err(std::io::Error::other("Video encoding failed")); }
        let mut start=0;
        for section in frames.chunk_by(|a,b|a.chapter==b.chapter) {
            let end=start+section.len();
            audio::mix_music(&mut audio_track[start*audio::RATE/fps..end*audio::RATE/fps],section[0].chapter.score());
            start=end;
        }
        std::fs::write(&wavefile,audio::wave(&audio_track))?;
        let status=Command::new("ffmpeg").args(["-hide_banner","-loglevel","error","-y","-i"]).arg(&silent)
            .arg("-i").arg(&wavefile).args(["-c:v","copy","-c:a","aac","-b:a","96k","-movflags","+faststart",
                file]).status()?;
        if !status.success() { return Err(std::io::Error::other("Audio mux failed")); }
        Ok(())
    })();
    let _=std::fs::remove_file(silent);
    let _=std::fs::remove_file(wavefile);
    result.map_err(|e|e.to_string())
}
