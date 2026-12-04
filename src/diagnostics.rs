use super::*;

fn map()->Map { burrow::layout() }
fn check_doors(map:&Map)->Result<(),String> {
    let mut g=Game::new();
    g.pos=point(7.5,13.5);
    g.angle=0.0;
    if !g.use_control(map) { return Err("Armory switch is unreachable".into()); }
    g.sound=None;
    if !g.use_control(map) || g.sound.is_some() {
        return Err("Repeated interaction interrupts the armory opening sound".into());
    }
    g.pos=point(18.5,5.5);
    g.angle=-FRAC_PI_2;
    if !g.use_control(map) { return Err("Cache door is unreachable".into()); }
    g.pos=AMBER;
    g.objective();
    g.pos=EXIT_APPROACH;
    g.angle=FRAC_PI_2;
    if !g.use_control(&g.level(map)) { return Err("Exit door is unreachable".into()); }
    let gates=[
        (b'A',ARMORY_DOOR),(b'C',CACHE_DOOR),(b'D',(DOOR_X,DOOR_Y)),(b'Q',(10,18)),
    ];
    let mut before=vec![0;WIDTH*HEIGHT];
    let mut during=vec![0;WIDTH*HEIGHT];
    let mut after=vec![0;WIDTH*HEIGHT];
    render(&g.level(map),&g,&mut before,false,true);
    g.tick_world(map,OPEN_TIME/2.0);
    render(&g.level(map),&g,&mut during,false,true);
    for &(material,(x,y)) in &gates {
        if !g.door_motion(material).is_some_and(|open| (0.25..0.75).contains(&open))
            || !solid(&g.level(map),x as i32,y as i32,true) {
            return Err(format!("Door at {x},{y} fails to animate or opens collision too soon"));
        }
    }
    g.tick_world(map,OPEN_TIME);
    render(&g.level(map),&g,&mut after,false,true);
    let center=HEIGHT/2*WIDTH+WIDTH/2;
    if before[center]==after[center] || during[center]==before[center] {
        return Err("The exit animation does not reveal the passage below the moving panel".into());
    }
    for &(material,(x,y)) in &gates {
        if g.door_motion(material)!=Some(1.0) || solid(&g.level(map),x as i32,y as i32,true) {
            return Err(format!("Door at {x},{y} fails to clear the passage"));
        }
    }
    println!("Verified continuous opening and collision for armory, cache, exit and core gates");
    Ok(())
}

fn check_lift(map:&Map)->Result<(),String> {
    let mut g=Game::new();
    g.pos=point(16.5,19.5);
    g.angle=FRAC_PI_2;
    let require=|good,message:&str| if good {Ok(())} else {Err(message.to_string())};
    g.use_control(map);
    require(!g.lift_boarding(),"The lift starts without the amber core")?;
    g.core=true;
    require(g.use_control(map) && g.lift_boarding(),"The lift lever fails to arm")?;
    require(solid(&g.level(map),21,20,true),"Closed gate permits boarding")?;
    g.tick_world(map,OPEN_TIME/2.0);
    require(solid(&g.level(map),21,20,true),"A half-open gate permits boarding")?;
    g.tick_world(map,OPEN_TIME/2.0);
    require(!solid(&g.level(map),21,20,true) && solid(&g.level(map),21,21,true),
        "The boarding gate and upper landing are not interlocked")?;
    g.tick_world(map,LIFT_BOARD_TIME+0.01);
    require(!g.lift_boarding() && solid(&g.level(map),21,20,true),"An empty lift fails to reset")?;
    require(g.use_control(map) && g.lift_boarding(),"The lift cannot be retried")?;
    g.tick_world(map,OPEN_TIME);
    g.pos=point(21.5,20.5);
    g.objective();
    g.tick_world(map,LIFT_ASCENT/2.0);
    require(g.platform_height()>0.22 && g.platform_height()<0.44 && solid(&g.level(map),21,21,true),
        "The landing opens while the platform is rising")?;
    g.tick_world(map,LIFT_ASCENT);
    require(!solid(&g.level(map),21,21,true) && g.platform_height()==0.44,
        "The platform fails to reach the landing")?;
    println!("Verified lift power, timeout, retry, ascent and landing interlock");
    Ok(())
}

