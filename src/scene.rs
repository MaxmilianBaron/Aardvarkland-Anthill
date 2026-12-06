use super::*;
use std::cell::RefCell;
use std::sync::{Arc,OnceLock,mpsc};

mod columns;
mod materials;

const RAY_HEIGHT:usize=HEIGHT;
const PROP_ALPHA:u8=225;
const PICKUP_SPRITES:usize=13;
const FIREWOOD_SLOT:usize=PICKUP_SPRITES+burrow::hearth::CHAIR_VIEWS;
const PROP_SPRITES:usize=FIREWOOD_SLOT+1;

struct SpriteBounds {
    left:usize,
    right:usize,
    bottom:usize,
    top:usize,
    base_left:usize,
    base_right:usize,
}
impl SpriteBounds {
    fn get(sprite:PickupSprite)->&'static Self {
        static BOUNDS:[OnceLock<SpriteBounds>;PROP_SPRITES]=[const {OnceLock::new()};PROP_SPRITES];
        BOUNDS[sprite.bounds_slot].get_or_init(|| {
            let edge=sprite.edge;
            let mut bounds=Self{left:edge,right:0,bottom:0,top:edge,base_left:edge,base_right:0};
            let image=sprite.pixels.chunks_exact(4);
            for (i,pixel) in image.clone().enumerate() {
                if pixel[3]<PROP_ALPHA { continue; }
                let (x,y)=(i%edge,i/edge);
                bounds.left=bounds.left.min(x);
                bounds.right=bounds.right.max(x+1);
                bounds.top=bounds.top.min(y);
                bounds.bottom=bounds.bottom.max(y+1);
            }
            // Use the resting edge so an off-centre handle or barrel cannot shift the pedestal off its anchor.
            let base=bounds.bottom.saturating_sub(edge/32)*edge;
            for (i,pixel) in image.enumerate().skip(base) {
                if pixel[3]<PROP_ALPHA { continue; }
                let x=i%edge;
                bounds.base_left=bounds.base_left.min(x);
                bounds.base_right=bounds.base_right.max(x+1);
            }
            bounds
        })
    }

    fn anchor(&self)->f32 { (self.base_left+self.base_right) as f32*0.5 }

    fn contact_radius(&self,size:f32,edge:usize)->f32 {
        (self.base_right-self.base_left) as f32*size*0.45/edge as f32
    }
}

struct ProjectedProp {
    pos:Point,
    x:f32,
    depth:f32,
    ground:f32,
    texel_scale:f32,
    contact_radius:f32,
    room_light:lighting::Light,
    pixels:&'static [u8],
    edge:usize,
    bounds:&'static SpriteBounds,
    mirror:bool,
}

fn surface_floor(map:&Map,chapter:Chapter,platform:f32,x:i32,y:i32)->f32 {
    if chapter.definition().burrow_mechanisms && (x,y)==(LIFT_ENTRY.0 as i32,LIFT_ENTRY.1 as i32) {
        platform
    } else { map.floor_at(x,y) }
}

struct FloorStain {
    pos:Point,
    ground:f32,
    radius:f32,
    slime:Option<usize>,
}
impl FloorStain {
    fn sample(&self,dx:f32,dy:f32)->Option<(u32,u32)> {
        let (u,v)=(dx/self.radius,dy/(self.radius*0.86));
        if self.slime==Some(4) {
            let (x,y)=((u*62.0+64.0) as i32,(v*62.0+64.0) as i32);
            if !(0..128).contains(&x) || !(0..128).contains(&y) {return None;}
            let sheet=include_bytes!("../assets/flood-regent-debris.bgra");
            let i=((10*128+y as usize)*128+x as usize)*4;
            return (sheet[i+3]>=150).then(|| (rgb(sheet[i+2] as u32,sheet[i+1] as u32,sheet[i] as u32),215));
        }
        let q=u*u+v*v;
        if q>=0.83+(u*17.0+v*15.0).sin()*0.13 { return None; }
        let color=match self.slime {
            Some(species)=>slime_color(species,q<0.44),
            None=>if q<0.44 {0x76272f} else {0x431c24},
        };
        Some((color,if self.slime.is_some() {215} else {190}))
    }
}