fn check_feedback()->Result<(),String> {
    let map=map();
    let mut g=Game::new();
    g.pos=point(4.5,17.5);
    g.view_floor=map.floor(g.pos);
    g.angle=0.0;
    for ant in &mut g.ants { ant.hp=0; }
    for spawn in [
        Ant::new(point(5.5,17.5),false),
        Ant::new(point(5.5,17.5),true),
        Ant::spitter(point(5.5,17.5)),
        Ant::warden(point(5.5,17.5)),
    ] {
        let species=spawn.species();
        g.ants[0]=spawn;
        g.ants[0].hp=30;
        g.ants[0].recovery=1.0;
        g.tool=Tool::Riveter;
        g.riveter=true;
        g.rivets=1;
        g.rivet_reload=0.0;
        g.blood.clear();
        g.attack(&map);
        if !g.ants[0].shattered || g.ants[0].hp!=0
            || !(1..=3).all(|kind|g.blood.iter().any(|drop|drop.fragment==kind)) {
            return Err("A close lethal Riveter blast fails to shatter a species".into());
        }
        let count=g.blood.len();
        for _ in 0..160 { g.tick_world(&map,1.0/60.0); }
        if g.blood.len()!=count || g.blood.iter().any(|drop|!drop.landed || drop.species!=species) {
            return Err("Species-specific remains do not persist on the floor".into());
        }
    }
    let stride=128*128*4*4;
    for (i,species) in ant_models::DEBRIS.chunks_exact(stride).enumerate() {
        if ant_models::DEBRIS[..i*stride].chunks_exact(stride).any(|other|other==species)
            || species.chunks_exact(stride/4).any(|piece|!piece.iter().skip(3).step_by(4).any(|&a|a>=110)) {
            return Err("Debris atlas contains an empty or shared species".into());
        }
    }
    g.hp=50;
    g.armor=0;
    for (pickup,expected) in [(PickupKind::Aid(25),0x35a04f),(PickupKind::Armor(25),0x3c7fce)] {
        if !pickup.collect(&mut g) || g.pickup_flash!=Some((expected,0.28)) {
            return Err("A health or armor pickup fails to trigger its screen tint".into());
        }
    }
    g.ants[0]=Ant::warden(point(5.5,17.5));
    g.ants[0].hp=9;
    g.ants[0].recovery=1.0;
    g.tool=Tool::Resonator;
    g.hit_ant(0,PULSE_DAMAGE);
    if g.ants[0].shattered || g.ants[0].hp>0 {
        return Err("A standard pistol kill fails to leave a normal corpse".into());
    }
    let slime_before=g.blood.iter().filter(|drop|drop.fragment==4).count();
    for _ in 0..45 { g.tick_world(&map,1.0/60.0); }
    if g.blood.iter().filter(|drop|drop.fragment==4).count()!=slime_before+4 {
        return Err("A normal death fails to leave a slime trail".into());
    }
    let mut silhouettes=Vec::new();
    for ant in [Ant::new(g.pos,false),Ant::new(g.pos,true),Ant::spitter(g.pos),Ant::warden(g.pos)] {
        let pose=ant_animation::SpritePose::new(&ant,0,0.0);
        let silhouette=(0..264).flat_map(|y|(0..288).map(move |x|(x,y)))
            .map(|(x,y)|pose.pixels[pose.sample(x,y)+3]>=pose.cutoff).collect::<Vec<_>>();
        if silhouettes.contains(&silhouette) { return Err("Two ant species have the same silhouette".into()); }
        silhouettes.push(silhouette);
    }
    let mut frame=vec![0;WIDTH*HEIGHT];
    let mut portraits=Vec::new();
    for (hp,hurt) in [(100,0.0),(100,0.22),(85,0.0),(70,0.0),(55,0.0),
                      (40,0.0),(25,0.0),(9,0.0),(9,0.22),(0,0.0)] {
        g.hp=hp;
        g.hurt=hurt;
        g.portrait_hurt=hurt;
        render_status(&mut frame,&g,true,1);
        let portrait=frame.chunks_exact(WIDTH).skip(STATUS_Y as usize+2)
            .flat_map(|row|row[470..586].iter().copied()).collect::<Vec<_>>();
        if portraits.contains(&portrait) { return Err("Two portrait states render identically".into()); }
        portraits.push(portrait);
    }
    g.death_age=0.0;
    render(&map,&g,&mut frame,false,true);
    let at_death=frame[..HUD as usize*WIDTH].to_vec();
    g.death_age=0.45;
    render(&map,&g,&mut frame,false,true);
    if at_death==frame[..HUD as usize*WIDTH] {
        return Err("The death camera never descends".into());
    }
    let mut timing=Game::new();
    timing.hurt=combat::PLAYER_HURT_TIME;
    timing.portrait_hurt=combat::PORTRAIT_HURT_TIME;
    timing.tick_combat_timers(0.30);
    if timing.hurt!=0.0 || timing.portrait_hurt<=0.0 {
        return Err("The portrait reaction should outlast the screen flash".into());
    }
    timing.tick_combat_timers(0.21);
    if timing.portrait_hurt!=0.0 {
        return Err("The portrait reaction did not expire".into());
    }
    println!("Four silhouettes, shattering for all species, portrait tiers and the death camera verified.");
    Ok(())
}

fn check_cover()->Result<(),String> {
    for (chapter,from,to) in [
        (Chapter::BURROW,point(2.5,16.5),point(4.5,16.5)),
        (Chapter::FOUNDRY,point(19.5,9.5),point(19.5,11.5)),
        (Chapter::ROOTS,point(14.5,19.5),point(16.5,19.5)),
        (Chapter::RELAY,point(13.5,16.5),point(13.5,18.5)),
    ] {
        let map=chapter.layout();
        let mut g=chapter.begin(None);
        g.pos=from;
        for ant in &mut g.ants { ant.hp=0; }
        g.ants[0]=Ant::new(to,false);
        let delta=point(to.x-from.x,to.y-from.y);
        let angle=delta.y.atan2(delta.x);
        for _ in 0..40 { walk(&map,&mut g.pos,delta.x/40.0,delta.y/40.0,false); }
        if !clear(&map,from,false) || !clear(&map,to,false) || distance(g.pos,from)>=0.5
            || visible(&map,from,to,false) || g.target(&map,angle,9.0,0.4).is_some() {
            return Err(format!("{} cover admits movement or a shot",chapter.title()));
        }
        g.ants[0].hp=0;
        g.pos=to;
        g.acid.push(Acid::new(&map,from,to));
        let hp=g.hp;
        for _ in 0..22 {
            g.tick_world(&map,0.02);
            if g.acid.iter().any(|drop|drop.splash) { break; }
        }
        if !g.acid.iter().any(|drop|drop.splash && distance(drop.pos,to)>0.5) || g.hp!=hp {
            return Err(format!("{} cover fails to block acid",chapter.title()));
        }
    }
    for chapter in Chapter::all() {
        let map=chapter.layout();
        let fresh=chapter.begin(None);
        for ant in &fresh.ants[..chapter.foes()] {
            if !clear(&map,ant.pos,false) {
                return Err(format!("{} enemy starts inside terrain at {:?}",chapter.title(),ant.pos));
            }
        }
        for (i,supply) in chapter.definition().pickups.iter().enumerate() {
            let footprint=0.29;
            for dx in [-footprint,footprint] {
                for dy in [-footprint,footprint] {
                    let p=point(supply.pos.x+dx,supply.pos.y+dy);
                    if solid(&map,p.x.floor() as i32,p.y.floor() as i32,false) || map.floor(p)!=map.floor(supply.pos) {
                        return Err(format!("{} pickup intersects terrain at {:?}",chapter.title(),supply.pos));
                    }
                }
            }
            let mut pickup=chapter.begin(None);
            pickup.hp=50;
            pickup.armor=0;
            pickup.pos=supply.pos;
            let items=pickup.items();
            if !matches!(supply.when,Activation::Always) {
                pickup.objective();
                if pickup.collected[i] {
                    return Err(format!("{} grants a locked pickup at {:?}",chapter.title(),supply.pos));
                }
                match supply.when {
                    Activation::CacheOpen => pickup.cache_door=OPEN_TIME,
                    _ => return Err(format!("{} pickup check needs a trigger at {:?}",chapter.title(),supply.pos)),
                }
            }
            pickup.objective();
            pickup.objective();
            if !pickup.collected[i] || pickup.items()!=items+1 {
                return Err(format!("{} pickup does not count once at {:?}",chapter.title(),supply.pos));
            }
        }
    }
    println!("Campaign cover blocks walking, hitscan and acid. Enemy and pickup placements verified.");
    Ok(())
}