fn slime_color(species:usize,highlight:bool)->u32 {
    [[0x542522,0x985e38],[0x3c2437,0x875458],[0x4c5d19,0xa0ae32],[0x572a22,0x9c5c37],[0x3e471b,0x889747]][species][usize::from(highlight)]
}

fn fragment_tile(drop:&Blood)->usize {
    drop.species*4+match drop.fragment {1=>if drop.pattern%2==0 {0} else {3},2=>1,_=>2}
}

struct Scene {
    map:Map,
    view_map:Map,
    pos:Point,
    floor:f32,
    platform:f32,
    chapter:Chapter,
    time:f32,
    hearth_time:f32,
    rows:usize,
    core:bool,
    exit_lever:LeverState,
    armory_lever:LeverState,
    lift_lever:LeverState,
    spillway_levers:[LeverState;2],
    sector_levers:[LeverState;3],
    survey_markers:u8,
    survey_exit_visible:bool,
    doors:[Option<f32>;256],
    cx:f32,
    cy:f32,
    dx:f32,
    dy:f32,
    focal:f32,
    dark:bool,
    actors:Vec<(f32,f32,Ant,ant_animation::SpritePose,bool)>,
    props:Vec<ProjectedProp>,
    acid_effects:Vec<(Acid,f32,f32)>,
    spray:Vec<(Blood,f32,f32)>,
    floor_marks:Vec<FloorStain>,
    sconces:Vec<torches::VisibleSconce>,
    burrows:Vec<(Point,f32,f32,usize)>,
    open_burrows:Vec<Option<Point>>,
    sky:[u32;RAY_HEIGHT],
}

impl Scene {
    fn new()->Self {
        Self {
            map:Chapter::BURROW.layout(),view_map:Chapter::BURROW.layout(),pos:point(0.0,0.0),
            floor:0.0,platform:0.0,chapter:Chapter::BURROW,time:0.0,hearth_time:0.0,rows:HUD as usize,
            core:false,exit_lever:LeverState::new(0.0,false),
            armory_lever:LeverState::new(0.0,false),lift_lever:LeverState::new(0.0,false),spillway_levers:[LeverState::new(0.0,true),LeverState::new(0.0,true)],sector_levers:[LeverState::new(0.0,true);3],survey_markers:0,survey_exit_visible:false,doors:[None;256],
            cx:0.0,cy:0.0,dx:0.0,dy:0.0,focal:0.0,dark:false,
            actors:Vec::new(),props:Vec::new(),
            acid_effects:Vec::new(),spray:Vec::new(),floor_marks:Vec::new(),sconces:Vec::new(),burrows:Vec::new(),open_burrows:vec![None;W*H],
            sky:std::array::from_fn(|y| {
                let q=((1.0-(2.0*y as f32/HEIGHT as f32-1.0).abs())*18.0) as u32;
                rgb(53+q,31+q,26+q)
            }),
        }
    }