fn check_layout(map:&Map)->Result<(),String> {
    let entries=burrow::PICKUPS.iter().map(|pickup| (pickup.pos,pickup.size*0.5,pickup.size))
        .collect::<Vec<_>>();
    for (index,&(pos,radius,height)) in entries.iter().enumerate() {
        let ground=map.floor(pos);
        for y in (pos.y-radius).floor() as i32..=(pos.y+radius).floor() as i32 {
            for x in (pos.x-radius).floor() as i32..=(pos.x+radius).floor() as i32 {
                let nearest=point(pos.x.clamp(x as f32,x as f32+1.0),pos.y.clamp(y as f32,y as f32+1.0));
                if distance(pos,nearest)>=radius { continue; }
                if solid(map,x,y,false) || (map.floor_at(x,y)-ground).abs()>0.001
                    || ground+height>map.ceiling_at(x,y) {
                    return Err(format!("Asset at {:.2},{:.2} intersects terrain at {x},{y}",pos.x,pos.y));
                }
            }
        }
        for &(other,other_radius,other_height) in &entries[..index] {
            let other_ground=map.floor(other);
            if ground<other_ground+other_height && other_ground<ground+height
                && distance(pos,other)<radius+other_radius+0.03 {
                return Err(format!("Assets at {:.2},{:.2} and {:.2},{:.2} overlap",pos.x,pos.y,other.x,other.y));
            }
        }
    }
    for boundary in -4..=4 {
        let u=boundary as f32;
        if mirrored_texel(u-0.0001)!=mirrored_texel(u+0.0001) {
            return Err(format!("Unequal repeating texture edges at {boundary}"));
        }
    }
    println!("Verified {} pickups against terrain and each other",burrow::PICKUPS.len());
    Ok(())
}

fn check_run(map:&Map)->bool {
    let mut g=Game::new();
    g.pos=EXIT_APPROACH;
    g.angle=FRAC_PI_2;
    if !g.use_exit(map) || g.door>0.0 { return false; }
    g=Game::new();
    for goal in [PISTOL,CELL,AMBER,EXIT_APPROACH] {
        for next in route(map,g.pos,goal,g.core) {
            let dx=(next.x-g.pos.x)/10.0;
            let dy=(next.y-g.pos.y)/10.0;
            for _ in 0..10 { walk(map,&mut g.pos,dx,dy,g.core); }
            if distance(g.pos,next)>0.01 { return false; }
        }
        g.objective();
    }
    if g.finished || !g.core || !g.owned || !g.collected[1] || g.ammo!=START_AMMO+CELL_AMMO { return false; }
    g.angle=FRAC_PI_2;
    if !g.use_exit(map) || g.door_open() || clear(map,point(4.5,22.5),true) { return false; }
    g.tick_world(map,OPEN_TIME);
    let level=g.level(map);
    if !clear(&level,point(4.5,22.5),true) { return false; }
    for _ in 0..28 { walk(&level,&mut g.pos,0.0,0.08,g.core); }
    g.objective();
    g.finished
}
fn check_motion(map:&Map)->bool {
    let mut g=Game::new();
    g.angle=0.0;
    g.move_player(map,1.0,0.0,false,0.02);
    if !(0.1..1.0).contains(&g.velocity.x) || g.pos.x<=START.x { return false; }
    for _ in 0..24 { g.move_player(map,1.0,0.0,false,0.02); }
    if g.velocity.x<3.6 || g.gait<0.5 { return false; }
    for _ in 0..30 { g.move_player(map,0.0,0.0,false,0.02); }
    if g.velocity.x.abs()>0.001 || g.gait>0.02 { return false; }
    for _ in 0..160 { g.move_player(map,-1.0,0.0,true,0.02); }
    if g.pos.x<2.18 || g.pos.x>2.32 || !clear(map,g.pos,false) || g.velocity.x!=0.0 {
        return false;
    }

    g.pos=PISTOL;
    g.objective();
    g.attack(map);
    if g.tool!=Tool::Tongue || g.tongue!=0.0 || g.ammo!=START_AMMO { return false; }
    g.tick_equip(SWAP_OUT+0.02);
    g.attack(map);
    if g.tool!=Tool::Resonator || g.pulse!=0.0 || g.ammo!=START_AMMO { return false; }
    g.tick_equip(SWAP_TIME);
    g.attack(map);
    if g.pulse<=0.0 || g.ammo!=START_AMMO-1 { return false; }
    g.equip(Tool::Tongue);
    g.tick_equip(SWAP_TIME);
    g.tool==Tool::Tongue
}
fn check_supplies(map:&Map)->bool {
    let mut g=Game::new();
    for ant in &mut g.ants[1..] { ant.hp=0; }
    g.pos=VEST;
    g.objective();
    g.objective();
    if g.armor!=50 || !g.collected[4] { return false; }

    g.pos=point(12.5,9.5);
    g.ants[0]=Ant::new(point(12.5,10.2),false);
    for _ in 0..34 { g.tick_world(map,0.02); }
    if g.armor!=50-WORKER_BITE/2 || g.hp!=PLAYER_HP-(WORKER_BITE-WORKER_BITE/2) { return false; }

    g.pos=MEDKIT;
    g.objective();
    g.objective();
    if g.hp!=100 || !g.collected[5] || g.items()!=2 { return false; }

    g.pos=point(12.5,9.5);
    g.angle=FRAC_PI_2;
    g.ants[0]=Ant::new(point(12.5,10.2),false);
    g.attack(map);
    if g.blood.is_empty() || g.blood.iter().any(|drop|drop.landed) { return false; }
    g.tongue=0.0;
    g.attack(map);
    g.tongue=0.0;
    g.attack(map);
    g.tongue=0.0;
    g.attack(map);
    if g.ants[0].hp!=0 || !g.blood.iter().any(|drop|drop.landed) { return false; }
    for _ in 0..50 { g.tick_world(map,0.02); }
    g.blood.iter().all(|drop|drop.landed) && g.ants[0].fall>=0.60
}
fn nursery_trial(map:&Map)->Result<Game,String> {
    let trial=|player:Point| {
        let mut g=Game::new();
        for ant in &mut g.ants { ant.hp=0; }
        g.ants[6]=Ant::spitter(point(17.5,9.5));
        g.pos=player;
        g.view_floor=map.floor(player);
        g
    };
    let mut preview=None;
    for position in [point(17.5,12.5),point(19.5,9.5)] {
        let mut g=trial(position);
        g.tick_world(map,0.02);
        if g.ants[6].spit_target!=Some(position) || g.ant_sound!=Some(Sound::Ant(AntSound::SpitWindup,true))
            || !g.acid.is_empty() || g.hp!=PLAYER_HP {
            return Err("The spitter fails to warn before firing".into());
        }
        let mut dodged=g.clone();
        dodged.pos=if position.y>10.0 {point(18.5,12.5)} else {point(19.5,10.5)};
        for _ in 0..91 { g.tick_world(map,0.02); dodged.tick_world(map,0.02); }
        if g.hp!=PLAYER_HP-ACID_DAMAGE || dodged.hp!=PLAYER_HP {
            return Err(format!("The acid attack fails hit or dodge verification from {position:?}"));
        }
        let mut visible_shot=trial(position);
        let target=visible_shot.ants[6].pos;
        visible_shot.angle=(target.y-position.y).atan2(target.x-position.x);
        for _ in 0..50 {
            visible_shot.tick_world(map,0.02);
            if !visible_shot.acid.is_empty() { break; }
        }
        let release=visible_shot.acid.first().ok_or("Projectile never enters the view")?;
        let (sin,cos)=visible_shot.ants[6].heading.sin_cos();
        let expected=point(target.x+cos*MOUTH_FORWARD-sin*MOUTH_OFFSET,
            target.y+sin*MOUTH_FORWARD+cos*MOUTH_OFFSET);
        if distance(release.pos,expected)>0.001 || (release.height-map.floor(target)-MOUTH_HEIGHT).abs()>0.001 {
            return Err("Projectile does not start between the mandibles".into());
        }
        preview=Some(visible_shot);
    }
    let mut blocked=trial(point(12.5,9.5));
    blocked.acid.push(Acid::new(map,point(17.5,9.5),blocked.pos));
    for _ in 0..15 { blocked.tick_world(map,0.02); }
    if !blocked.acid.iter().any(|drop|drop.splash && drop.pos.x>=17.0) || blocked.hp!=PLAYER_HP {
        return Err("The nursery pillar fails to block an acid projectile".into());
    }
    let mut guard=trial(point(17.5,11.8));
    guard.angle=-FRAC_PI_2;
    guard.tick_world(map,0.02);
    guard.owned=true;
    guard.ammo=1;
    guard.tool=Tool::Resonator;
    guard.attack(map);
    if guard.ants[6].hp!=GUARD_HP-PULSE_DAMAGE || guard.ants[6].spit_target.is_none() {
        return Err("A normal pulse incorrectly interrupts a guard's attack".into());
    }
    guard.tick_world(map,0.26);
    guard.tool=Tool::Tongue;
    guard.pos=point(17.5,11.05);
    guard.attack(map);
    if guard.ants[6].hp!=GUARD_HP-PULSE_DAMAGE-TONGUE_DAMAGE || guard.ants[6].spit_target.is_some() {
        return Err("The tongue fails to cancel a guard's attack".into());
    }
    let mut flank=trial(point(17.5,9.5));
    flank.ants[6].hp=0;
    flank.ants[5]=Ant::new(point(12.5,9.5),false);
    flank.ants[5].alerted=true;
    flank.ants[5].last_seen=Some(flank.pos);
    for _ in 0..340 { flank.tick_world(map,0.02); }
    if flank.ants[5].pos.x<16.0 || !clear(map,flank.ants[5].pos,false) {
        return Err(format!("The nursery worker fails to navigate around the pillar: {:?}",flank.ants[5].pos));
    }
    println!("Verified spitter cues, projectile impacts, dodges from both approaches, pillar cover, tongue cancellation and worker flanking");
    preview.ok_or_else(||"Missing nursery preview".to_string())
}

fn check_combat(map:&Map)->bool {
    let mut g=Game::new();
    for ant in &mut g.ants[1..] { ant.hp=0; }
    g.ants[0].pos=point(12.5,10.2);
    g.pos=point(12.5,8.65);
    g.angle=-FRAC_PI_2;
    g.attack(map);
    if g.ants[0].hp!=WORKER_HP { return false; }
    g.tongue=0.0;
    g.angle=FRAC_PI_2;
    g.attack(map);
    if g.ants[0].hp!=WORKER_HP-TONGUE_DAMAGE { return false; }
    g.tongue=0.0;
    g.attack(map);
    if g.ants[0].hp!=WORKER_HP-2*TONGUE_DAMAGE { return false; }
    g.tongue=0.0;
    g.attack(map);
    if g.ants[0].hp!=WORKER_HP-3*TONGUE_DAMAGE { return false; }
    g.tongue=0.0;
    g.attack(map);
    if g.ants[0].hp!=0 { return false; }
    for _ in 0..44 { g.tick_world(map,0.02); }
    if g.ants[0].fall<0.60 { return false; }
    g.ants[0]=Ant::new(point(12.5,10.2),false);
    g.pos=point(13.5,9.5);
    g.ants[0].pos=point(16.0,9.5);
    g.angle=0.0;
    g.tongue=0.0;
    g.attack(map);
    if g.ants[0].hp!=WORKER_HP { return false; }
    g.pos=point(12.5,9.5);
    g.ants[0].pos=point(12.5,10.2);
    g.ants[0].recovery=0.0;
    g.tick_world(map,0.01);
    if g.ants[0].windup<=0.0 { return false; }
    for _ in 0..34 { g.tick_world(map,0.02); }
    if g.hp!=PLAYER_HP-WORKER_BITE { return false; }
    let mut pressure=Game::new();
    for ant in &mut pressure.ants[1..] { ant.hp=0; }
    pressure.pos=point(12.5,9.5);
    pressure.angle=FRAC_PI_2;
    pressure.ants[0]=Ant::new(point(12.5,10.2),false);
    pressure.owned=true;
    pressure.ammo=3;
    pressure.tool=Tool::Resonator;
    pressure.tick_world(map,0.01);
    pressure.attack(map);
    let before_ready=combat::PULSE_COOLDOWN-0.01;
    for _ in 0..(before_ready/0.01).round() as usize { pressure.tick_world(map,0.01); }
    pressure.attack(map);
    if pressure.ammo!=2 || pressure.ants[0].hp!=WORKER_HP-PULSE_DAMAGE { return false; }
    pressure.tick_world(map,0.02);
    pressure.attack(map);
    for _ in 0..18 { pressure.tick_world(map,0.02); }
    if pressure.ants[0].hp!=WORKER_HP-2*PULSE_DAMAGE || pressure.hp!=PLAYER_HP-WORKER_BITE {
        return false;
    }
    let mut dodge=Game::new();
    for ant in &mut dodge.ants[1..] { ant.hp=0; }
    dodge.pos=point(12.0,12.0);
    dodge.ants[0]=Ant::new(point(12.0,13.4),false);
    dodge.tick_world(map,0.01);
    dodge.pos=point(11.0,12.0);
    for _ in 0..34 { dodge.tick_world(map,0.02); }
    if dodge.hp!=PLAYER_HP || dodge.ants[0].recovery<=0.0 { return false; }
    g.pos=PISTOL;
    g.objective();
    if !g.owned || g.tool!=Tool::Tongue || g.ammo!=START_AMMO || g.swap<=0.0 { return false; }
    g.tick_equip(SWAP_TIME+0.01);
    if g.tool!=Tool::Resonator { return false; }
    g.pos=point(12.5,7.9);
    g.ants[0]=Ant::new(point(12.5,10.2),false);
    g.angle=FRAC_PI_2;
    g.attack(map);
    if g.ammo!=START_AMMO-1 || g.ants[0].hp!=WORKER_HP-PULSE_DAMAGE
        || g.ant_sound!=Some(Sound::Ant(AntSound::Hurt,false)) { return false; }
    g.pulse=0.0;
    g.pulse_cd=0.0;
    g.attack(map);
    if g.ammo!=START_AMMO-2 || g.ants[0].hp!=WORKER_HP-2*PULSE_DAMAGE { return false; }
    g.pulse=0.0;
    g.pulse_cd=0.0;
    g.attack(map);
    if g.ammo!=START_AMMO-3 || g.ants[0].hp!=0
        || g.ant_sound!=Some(Sound::Ant(AntSound::Death,false)) { return false; }
    g.pos=CELL;
    g.objective();
    g.objective();
    if g.ammo!=START_AMMO-3+CELL_AMMO { return false; }
    g.pos=point(12.5,9.5);
    g.ants[0]=Ant::new(point(12.5,10.2),true);
    for shot in 1..=GUARD_HP.div_ceil(PULSE_DAMAGE) {
        let expected=GUARD_HP.saturating_sub(shot*PULSE_DAMAGE);
        g.pulse=0.0;
        g.pulse_cd=0.0;
        g.attack(map);
        if g.ants[0].hp!=expected { return false; }
    }
    g.ants[0]=Ant::new(point(12.5,10.2),true);
    g.hp=PLAYER_HP;
    for _ in 0..44 { g.tick_world(map,0.02); }
    g.hp==PLAYER_HP-GUARD_BITE
}
fn check_riveter_grip_poses(buffer:&mut [u32])->Result<(),String> {
    let mut g=Game::new();
    let mut bounds=[(HUD,0);6];
    let mut signature=[0u32;6];
    for (i,sample) in [0.045,0.25,0.39,0.47,0.58,1.0].into_iter().enumerate() {
        buffer.fill(0);
        g.rivet_reload=RIVETER_COOLDOWN_TIME-RIVETER_RELOAD_TIME*sample;
        render_riveter(buffer,&g,1,0.0);
        let last=buffer[(HUD as usize-1)*WIDTH..HUD as usize*WIDTH]
            .iter().filter(|pixel| **pixel!=0).count();
        if last<44 { return Err(format!("Riveter loses its cuffs in pose {}",i+1)); }
        for y in 32..HUD {
            let row=&buffer[y as usize*WIDTH..(y as usize+1)*WIDTH];
            if let (Some(first),Some(last))=(row.iter().position(|pixel| *pixel!=0),
                                          row.iter().rposition(|pixel| *pixel!=0)) {
                bounds[i]=(y,((first+last)/2) as i32);
                break;
            }
        }
        signature[i]=buffer.iter().fold(0u32,|hash,value|hash.rotate_left(5)^value);
    }
    let raised=&bounds[2..5];
    if raised.iter().any(|&(y,x)| (y-raised[0].0).abs()>4
        || (x-WIDTH as i32/2).abs()>6) || signature[2]==signature[3]
        || signature[3]==signature[4] || signature[1]!=signature[5]
        || !(2..=4).contains(&(bounds[5].0-raised[0].0)) {
        return Err(format!("Riveter pump must keep the centered housing steady: {bounds:?}"));
    }
    println!("Verified centered lift, distinct pump positions and continuous cuff coverage");
    Ok(())
}