    fn update(&mut self,map:&Map,g:&Game,dark:bool) {
        let fall=(g.death_age/0.62).clamp(0.0,1.0);
        let rest_drop=g.rest_camera_drop();
        let drop=fall*fall*(3.0-2.0*fall)*0.49+rest_drop;
        let phase=g.stride*std::f32::consts::TAU/1.52;
        let bob=(phase*2.0).cos()*g.gait*2.2;
        // Ease the seated view wide enough to fit the fireplace and both reliefs.
        let seated_tilt=rest_drop*HEIGHT as f32*0.18;
        let (cx,cy)=(WIDTH as f32/2.0,HEIGHT as f32/2.0+(bob-(g.view_floor-drop)*68.0)+seated_tilt);
        let standing_focal=WIDTH as f32*0.66;
        let focal=standing_focal+(burrow::hearth::seated_focal(WIDTH as f32)-standing_focal)
            *(rest_drop/rest::SEATED_CAMERA_DROP);
        let (dx,dy)=(g.angle.cos(),g.angle.sin());
        let project=|p:Point| {
            let (x,y)=(p.x-g.pos.x,p.y-g.pos.y);
            let z=x*dx+y*dy;
            (cx+(-x*dy+y*dx)*focal/z.max(0.01),z)
        };
        self.burrows.clear();
        self.open_burrows.fill(None);
        let definition=g.chapter.definition();
        let mut mark=|pos:Point,remaining:f32,opened:bool| {
            if opened || remaining<=enemy_ai::BURROW_CLIMB_TIME {
                let (x,y)=(pos.x.floor() as usize,pos.y.floor() as usize);
                self.open_burrows[y*W+x]=Some(pos);
            }
            const SOIL_ANIMATION_TIME:f32=0.92;
            let elapsed=enemy_ai::EMERGENCE_TIME-remaining;
            if elapsed>=SOIL_ANIMATION_TIME { return; }
            let (x,z)=project(pos);
            if z<=0.1 { return; }
            let phase=((elapsed*4.0/SOIL_ANIMATION_TIME) as usize).min(3);
            self.burrows.push((pos,x,z,phase));
        };
        for (index,spawn) in definition.spawns.iter().enumerate() {
            if !matches!(spawn.when,Activation::Always|Activation::Nearby) && g.enemy_active(index) {
                mark(spawn.pos,g.ants[index].emergence,false);
            }
        }
        let mut start=definition.spawns.len();
        for wave in definition.waves {
            for (vent,&pos) in wave.vents.iter().enumerate() {
                let latest=(vent..wave.count).step_by(wave.vents.len())
                    .filter(|&i|g.enemy_active(start+i)).next_back();
                if let Some(i)=latest { mark(pos,g.ants[start+i].emergence,i!=vent); }
            }
            start+=wave.count;
        }
        self.actors.clear();
        for (i,ant) in g.ants.iter().enumerate() {
            if ant.shattered || !g.enemy_active(i) || ant.emergence>enemy_ai::BURROW_CLIMB_TIME { continue; }
            let (x,z)=project(ant.pos);
            if z>0.1 {
                let view=(g.pos.y-ant.pos.y).atan2(g.pos.x-ant.pos.x);
                let delta=(view-ant.heading+std::f32::consts::PI)
                    .rem_euclid(std::f32::consts::TAU)-std::f32::consts::PI;
                let turn=delta.abs();
                let facing=if ant.emergence>0.0 {0} else if ant.hp==0 && ant.fall>=0.255 {2} else if turn<0.44 {0} else if turn<1.17 {1} else if turn<2.35 {2} else {3};
                let pose=ant_animation::SpritePose::new(ant,facing,g.time);
                self.actors.push((x,z,ant.clone(),pose,!(ant.hp==0 && ant.fall>=0.255) && delta<0.0 && matches!(facing,1|2)));
            }
        }
        self.actors.sort_by(|a,b| b.1.total_cmp(&a.1));
        self.props.clear();
        let platform=g.platform_height();
        let lights=lighting::field(g.chapter);
        let mut project_prop=|pos:Point,size:f32,sprite:PickupSprite,mirror:bool| {
            let (x,depth)=project(pos);
            let bounds=SpriteBounds::get(sprite);
            if depth>0.1 && bounds.bottom>bounds.top {
                let size=size*sprite.scale;
                let (tx,ty)=(pos.x.floor() as i32,pos.y.floor() as i32);
                let ground=surface_floor(map,g.chapter,platform,tx,ty);
                let projected_size=focal*size/depth;
                let screen_size=if sprite.bounds_slot<PICKUP_SPRITES {projected_size.min(310.0)} else {projected_size};
                self.props.push(ProjectedProp{
                    pos,x,depth,ground,contact_radius:bounds.contact_radius(size,sprite.edge),
                    texel_scale:screen_size/sprite.edge as f32,
                    room_light:lighting::at(lights,tx,ty).torchlight(g.time),pixels:sprite.pixels,edge:sprite.edge,bounds,mirror,
                });
            }
        };
        for (index,pickup) in g.chapter.definition().pickups.iter().enumerate() {
            if !g.collected[index] {
                project_prop(pickup.pos,pickup.size,pickup.kind.sprite(),false);
            }
        }
        if g.chapter==Chapter::BURROW {
            let edge=burrow::hearth::PROP_EDGE;
            let logs=PickupSprite {pixels:burrow::hearth::FIREWOOD_PIXELS,edge,bounds_slot:FIREWOOD_SLOT,scale:1.0};
            project_prop(burrow::hearth::FIREWOOD,0.50,logs,false);
            if !g.is_resting() {
                let (frame,pixels,mirror)=burrow::hearth::chair(g.pos);
                let sprite=PickupSprite {pixels,edge,bounds_slot:PICKUP_SPRITES+frame,scale:1.0};
                project_prop(burrow::hearth::SEAT,0.79,sprite,mirror);
            }
        }
        self.props.sort_by(|a,b|b.depth.total_cmp(&a.depth));
        self.acid_effects.clear();
        self.acid_effects.extend(g.acid.iter().filter_map(|acid| {
            let (x,z)=project(acid.pos);
            (z>0.10).then_some((acid.clone(),x,z))
        }));
        self.spray.clear();
        self.floor_marks.clear();
        for drop in &g.blood {
            if drop.landed && (drop.fragment==0 || drop.pattern==255) {
                self.floor_marks.push(FloorStain{pos:drop.pos,ground:map.floor(drop.pos),radius:drop.size,slime:(drop.fragment==4).then_some(drop.species)});
            } else {
                let (x,z)=project(drop.pos);
                if z>0.22 { self.spray.push((drop.clone(),x,z)); }
            }
        }
        self.spray.sort_by(|a,b|b.2.total_cmp(&a.2));
        let mut view_map=*map;
        if g.chapter.definition().burrow_mechanisms { for (x,y) in [ARMORY_WINDOW,LIFT_WINDOW,LIFT_VIEW] { view_map[y][x]=b'.'; } }
        self.doors=std::array::from_fn(|material|g.door_motion(material as u8));
        for (y,row) in view_map.iter_mut().enumerate() {
            for (x,tile) in row.iter_mut().enumerate() {
                if self.doors[*tile as usize].is_some_and(|open|open>0.0)
                    && !map.sector_interlocked(x as i32,y as i32) {
                    *tile=b'.';
                }
            }
        }
        torches::visible_sconces(g.chapter,g.pos,point(dx,dy),g.time,&mut self.sconces);
        self.map=*map;
        self.view_map=view_map;
        self.pos=g.pos;
        self.floor=g.view_floor-drop;
        self.platform=platform;
        self.chapter=g.chapter;
        self.time=g.time;
        self.hearth_time=g.hearth_time();
        self.rows=if g.is_resting() {HEIGHT} else {HUD as usize};
        self.core=g.core;
        self.exit_lever=LeverState::new(g.map_progress.door,g.chapter.definition().exit.ready(g));
        self.armory_lever=LeverState::new(g.map_progress.armory_door,true);
        self.lift_lever=LeverState::new(g.map_progress.lift.lower_opening(),g.core);
        self.spillway_levers=g.map_progress.spillway_gate.map(|phase|LeverState::new(phase,true));
        self.sector_levers=g.map_progress.sector_gates.map(|phase|LeverState::new(phase,true));
        self.survey_markers=g.map_progress.survey_markers;
        self.survey_exit_visible=g.chapter==Chapter::ROOTS && g.map_progress.secret_progress[roots::LOST_SURVEY_SECRET].1;
        self.cx=cx;
        self.cy=cy;
        self.dx=dx;
        self.dy=dy;
        self.focal=focal;
        self.dark=dark;
    }

}

struct Job {
    scene:Arc<Scene>,
    columns:Vec<u32>,
}

struct RayWorker {
    submit:mpsc::SyncSender<Job>,
    receive:mpsc::Receiver<(Vec<u32>,f32)>,
    columns:Vec<u32>,
}

impl RayWorker {
    fn new(first_ray:usize,step:usize,ray_count:usize)->Self {
        let (submit,queue)=mpsc::sync_channel::<Job>(1);
        let (send,receive)=mpsc::sync_channel(1);
        std::thread::spawn(move || {
            let mut depth=[f32::INFINITY;RAY_HEIGHT];
            while let Ok(Job{scene,mut columns})=queue.recv() {
                let mut wall=0.0;
                for (i,column) in columns.chunks_exact_mut(RAY_HEIGHT).enumerate() {
                    column[..scene.rows].copy_from_slice(&scene.sky[..scene.rows]);
                    depth[..scene.rows].fill(f32::INFINITY);
                    let x=(first_ray+i*step)*2;
                    let hit=scene.draw_ray(x,column,&mut depth);
                    if x==WIDTH/2 { wall=hit; }
                }
                // Release the snapshot before the result allows the next frame to update it.
                drop(scene);
                if send.send((columns,wall)).is_err() { break; }
            }
        });
        Self {submit,receive,columns:vec![0;ray_count*RAY_HEIGHT]}
    }
}