fn check_pistol_cuff()->Result<(),String> {
    let mut buffer=vec![0;WIDTH*HEIGHT];
    for (kick,rise,lean) in [(0.0,0.0,0.0),(24.0,-5.4,-1.0),(24.0,5.4,1.0),(14.0,3.0,0.0)] {
        buffer.fill(0);
        let y=HUD-131+(rise-kick) as i32;
        right_paw(&mut buffer,WIDTH as i32/2-36,y,lean*0.035+kick*0.004,
            if kick>0.0 {0.0} else {1.0},(kick-rise).max(0.0)+11.0,1);
        let last=buffer[(HUD as usize-1)*WIDTH..HUD as usize*WIDTH]
            .iter().filter(|pixel| **pixel!=0).count();
        if last<14 { return Err(format!("Resonator cuff loses coverage at recoil {kick}: {last} pixels")); }
    }
    for (tilt,factor) in [(0.0,1),(-0.035,1),(0.035,2),(0.19,2)] {
        let stride=WIDTH*factor;
        let mut frame=vec![0;WIDTH*HEIGHT*factor*factor];
        let (x,y)=right_paw(&mut frame,492*factor as i32,361*factor as i32,tilt,1.0,11.0,factor);
        let pixel=frame[y as usize*stride+x as usize];
        if (pixel>>16)&255<120 || ((pixel>>16)&255)<((pixel>>8)&255) {
            return Err(format!("Resonator flash misses the brass muzzle at tilt {tilt}, scale {factor}"));
        }
    }
    check_riveter_grip_poses(&mut buffer)?;
    println!("Resonator sleeve touches the HUD during idle and peak recoil");
    Ok(())
}