struct Renderer {
    scene:Arc<Scene>,
    workers:Vec<RayWorker>,
}

impl Renderer {
    fn new()->Self {
        let count=std::thread::available_parallelism().map_or(1,|count|count.get().min(6));
        let ray_count=WIDTH/2;
        let workers=(0..count).map(|i| RayWorker::new(i,count,(ray_count-i).div_ceil(count))).collect();
        Self {scene:Arc::new(Scene::new()),workers}
    }

    fn draw(&mut self,map:&Map,g:&Game,frame:&mut [u32],dark:bool)->(i32,f32) {
        Arc::get_mut(&mut self.scene).expect("ray workers still hold the previous scene").update(map,g,dark);
        for worker in &mut self.workers {
            let job=Job{scene:Arc::clone(&self.scene),columns:std::mem::take(&mut worker.columns)};
            worker.submit.send(job).expect("ray worker stopped");
        }
        let mut center_wall=0.0;
        for worker in &mut self.workers {
            let (columns,wall)=worker.receive.recv().expect("ray worker stopped");
            worker.columns=columns;
            center_wall+=wall;
        }
        // Interleave rays so that worker load is balanced even when only one side of the view is busy.
        let count=self.workers.len();
        for (y,row) in frame.chunks_exact_mut(WIDTH).take(self.scene.rows).enumerate() {
            for (i,worker) in self.workers.iter().enumerate() {
                let colors=worker.columns[y..].iter().step_by(RAY_HEIGHT);
                for (&color,pair) in colors.zip(row.chunks_exact_mut(2).skip(i).step_by(count)) {
                    pair.fill(color);
                }
            }
        }
        (self.scene.cy as i32,center_wall)
    }
}

thread_local! {
    static RENDERER:RefCell<Renderer>=RefCell::new(Renderer::new());
}

pub(super) fn render(map:&Map,g:&Game,frame:&mut [u32],dark:bool)->(i32,f32) {
    RENDERER.with(|renderer|renderer.borrow_mut().draw(map,g,frame,dark))
}

#[cfg(test)]
mod pickup_tests {
    use super::*;

    #[test]
    fn resting_edges_fit_the_surfaces_under_all_campaign_pickups() {
        for chapter in Chapter::all() {
            let map=chapter.layout();
            for pickup in chapter.definition().pickups {
                let sprite=pickup.kind.sprite();
                let bounds=SpriteBounds::get(sprite);
                assert!(bounds.top<bounds.bottom && bounds.left<bounds.right
                    && bounds.left<=bounds.base_left && bounds.base_left<bounds.base_right && bounds.base_right<=bounds.right,
                    "Invalid sprite support bounds for slot {}",sprite.bounds_slot);
                let size=pickup.size*sprite.scale;
                let texel=size/sprite.edge as f32;
                let radius=bounds.contact_radius(size,sprite.edge);
                let height=(bounds.bottom-bounds.top) as f32*texel;
                let ground=map.floor(pickup.pos);
                for dx in [-radius,radius] {
                    for dy in [-radius,radius] {
                        let x=(pickup.pos.x+dx).floor() as i32;
                        let y=(pickup.pos.y+dy).floor() as i32;
                        assert!(!solid(&map,x,y,false) && map.floor_at(x,y)==ground && ground+height<map.ceiling_at(x,y),
                            "{} pickup at {:?} intersects terrain",chapter.title(),pickup.pos);
                    }
                }
            }
        }
    }

    #[test]
    fn foreground_cover_hides_both_the_pickup_and_its_contact() {
        let chapter=Chapter::FOUNDRY;
        let pickup=chapter.definition().pickups.iter().position(|pickup|pickup.pos==foundry::CELLS).unwrap();
        let open=chapter.layout();
        let mut blocked=open;
        blocked[27][12]=b'#';
        let mut game=chapter.begin(None);
        game.active_ants.fill(false);
        game.collected.fill(true);
        game.pos=point(12.5,28.7);
        game.view_floor=open.floor(game.pos);
        game.angle=-FRAC_PI_2;
        let mut scene=Scene::new();
        let mut capture=|map:&Map,game:&Game| {
            scene.update(map,game,true);
            let mut column=[0;RAY_HEIGHT];
            let mut depth=[f32::INFINITY;RAY_HEIGHT];
            scene.draw_ray(WIDTH/2,&mut column,&mut depth);
            column
        };
        let empty=capture(&open,&game);
        let covered=capture(&blocked,&game);
        game.collected[pickup]=false;
        assert_ne!(capture(&open,&game),empty);
        assert_eq!(capture(&blocked,&game),covered);
    }
}

#[cfg(test)]
mod door_tests {
    use super::*;
    use crate::simulation::{InputFrame, STEP};

    #[test]
    fn amber_run_east_gate_opens_without_the_core() {
        let chapter=Chapter::BURROW;
        let base=chapter.layout();
        let mut game=chapter.begin(None);
        game.ants.iter_mut().for_each(|ant|ant.hp=0);
        let entry=point(7.5,18.5);
        let far_side=point(11.5,18.5);
        let mut scene=Scene::new();
        let mut gate_depths=|game:&mut Game| {
            let level=game.level(&base);
            game.pos=entry;
            game.angle=0.0;
            game.view_floor=level.floor(entry);
            scene.update(&level,game,true);
            let mut column=[0;RAY_HEIGHT];
            let mut depth=[f32::INFINITY;RAY_HEIGHT];
            scene.draw_ray(WIDTH/2,&mut column,&mut depth);
            let center=scene.cy as usize;
            [depth[center-70],depth[center+115]]
        };
        let gate=10.0-entry.x;
        assert_eq!(gate_depths(&mut game),[gate;2]);
        let link=&sectors::plan(chapter).links[0];
        game.pos=link.stand;
        game.angle=FRAC_PI_2;
        game.step_player(&base,InputFrame{interact:true,..InputFrame::default()});
        for _ in 0..24 {game.step_player(&base,InputFrame::default());}
        let [upper,lower]=gate_depths(&mut game);
        assert_eq!(upper,gate);
        assert!(lower>gate,"The moving shutter should reveal the floor below it");
        assert!(!visible(&game.level(&base),entry,far_side,false));
        for _ in 0..(OPEN_TIME/STEP).ceil() as usize {
            game.step_player(&base,InputFrame::default());
        }
        assert!(!game.core);
        assert!(gate_depths(&mut game).into_iter().all(|depth|depth>gate));
        for _ in 0..90 {game.step_player(&base,InputFrame{forward:1.0,..InputFrame::default()});}
        assert!(game.pos.x>=far_side.x,"Player stopped at {:?}",game.pos);
    }


    #[test]
    fn enemy_charge_cannot_cross_the_amber_run_shutter_while_it_moves() {
        let chapter=Chapter::BURROW;
        let base=chapter.layout();
        let mut game=chapter.begin(None);
        game.pos=point(8.5,18.5);
        game.ants.iter_mut().for_each(|ant|ant.hp=0);
        game.ants[0]=Ant::new(point(11.5,18.5),AntKind::Worker);
        game.ants[0].heading=std::f32::consts::PI;
        game.ants[0].charge=1.0;
        game.map_progress.sector_gates[0]=OPEN_TIME/2.0;
        let level=game.level(&base);
        for _ in 0..30 {game.tick_enemies(&level,STEP);}
        assert!(game.ants[0].pos.x>=11.0);
        assert!(game.acid.is_empty());
        game.map_progress.sector_gates[0]=OPEN_TIME;
        let level=game.level(&base);
        for _ in 0..30 {game.tick_enemies(&level,STEP);}
        assert!(game.ants[0].pos.x<10.0);
    }

    #[test]
    fn sector_shutter_stays_visible_when_the_objective_still_blocks_it() {
        let chapter=Chapter::ROOTS;
        let base=chapter.layout();
        let mut game=chapter.begin(None);
        let mut scene=Scene::new();
        game.map_progress.sector_gates=[OPEN_TIME,OPEN_TIME/2.0,0.0];
        let (x,y)=roots::SEED_GATE;
        let level=game.level(&base);
        scene.update(&level,&game,true);
        assert!(solid(&level,x as i32,y as i32,false));
        assert!(solid(&scene.view_map,x as i32,y as i32,false));
        game.core=true;
        game.map_progress.core_gate=OPEN_TIME;
        let level=game.level(&base);
        scene.update(&level,&game,true);
        assert!(solid(&level,x as i32,y as i32,true));
        assert!(!solid(&scene.view_map,x as i32,y as i32,true));
    }
}