fn preview(map:&Map,cozy:bool,equipped:bool,file:&str,position:Point,angle:f32)->std::io::Result<()> {
    let mut g=Game::new();
    if equipped {
        g.pos=PISTOL;
        g.objective();
        g.tick_equip(SWAP_TIME+0.01);
    }
    g.pos=position;
    g.view_floor=map.floor(position);
    g.angle=angle;
    g.ants[0].heading=-1.05;
    let mut frame=vec![0;WIDTH*HEIGHT];
    render(map,&g,&mut frame,false,cozy);
    write_preview(file,frame)
}
pub(super) fn write_preview(file:&str,frame:Vec<u32>)->std::io::Result<()> {
    use std::io::Write;
    let mut out=std::io::BufWriter::new(std::fs::File::create(file)?);
    let bytes=(WIDTH*HEIGHT*4) as u32;
    out.write_all(b"BM")?;
    for n in [54+bytes,0,54,40,WIDTH as u32,(-(HEIGHT as i32)) as u32,0x0020_0001,0,bytes,0,0,0,0] {
        out.write_all(&n.to_le_bytes())?;
    }
    for pixel in frame { out.write_all(&pixel.to_le_bytes())?; }
    out.flush()
}
fn record(map:&Map)->std::io::Result<()> {
    use std::io::{BufWriter,Error,Write};
    use std::process::{Command,Stdio};
    const FRAMES:usize=318;
    let nonce=std::process::id();
    let video=std::env::temp_dir().join(format!("aardvark-arena-{nonce}.mp4"));
    let wav=std::env::temp_dir().join(format!("aardvark-arena-{nonce}.wav"));
    let result=(||->std::io::Result<()> {
        let mut ffmpeg=Command::new("ffmpeg").args([
            "-hide_banner","-loglevel","error","-y","-f","rawvideo","-pixel_format","bgr0",
            "-video_size",&format!("{WIDTH}x{HEIGHT}"),"-framerate","30","-i","pipe:0",
            "-c:v","libx264","-preset","fast","-crf","20","-pix_fmt","yuv420p"
        ]).arg(&video).stdin(Stdio::piped()).spawn()?;
        let mut writer=BufWriter::new(ffmpeg.stdin.take().ok_or_else(|| Error::other("Missing video input"))?);
        let mut g=Game::new();
        g.owned=true;
        g.ammo=START_AMMO;
        g.pos=point(12.4,7.05);
        g.view_floor=map.floor(g.pos);
        g.angle=FRAC_PI_2-0.18;
        let mut frame=vec![0;WIDTH*HEIGHT];
        let mut bytes=vec![0;WIDTH*HEIGHT*4];
        let mut track=vec![0i16;FRAMES*audio::RATE/30];
        let mut backed_off=false;
        let mut saw_windup=false;
        let mut saw_lunge=false;
        let mut fired=0;
        let mut last_pos=g.pos;
        let simulation=(||->std::io::Result<()> {
            for i in 0..FRAMES {
                if i<25 { g.angle+=0.18/25.0; }
                if (27..61).contains(&i) { walk(map,&mut g.pos,0.0,0.056,g.core); }
                if (32..170).contains(&i) && g.ants[0].hp>0 {
                    let p=g.ants[0].pos;
                    let desired=(p.y-g.pos.y).atan2(p.x-g.pos.x);
                    let difference=(desired-g.angle+std::f32::consts::PI)
                        .rem_euclid(std::f32::consts::TAU)-std::f32::consts::PI;
                    g.angle+=difference.clamp(-0.09,0.09);
                }
                if i>=61 && !backed_off && (g.ants[0].windup>0.0 || g.ants[0].charge>0.0) {
                    let p=g.ants[0].pos;
                    if distance(p,g.pos)<2.78 {
                        let a=(g.pos.y-p.y).atan2(g.pos.x-p.x);
                        walk(map,&mut g.pos,a.cos()*0.095,a.sin()*0.095,g.core);
                    }
                    if g.ants[0].charge>0.0 { backed_off=true; }
                }
                if i==112 { g.equip(Tool::Resonator); }
                if i>=133 && fired<usize::from(WORKER_HP.div_ceil(PULSE_DAMAGE)) && g.swap<=0.0 {
                    let target=g.ants[0].pos;
                    g.angle=(target.y-g.pos.y).atan2(target.x-g.pos.x);
                    let before=g.ammo;
                    g.attack(map);
                    if g.ammo<before { fired+=1; }
                }
                if i>=211 && g.ants[0].hp==0 { g.equip(Tool::Tongue); }
                if (207..281).contains(&i) {
                    if i<242 { walk(map,&mut g.pos,0.0,0.049,g.core); }
                    g.angle-=0.011;
                }
                g.update_gait(last_pos,1.0/30.0);
                last_pos=g.pos;
                g.tick_world(map,1.0/30.0);
                saw_windup|=g.ants[0].windup>0.0;
                saw_lunge|=g.ants[0].charge>0.0;
                let start=i*audio::RATE/30;
                audio::mix(&mut track[start..],g.sound.take().into_iter().chain(g.ant_sound.take()));
                render(map,&g,&mut frame,false,true);
                for (dst,pixel) in bytes.chunks_exact_mut(4).zip(&frame) {
                    dst.copy_from_slice(&pixel.to_le_bytes());
                }
                writer.write_all(&bytes)?;
            }
            writer.flush()
        })();
        drop(writer);
        let status=ffmpeg.wait()?;
        simulation?;
        if !status.success() || !saw_windup || !saw_lunge || fired<usize::from(WORKER_HP.div_ceil(PULSE_DAMAGE)) || g.ants[0].hp!=0 || g.hp==0 {
            return Err(Error::other(format!("Arena capture incomplete. windup={saw_windup} lunge={saw_lunge} fired={fired} ant={} hp={}",g.ants[0].hp,g.hp)));
        }
        audio::mix_music(&mut track,music::Track::Burrow);
        std::fs::write(&wav,audio::wave(&track))?;
        let status=Command::new("ffmpeg").args(["-hide_banner","-loglevel","error","-y","-i"]).arg(&video)
            .arg("-i").arg(&wav).args(["-c:v","copy","-c:a","aac","-b:a","96k","-movflags","+faststart",
                "AmberRun-Painted-Gameplay.mp4"]).status()?;
        if !status.success() { return Err(Error::other("Could not export arena video")); }
        Ok(())
    })();
    let _=std::fs::remove_file(video);
    let _=std::fs::remove_file(wav);
    result
}
pub(super) fn run()->Result<(),String> {
    let map=map();
    match std::env::args().nth(1).as_deref() {
        Some("--check-save") => {
            if std::env::var_os("AARDVARKLAND_SAVE_DIR").is_none() {
                return Err("Set AARDVARKLAND_SAVE_DIR to an isolated test directory".into());
            }
            checkpoint::check()?;
            full_run::check_campaign_saves()?;
        }
        Some("--preview-sounds") => menu::preview_sounds()?,
        Some("--preview-keybinds") => menu::preview_keybinds()?,
        Some("--preview-menu") => menu::preview(checkpoint::Checkpoint::path().as_deref().ok())?,
        Some("--probe-checkpoint") => {
            let path=checkpoint::Checkpoint::path().map_err(|error|error.to_string())?;
            let saved=checkpoint::Checkpoint::load(&path).map_err(|e|e.to_string())?.ok_or("No checkpoint")?;
            println!("{:?}",saved.resume().as_ref().map(checkpoint::Checkpoint::from_entry).unwrap_or(saved));
        }
        Some("--check") => {
            let out=route(&map,START,AMBER,false).len();
            let back=route(&map,AMBER,START,true).len();
            println!("Outbound: {out} tiles; shortcut: {back} tiles");
            if out<=back || back==0 || clear(&map,point(10.5,18.5),false) || !clear(&map,point(10.5,18.5),true) {
                return Err("Route or gate check failed".into());
            }
            if !check_motion(&map) { return Err("Motion or weapon switch failed".into()); }
            println!("Acceleration, braking, wall stopping and weapon swap verified");
        }
        Some("--check-secrets") => { check_doors(&map)?; check_lift(&map)?; full_run::check_main_route(&map)?; }
        Some("--check-feedback") => check_feedback()?,
        Some("--preview-update-screen") => menu::preview_update()?,
        Some("--preview-portraits") => {
            let map=relay::layout();
            let mut g=Chapter::RELAY.begin(None);
            for (index,(hp,hurt)) in [(100,0.0),(85,0.0),(70,0.0),(55,0.0),(40,0.0),
                                      (25,0.0),(9,0.0),(0,0.0),(86,0.19),(9,0.19)].into_iter().enumerate() {
                g.hp=hp;
                g.hurt=hurt;
                g.portrait_hurt=hurt;
                g.hurt_side=if hp==86 {-1.0} else {1.0};
                g.death_age=0.6;
                let mut frame=vec![0;WIDTH*HEIGHT];
                render(&map,&g,&mut frame,false,true);
                write_preview(&format!("portrait-{index}.bmp"),frame).map_err(|error|error.to_string())?;
            }
        }
        Some("--check-audio") => {
            audio::check_device().map_err(|error| error.to_string())?;
            println!("The default audio device accepted a test buffer.");
        }
        Some("--check-window") => {
            let g=Game::new();
            let mut frame=vec![0;WIDTH*HEIGHT];
            render(&map,&g,&mut frame,false,true);
            desktop::check_window(&frame)?;
            println!("A hidden game window presented the 1056 × 594 frame without grabbing input.");
        }
        Some("--check-cover") => check_cover()?,
        Some("--check-assets") => check_layout(&map)?,
        Some("--check-run") => {
            if !check_run(&map) { return Err("Core run failed".into()); }
            println!("Core collected; returned through shortcut");
        }
        Some("--check-combat") => {
            if !check_supplies(&map) { return Err("Armor, medkit or blood check failed".into()); }
            if !check_combat(&map) { return Err("Combat check failed".into()); }
            println!("Combat, armor damage, medkit, blood particles and persistent corpses verified");
        }
        Some("--preview") => preview(&map,false,false,"AmberRun-Rust.bmp",point(12.5,7.7),FRAC_PI_2).map_err(|e|e.to_string())?,
        Some("--check-nursery") => { nursery_trial(&map)?; }
        Some("--preview-nursery") => {
            let g=nursery_trial(&map)?;
            let mut frame=vec![0;WIDTH*HEIGHT];
            render(&map,&g,&mut frame,false,true);
            write_preview("AmberRun-Spitter.bmp",frame).map_err(|e|e.to_string())?;
        }
        Some("--preview-tab") => {
            let history=full_run::playthrough(&map)?;
            let g=&history[62*30];
            let mut frame=vec![0;WIDTH*HEIGHT];
            render(&g.level(&map),g,&mut frame,true,true);
            write_preview("AmberRun-Automap.bmp",frame).map_err(|e|e.to_string())?;
        }
        Some("--preview-cozy") => preview(&map,true,false,"AmberRun-Cozy.bmp",point(12.5,7.7),FRAC_PI_2).map_err(|e|e.to_string())?,
        Some("--preview-dark") => preview(&map,true,true,"AmberRun-Dark.bmp",point(12.5,8.48),1.90).map_err(|e|e.to_string())?,
        Some("--preview-enemy") => preview(&map,true,true,"AmberRun-Dark-Enemies.bmp",point(11.9,8.82),2.02).map_err(|e|e.to_string())?,
        Some("--preview-light") => preview(&map,false,true,"AmberRun-Light.bmp",point(12.5,8.48),1.90).map_err(|e|e.to_string())?,
        Some("--preview-map") => preview(&map,true,true,"AmberRun-Painted.bmp",point(12.5,7.7),FRAC_PI_2).map_err(|e|e.to_string())?,
        Some("--preview-armor") => preview(&map,true,false,"AmberRun-Breastplate.bmp",START,-2.05).map_err(|e|e.to_string())?,
        Some("--preview-workshop") => preview(&map,true,false,"AmberRun-Workshop.bmp",START,-1.08).map_err(|e|e.to_string())?,
        Some("--preview-vault") => preview(&map,true,true,"AmberRun-Vault.bmp",point(24.4,8.0),-0.65).map_err(|e|e.to_string())?,
        Some("--record-spillway-burrows") => full_run::record_burrow_spacing(Chapter::SPILLWAY)?,
        Some("--record-survey-burrows") => full_run::record_burrow_spacing(Chapter::SURVEY)?,
        Some("--record-flood-regent") => full_run::record_flood_regent()?,
        Some("--record-burrow-climb") => full_run::record_burrow_climb()?,
        Some("--record-weapons") => full_run::record_weapons()?,
        Some("--record-spitter-motion") => full_run::record_spitter_motion()?,
        Some("--record-warden-motion") => full_run::record_warden_motion()?,
        Some("--record-portrait-damage") => full_run::record_portrait_damage()?,
        Some("--record-story-reactions") => full_run::record_story_reactions()?,
        Some("--record-portrait-idle") => full_run::record_portrait_idle()?,
        Some("--record-portrait-sequence") => full_run::record_portrait_sequence()?,
        Some("--record-ant-reactions") => full_run::record_ant_reactions()?,
        Some("--check-fps") => full_run::check_fps()?,
        Some("--record-arena") => record(&map).map_err(|e|e.to_string())?,
        Some("--check-clear") => { full_run::playthrough(&map)?; }
        Some("--record") => full_run::record(&map,false)?,
        Some("--record-discord") => full_run::record(&map,true)?,
        Some("--record-clear-60") => full_run::record_clear_60(&map)?,
        Some("--preview-music") => std::fs::write("AmberRun-Burrow-Breakbeat.wav",audio::wave(music::samples(music::Track::Burrow)))
            .map_err(|error| error.to_string())?,
        Some("--check-foundry") => { weapon_animation::check()?; check_pistol_cuff()?; foundry::check()?; }
        Some("--check-foundry-arena") => full_run::check_foundry_arena()?,
        Some("--record-foundry-arena") => full_run::record_foundry_arena()?,
        Some("--preview-map-review") => {
            for chapter in Chapter::all() {
                let map=chapter.layout();
                let game=chapter.begin(None);
                let mut frame=vec![0;WIDTH*HEIGHT];
                render(&map,&game,&mut frame,false,true);
                let file=format!("previews/review-{}.bmp",chapter.definition().save_id);
                write_preview(&file,frame).map_err(|error|error.to_string())?;
            }
        }
        Some("--record-lost-survey") => full_run::record_lost_survey()?,
        Some("--check-lost-survey") => full_run::check_lost_survey()?,
        Some("--check-descent") => full_run::check_descent()?,
        Some("--check-complete-episode") => full_run::check_complete_episode()?,
        Some("--check-bodies") => full_run::check_bodies()?,
        Some("--check-roots") => full_run::check_roots()?,
        Some("--check-relay") => full_run::check_relay()?,
        Some("--record-relay-routes") => full_run::record_relay_routes()?,
        Some("--record-new-galleries") => full_run::record_new_galleries()?,
        Some("--record-relay-remains") => full_run::record_relay_remains()?,
        Some("--capture-store") => full_run::capture_store()?,
        Some("--record-relay") => full_run::record_relay()?,
        Some("--record-roots") => full_run::record_roots()?,
        Some("--record-descent") => full_run::record_descent()?,
        Some("--record-campaign-clear") => full_run::record_campaign_clear()?,
        Some("--preview-weapon-poses") => {
            let (level,pistol,riveter,_)=foundry::check()?;
            for (name,mut g,duration,samples) in [
                ("Resonator",pistol,PULSE_TIME,&[0.0,0.23,0.50][..]),
                ("Riveter",riveter,RIVETER_RELOAD_TIME,&[0.0,0.22,0.35,0.48][..]),
            ] {
                for (i,&sample) in samples.iter().enumerate() {
                    let remaining=duration*(1.0-sample);
                    if g.tool==Tool::Riveter {
                        g.rivet_reload=remaining+RIVETER_COOLDOWN_TIME-RIVETER_RELOAD_TIME;
                    } else { g.pulse=remaining; }
                    let mut frame=vec![0;WIDTH*HEIGHT];
                    render(&level,&g,&mut frame,false,true);
                    write_preview(&format!("{name}-Pose-{}.bmp",i+1),frame).map_err(|e|e.to_string())?;
                }
            }
        }
        Some("--preview-foundry") => {
            let (level,pistol,riveter,reload)=foundry::check()?;
            let mut pickup=foundry::begin(None);
            pickup.pos=point(8.5,15.5);
            pickup.angle=-FRAC_PI_2;
            pickup.view_floor=level.floor(pickup.pos);
            let mut ground=vec![0;WIDTH*HEIGHT];
            render(&level,&pickup,&mut ground,false,true);
            write_preview("AmberRun-Foundry-Pickup.bmp",ground).map_err(|e|e.to_string())?;

            for (file,g) in [("AmberRun-Foundry-Pistol.bmp",pistol),
                ("AmberRun-Foundry-Riveter.bmp",riveter),("AmberRun-Foundry-Reload.bmp",reload)] {
                let mut frame=vec![0;WIDTH*HEIGHT];
                render(&level,&g,&mut frame,false,true);
                write_preview(file,frame).map_err(|e|e.to_string())?;
            }
            let mut lever=foundry::begin(None);
            lever.pos=point(24.72,17.5);
            lever.view_floor=level.floor(lever.pos);
            for (file,door) in [("AmberRun-Lever-Idle.bmp",0.0),("AmberRun-Lever-Open.bmp",OPEN_TIME)] {
                lever.door=door;
                let mut frame=vec![0;WIDTH*HEIGHT];
                render(&lever.level(&level),&lever,&mut frame,false,true);
                write_preview(file,frame).map_err(|e|e.to_string())?;
            }
        }
        Some("--foundry") => play(Some(Chapter::FOUNDRY))?,
        Some("--roots") => play(Some(Chapter::ROOTS))?,
        Some("--relay") => play(Some(Chapter::RELAY))?,
        Some("--vault") => play(Some(Chapter::VAULT))?,
        Some("--spillway") => play(Some(Chapter::SPILLWAY))?,
        Some("--check-spillway") => full_run::check_spillway()?,
        Some("--record-spillway") => full_run::record_spillway()?,
        Some("--check-vault") => full_run::check_vault()?,
        Some("--preview-signal-vault") => full_run::preview_vault()?,
        Some("--record-vault") => full_run::record_vault()?,
        _ => play(None)?,
    }
    Ok(())
}

#[cfg(test)]
mod tool_wheel_tests {
    use super::*;

    #[test]
    fn wheel_wraps_both_directions_and_skips_locked_gear() {
        let mut game=Game::new();
        assert!(game.cycled_tool(1).is_none());
        game.riveter=true;
        assert!(game.cycled_tool(1)==Some(Tool::Riveter));
        game.tool=Tool::Riveter;
        game.owned=true;
        assert!(game.cycled_tool(-1)==Some(Tool::Resonator));
        game.tool=Tool::Resonator;
        assert!(game.cycled_tool(2)==Some(Tool::Tongue));
    }
}
