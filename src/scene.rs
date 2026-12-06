use super::*;
use std::cell::RefCell;
use std::sync::{Arc,OnceLock,mpsc};

mod materials;
use materials::{Plane, Wall, WallFace};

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
        for tile in view_map.iter_mut().flatten() {
            if g.door_motion(*tile).is_some_and(|open|open>0.0) { *tile=b'.'; }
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
        self.exit_lever=LeverState::new(g.door,g.chapter.definition().exit.ready(g));
        self.armory_lever=LeverState::new(g.armory_door,true);
        self.lift_lever=LeverState::new(g.lift.lower_opening(),g.core);
        self.spillway_levers=g.spillway_gate.map(|phase|LeverState::new(phase,true));
        self.sector_levers=g.sector_gates.map(|phase|LeverState::new(phase,true));
        self.survey_markers=g.survey_markers;
        self.survey_exit_visible=g.chapter==Chapter::ROOTS && g.secret_progress[roots::LOST_SURVEY_SECRET].1;
        for tile in b"DFACGQLU56d" {
            self.doors[*tile as usize]=g.door_motion(*tile);
        }
        for secret in self.chapter.definition().secrets {
            self.doors[secret.material as usize]=g.door_motion(secret.material);
        }
        self.cx=cx;
        self.cy=cy;
        self.dx=dx;
        self.dy=dy;
        self.focal=focal;
        self.dark=dark;
    }

    fn draw_ray(&self,x:usize,column:&mut [u32],depth:&mut [f32;RAY_HEIGHT])->f32 {
        let (cx,cy,dx,dy,focal)=(self.cx,self.cy,self.dx,self.dy,self.focal);
        let dark=self.dark;
        let hud=self.rows as i32;
        let column=&mut column[..self.rows];
        let depth=&mut depth[..self.rows];
        let (ant_w_px,ant_h_px)=(288,264);
        let map_definition=self.chapter.definition();
        let shade=|color,position,range,roof| {
            let lit=(map_definition.shade)(color,position,range,roof);
            let brightest=((lit>>16)&255).max((lit>>8)&255).max(lit&255);
            let gain=if roof { 210+brightest/7 } else { 222+brightest/8 };
            rgb(((lit>>16)&255)*gain/255,((lit>>8)&255)*gain/255,(lit&255)*gain/255)
        };
        let sectors=sectors::zones(self.chapter);
        let lights=lighting::field(self.chapter);
        let fire_level=lighting::fire_level(if self.chapter==Chapter::BURROW {self.hearth_time} else {self.time});
        let layout=sectors::plan(self.chapter);
        let room=&layout.room;
        let portal=&layout.exit;
        let surface_floor=|x:i32,y:i32| surface_floor(&self.map,self.chapter,self.platform,x,y);
        let u=(x as f32-cx)/focal;
        let (rx,ry)=(dx-dy*u,dy+dx*u);
        let ray_length=rx.hypot(ry);
        let mut enter=0.024;
        let eye=self.floor+0.56;
        let hit=trace(&self.view_map,self.pos,rx,ry,self.core,|tx,ty,edge| {
            let in_portal=portal.contains(tx,ty);
            let in_hearth=self.chapter==Chapter::BURROW && burrow::hearth::contains(tx,ty);
            let room_style=room.contains(tx,ty).then_some(room.style);
            let portal_orientation=in_portal.then_some(portal.approach.x!=portal.stand.x);
            let room_light=lighting::at(lights,tx,ty).torchlight(self.time);
            let exit=edge.distance.max(enter);
            let low=surface_floor(tx,ty);
            let high=self.map.ceiling_at(tx,ty);
            let project=|z:f32,t:f32| cy+(eye-z)*focal/t;
            for (height,is_roof) in [(low,false),(high,true)] {
                // A plane is visible from its exposed side, including lower ceilings viewed from a ledge.
                if (is_roof && eye>=height) || (!is_roof && eye<=height) { continue; }
                let near=project(height,enter);
                let far=project(height,exit);
                let first=near.min(far).ceil().max(0.0) as usize;
                let end=near.max(far).ceil().min(hud as f32) as usize;
                let on_lift=map_definition.burrow_mechanisms && !is_roof
                    && (tx,ty)==(LIFT_ENTRY.0 as i32,LIFT_ENTRY.1 as i32);
                let plane=Plane::select(self.chapter,room_style,portal_orientation,on_lift,
                    map_definition.burrow_mechanisms && !in_hearth);
                for y in first..end {
                    let t=(eye-height)*focal/(y as f32-cy);
                    if t>=depth[y] { continue; }
                    depth[y]=t;
                    let wx=self.pos.x+rx*t;
                    let wy=self.pos.y+ry*t;
                    let mut c=plane.sample(wx,wy,t,is_roof,self.time);
                    if !is_roof && in_hearth {
                        if let Some((cloth,alpha))=burrow::hearth::rug(wx,wy) {
                            c=sectors::surfaces::mix(c,cloth,alpha);
                        }
                    }
                    if !is_roof && (0..W as i32).contains(&tx) && (0..H as i32).contains(&ty) {
                        if let Some(burrow)=self.open_burrows[ty as usize*W+tx as usize] {
                            const HOLE:&[u8;128*128*4]=include_bytes!("../assets/burrow-hole.bgra");
                            let u=(wx-burrow.x)/0.88+0.5;
                            let v=(wy-burrow.y)/0.88+0.5;
                            if (0.0..1.0).contains(&u) && (0.0..1.0).contains(&v) {
                                let offset=((v*128.0) as usize*128+(u*128.0) as usize)*4;
                                if HOLE[offset+3]>=128 {
                                    c=rgb(HOLE[offset+2] as u32,HOLE[offset+1] as u32,HOLE[offset] as u32);
                                }
                            }
                        }
                    }
                    if dark {
                        let lit=shade(c,point(wx,wy),t,is_roof);
                        c=if in_portal {sectors::surfaces::mix(lit,c,115)} else {lit};
                        let sector=sectors::at(sectors,tx,ty);
                        if sector>0 && !in_portal { c=sectors::surfaces::mix(c,sectors::COLORS[sector],if is_roof {13} else {22}); }
                        if map_definition.burrow_mechanisms && !is_roof && is_nursery(wx,wy) {
                            let pooled=(wx*1.7).sin()+(wy*1.23).cos()>1.05;
                            if pooled && ((wx*20.0).floor()+(wy*28.0).floor()).rem_euclid(19.0)<1.0 {
                                let cool=light_pool(wx,wy,point(9.4,11.35),3.6);
                                let copper=light_pool(wx,wy,point(10.7,14.4),3.7);
                                if cool>0.17 || copper>0.17 {
                                    let r=((c>>16)&255)+(copper*43.0) as u32;
                                    let gr=((c>>8)&255)+(cool*29.0+copper*20.0) as u32;
                                    let b=(c&255)+(cool*34.0) as u32;
                                    c=rgb(r.min(255),gr.min(255),b.min(255));
                                }
                            }
                        }
                    }
                    column[y]=if dark {room_light.shade(c,fire_level)} else {c};
                }
            }
            let material=tile(&self.map,edge.x,edge.y);
            let origin_front=ancient_burrow::origin_front(self.chapter,edge);
            let blocked=solid(&self.view_map,edge.x,edge.y,self.core);
            let relief = if blocked {
                ancient_burrow::relief_on_face(self.chapter, edge, rx, ry)
            } else { None };
            let u=edge.along.rem_euclid(1.0);
            let reverse_u=if edge.side {rx<0.0} else {ry>0.0};
            let facing_u=if reverse_u {1.0-u} else {u};
            let gate=sectors::gate_index(material)
                .map(|index|(index,sectors::gate_face(&self.map,edge,material,reverse_u)));
            let sector_mark=sectors::gate_index(material).or_else(||sectors::panel_index(material))
                .map(|index|sectors::COLORS[index+1]);
            let face=(edge.x as usize,edge.y as usize);
            let survey_hatch=self.survey_exit_visible && face==roots::LOST_SURVEY_PANEL;
            let hidden_handle=matches!(material,b'1'..=b'4'|b'n') && map_definition.secrets.iter().any(|secret| {
                secret.material==material && if secret.doors.len()<=2 {secret.doors.contains(&face)}
                    else {secret.doors[secret.doors.len()/2]==face}
            });
            let jamb=portal.jamb(edge.x,edge.y,edge.side).and_then(|near_end| {
                let margin=if near_end {1.0-u} else {u};
                (margin<0.23).then_some(margin/0.23)
            });
            let portal_lintel=!blocked && portal.contains(edge.x,edge.y);
            let next_low=surface_floor(edge.x,edge.y);
            let next_high=self.map.ceiling_at(edge.x,edge.y);
            let bars=material==b'W';
            let sill=low.max(next_low).max(if edge.x==LIFT_VIEW.0 as i32 && edge.y==LIFT_VIEW.1 as i32 {0.44} else {0.0})+0.04;
            let lintel=(sill+0.69).min(high.min(next_high));
            let full_window=bars && (edge.along.rem_euclid(1.0)*5.0).fract()<0.22;
            let door=self.doors[material as usize];
            let bricks=door.filter(|_| self.chapter==Chapter::BURROW && face==burrow::hearth::PANEL)
                .map(|open|burrow::hearth::door::Column::new(open,u));
            let empty=(0.0,0.0,None);
            let floor_band=(low,low.max(next_low),None);
            let ceiling_band=(high.min(next_high),high,None);
            let frame_height=(high-low).max(0.001);
            let bands=if bricks.is_some() {[(low,high,Some(0.0)),floor_band,ceiling_band]}
                else if let Some(open)=door {
                    if open==0.0 {[(low,high,Some(open)),empty,empty]}
                    else {[(low+open*frame_height,high,Some(open)),floor_band,ceiling_band]}
                } else if blocked || full_window {[(low,high,None),empty,empty]}
                    else if bars {[(low,sill,None),(lintel,high,None),empty]}
                    else {[floor_band,ceiling_band,empty]};
            let door_top=project(high,exit);
            let door_bottom=project(low,exit);
            let floor=low;
            let surface=WallFace {
                scene:self,edge,u,facing_u,material,depth:exit,room_style,direction:point(rx,ry),
                full_window,hidden_handle,
            };
            let portal_wall=match material {
                b'?' if portal.faces_panel(edge,rx,ry)=>Some(Wall::Exit),
                _ if origin_front=>Some(Wall::Origin),
                _ if survey_hatch=>Some(Wall::SurveyHatch),
                _ if in_portal || portal_lintel=>Some(Wall::Portal(u)),
                _=>jamb.map(Wall::Portal),
            };
            let in_portal_wall=portal_wall.is_some();
            for (low,high,lift) in bands {
                if high-low<=0.001 { continue; }
                // Hardware stays at reach height in galleries with a taller roof.
                let hardware_offset=(floor+1.12-high)/1.12;
                let hardware_scale=(high-low)/1.12;
                let top=project(high,exit);
                let bottom=project(low,exit);
                let first=top.ceil().max(0.0) as usize;
                let end=bottom.ceil().min(hud as f32) as usize;
                let tag=if door.is_some() && lift.is_none() {b'.'} else {material};
                let texture=portal_wall.unwrap_or_else(|| {
                    if let Some((index,face))=&gate { Wall::SectorGate { index:*index, face } }
                    else if let Some((tag, u)) = relief { Wall::Relief { tag, u } }
                    else { Wall::for_tile(&surface,tag,layout) }
                });
                for y in first..end {
                    if exit>depth[y] { continue; }
                    let v=(y as f32-top)/(bottom-top).max(0.01);
                    let v=if let Some(lift)=lift {
                        ((y as f32-door_top)/(door_bottom-door_top).max(0.01)+lift).clamp(0.0,1.0)
                    } else {v};
                    let hardware_v=hardware_offset+v*hardware_scale;
                    let z=high-v*(high-low);
                    let mut color=if let Some(bricks)=bricks.as_ref().filter(|_| lift.is_some()) {
                        let Some(color)=bricks.sample(v) else { continue; };
                        color
                    } else { texture.sample(&surface,v,hardware_v,z) };
                    depth[y]=exit;
                    if sector_mark==Some(color) {
                        column[y]=color;
                        continue;
                    }
                    if dark {
                        let position=point(self.pos.x+rx*exit,self.pos.y+ry*exit);
                        let lit=shade(color,position,exit,false);
                        color=if in_portal_wall {sectors::surfaces::mix(lit,color,174)} else {lit};
                        let sector=sectors::at(sectors,tx,ty);
                        if sector>0 && !in_portal_wall && !matches!(material,b'@'|b'%'|b'&'|b'+'|b'='|b'*') {
                            color=sectors::surfaces::mix(color,sectors::COLORS[sector],13);
                        }
                    }
                    column[y]=if dark {room_light.shade(color,fire_level)} else {color};
                }
            }
            enter=exit;
        });
        for mark in &self.floor_marks {
            let radius=mark.radius;
            let offset=point(mark.pos.x-self.pos.x,mark.pos.y-self.pos.y);
            let projected_depth=offset.x*dx+offset.y*dy;
            let near=projected_depth-radius;
            let far=projected_depth+radius;
            let height=eye-mark.ground;
            if far<=0.024 || near>hit.distance || height<=0.0 { continue; }
            if (offset.x*ry-offset.y*rx).abs()>radius*ray_length { continue; }
            let start=(cy+focal*height/far).ceil().max(0.0) as usize;
            let end=(cy+focal*height/near.max(0.024)).ceil().min(hud as f32) as usize;
            for y in start..end {
                let t=focal*height/(y as f32-cy);
                if (depth[y]-t).abs()>0.008 { continue; }
                let wx=self.pos.x+rx*t;
                let wy=self.pos.y+ry*t;
                if (surface_floor(wx.floor() as i32,wy.floor() as i32)-mark.ground).abs()>0.01 { continue; }
                if let Some((source,alpha))=mark.sample(wx-mark.pos.x,wy-mark.pos.y) {
                    let source=if dark {shade(source,point(wx,wy),t,false)} else {source};
                    let old=column[y];
                    let blend=|shift:u32| (((source>>shift)&255)*alpha+((old>>shift)&255)*(255-alpha))/255;
                    column[y]=rgb(blend(16),blend(8),blend(0));
                }
            }
        }

        torches::RayColumn { ray:point(rx,ry),right:point(-dy,dx),eye,horizon:cy,focal,
            pixels:column,depth }.draw(&self.sconces);

        for loot in &self.props {
            let z=loot.depth;
            let height=eye-loot.ground;
            let radius=loot.contact_radius;
            let offset=point(loot.pos.x-self.pos.x,loot.pos.y-self.pos.y);
            if height>0.0 && z-radius<hit.distance && (offset.x*ry-offset.y*rx).abs()<radius*ray_length {
                let far=cy+focal*height/(z+radius);
                let near=cy+focal*height/(z-radius).max(0.024);
                for y in far.ceil().max(0.0) as usize..near.ceil().min(hud as f32) as usize {
                    let t=focal*height/(y as f32-cy);
                    if (depth[y]-t).abs()>0.008 { continue; }
                    let wx=self.pos.x+rx*t;
                    let wy=self.pos.y+ry*t;
                    if (surface_floor(wx.floor() as i32,wy.floor() as i32)-loot.ground).abs()>0.01 { continue; }
                    let q=((wx-loot.pos.x).powi(2)+(wy-loot.pos.y).powi(2))/(radius*radius);
                    if q<1.0 {
                        let c=column[y];
                        let gain=255-(58.0*(1.0-q)) as u32;
                        let dim=|shift:u32| ((c>>shift)&255)*gain/255;
                        column[y]=rgb(dim(16),dim(8),dim(0));
                    }
                }
            }

            if z>=hit.distance { continue; }
            let scale=loot.texel_scale;
            let bounds=loot.bounds;
            let offset=(x as f32-loot.x)/scale;
            let source_x=bounds.anchor()+if loot.mirror {-offset} else {offset};
            if source_x<bounds.left as f32 || source_x>=bounds.right as f32 { continue; }
            let foot=cy+focal*height/z;
            let top=foot-bounds.bottom as f32*scale;
            let first=(top+bounds.top as f32*scale-0.5).ceil().max(0.0) as usize;
            let end=(foot-0.5).ceil().min(hud as f32) as usize;
            let light=(1.03/(1.0+z*0.08)).max(0.65);
            for y in first..end {
                if z>depth[y] { continue; }
                let sy=(((y as f32+0.5-top)/scale) as usize).min(bounds.bottom-1);
                let i=(sy*loot.edge+source_x as usize)*4;
                if loot.pixels[i+3]<PROP_ALPHA { continue; }
                let sample=|offset:usize| (loot.pixels[i+offset] as f32*light).min(255.0) as u32;
                let source=rgb(sample(2),sample(1),sample(0));
                column[y]=if dark {
                    let ambient=shade(source,loot.pos,z*0.35,false);
                    let readable=sectors::surfaces::mix(source,ambient,85);
                    loot.room_light.shade(readable,fire_level)
                } else {source};
                depth[y]=z;
            }
        }
        for (drop,center,z) in &self.spray {
                let (center,z)=(*center,*z);
            let radius=(drop.size*focal/z).clamp(1.0,110.0);
            let d=(x as f32-center).abs();
            if d>=radius { continue; }
            let ground=surface_floor(drop.pos.x.floor() as i32,drop.pos.y.floor() as i32);
            let u=(x as f32-center)/radius;
            let h=radius*if drop.landed {
                match drop.fragment {1=>0.62,2=>0.48,_=>0.51}
            } else {0.72};
            let y=if drop.landed {cy+(eye-ground)*focal/z-h}
                else {cy+(eye-drop.z)*focal/z};
            let is_piece=drop.fragment>0 && drop.pattern!=255;
            let pattern=if drop.species==4 && is_piece {drop.fragment} else {drop.pattern};
            let rotation=f32::from(pattern)*2.39996+(drop.z-self.map.floor(drop.pos))*2.2;
            let (sin,cos)=if is_piece && !drop.landed {rotation.sin_cos()} else {(0.0,1.0)};
            let extent=if drop.landed {1.0} else {1.35};
            for row in (y-h*extent).ceil().max(0.0) as usize..(y+h*extent).ceil().min(hud as f32) as usize {
                if z>depth[row] { continue; }
                let v=(row as f32-y)/h.max(0.01);
                if is_piece {
                    let tile=if drop.species==4 {usize::from(drop.fragment.saturating_sub(1)).min(9)} else {fragment_tile(drop)};
                    let sx=((u*cos-v*sin)*60.0+64.0) as i32;
                    let sy=((u*sin+v*cos)*60.0+64.0) as i32;
                    if (0..128).contains(&sx) && (0..128).contains(&sy) {
                        let i=((tile*128+sy as usize)*128+sx as usize)*4;
                        let sprite=if drop.species==4 {include_bytes!("../assets/flood-regent-debris.bgra").as_slice()} else {ant_models::DEBRIS.as_slice()};
                        if sprite[i+3]>=ant_models::SOLID_ALPHA {
                            let color=rgb(sprite[i+2] as u32,sprite[i+1] as u32,sprite[i] as u32);
                            column[row]=if drop.landed && dark {
                                let ambient=shade(color,drop.pos,z,false);
                                let light=|shift:u32| (((color>>shift)&255)+((ambient>>shift)&255)*2)/3;
                                rgb(light(16),light(8),light(0))
                            } else {color};
                            if drop.landed { depth[row]=z; }
                        }
                    }
                    continue;
                }
                let boundary=u*u+v*v;
                let inner=boundary<0.45;
                if drop.fragment==3 {
                    let strand=(v-(u*7.9+0.9).sin()*0.43).abs();
                    if boundary>=0.58 && strand>=0.10*(1.0-u.abs()) { continue; }
                } else if boundary>=1.0 { continue; }
                let red=match (drop.landed,inner) {
                    (true,true)=>0x5d1a26,(true,false)=>0x3f181d,
                    (false,true)=>0xe84647,(false,false)=>0x972731,
                };
                column[row]=match (drop.fragment,inner) {
                    (1,true)=>0x90613e,(1,false)=>0x3e241e,
                    (2,true)=>0x906a46,(2,false)=>0x523323,
                    (3,true)=>0xa74639,(3,false)=>0x542523,
                    _=>red,
                };
            }
        }
        for (ant_x,z,ant,pose,mirror) in &self.actors {
            let (ant_x,z,mirror)=(*ant_x,*z,*mirror);
            if z>=hit.distance { continue; }
            let ant_w=focal*(if ant.is_regent() {1.52} else if ant.has_shell() {1.30} else if !ant.is_worker() {1.18} else {0.9})/z;
            if (x as f32-ant_x).abs()>=ant_w*0.5 { continue; }
            let ant_h=ant_w*0.85*pose.height;
            let bottom=cy+focal*(self.floor+0.56-self.map.floor(ant.pos))/z;
            let baseline=87.0/88.0;
            let top=bottom-ant_h*(baseline-pose.below_ground);
            let sx=(((x as f32-ant_x+ant_w*0.5)/ant_w*ant_w_px as f32) as usize).min(ant_w_px-1);
            let sx=if mirror {ant_w_px-1-sx} else {sx};
            for y in top.max(0.0) as usize..bottom.min(hud as f32) as usize {
                let sy=(((y as f32-top)/ant_h*ant_h_px as f32) as usize).min(ant_h_px-1);
                let i=pose.sample(sx,sy);
                let sprite=pose.pixels;
                let drip=if ant.death_slime && ant.fall>=0.33 {
                    let progress=((ant.fall-0.33)/0.28).clamp(0.0,1.0);
                    let (mouth_x,mouth_y)=[(239.0,218.0),(216.0,224.0),(255.0,220.0),(258.0,224.0)][ant.species()];
                    let (mouth_x,mouth_y)=if ant.is_regent() {(101.0,226.0)} else {(mouth_x,mouth_y)};
                    let streak=|origin_x:f32,origin_y:f32,length:f32,width:f32| {
                        let u=sx as f32-origin_x;
                        let v=sy as f32-origin_y;
                        let bend=(v*0.16).sin()*3.8+v*0.18;
                        let edge=(u-bend).abs();
                        (v>0.0 && v<progress*length && edge<width*(1.0-v/length*0.7))
                            .then_some(slime_color(ant.remains_family(),edge<1.6))
                    };
                    let wound_x=[135.0,129.0,122.0,132.0][ant.species()];
                    if ant.is_regent() {
                        streak(165.0,207.0,38.0,3.0).or_else(||streak(mouth_x,mouth_y,32.0,3.5))
                    } else {
                        streak(wound_x,167.0,94.0,4.0).or_else(||streak(mouth_x,mouth_y,58.0,3.8))
                    }
                } else {None};
                if (drip.is_some() || sprite[i+3]>=pose.cutoff) && z<=depth[y] {
                    let (r,g,b)=if let Some(color)=drip {((color>>16)&255,(color>>8)&255,color&255)}
                        else {(sprite[i+2] as u32,sprite[i+1] as u32,sprite[i] as u32)};
                    let shell=if ant.has_shell() {
                        if ant.shell_braced() {rgb(r,g,b)} else {rgb(r*5/6,g*4/5,b*5/6)}
                    } else if ant.is_spitter() {
                        let signal=if ant.spit_target.is_some() && (118..170).contains(&sx)
                            && (56..101).contains(&sy) {23} else {0};
                        rgb((r+signal/2).min(255),(g+signal).min(255),b)
                    } else if !ant.is_worker() {rgb(r*9/10,g*9/10,(b+13).min(255))}
                        else {rgb((r+9).min(255),g,b)};
                    let color=if dark {
                        let under=shade(shell,ant.pos,z*0.23,false);
                        let mix=|shift:u32| ((shell>>shift)&255)*3/5+((under>>shift)&255)*2/5;
                        rgb(mix(16),mix(8),mix(0))
                    } else {shell};
                    column[y]=color;
                    depth[y]=z;
                }
            }
        }
        for &(pos,center,z,phase) in &self.burrows {
            const SOIL:&[u8;192*80*4*4]=include_bytes!("../assets/burrow-emergence.bgra");
            if z>=hit.distance { continue; }
            let width=focal*0.846/z;
            let u=(x as f32-center)/width+0.5;
            if !(0.0..1.0).contains(&u) {continue;}
            let height=width*80.0/192.0;
            let bottom=cy+focal*(eye-self.map.floor(pos))/z;
            let top=bottom-height*0.96;
            let sx=(u*192.0) as usize;
            for y in top.max(0.0).ceil() as usize..bottom.min(hud as f32) as usize {
                if z>depth[y] { continue; }
                let sy=(((y as f32-top)/height)*80.0) as usize;
                let offset=((phase*80+sy.min(79))*192+sx.min(191))*4;
                if SOIL[offset+3]<128 { continue; }
                let soil=rgb(SOIL[offset+2] as u32,SOIL[offset+1] as u32,SOIL[offset] as u32);
                column[y]=if dark {shade(soil,pos,z*0.35,false)} else {soil};
                depth[y]=z;
            }
        }
        for (acid,center,z) in &self.acid_effects {
                let (center,z)=(*center,*z);
            let progress=if acid.splash {1.0-acid.time/0.24} else {0.0};
            let radius=(focal*(0.054+progress*0.19)/z).clamp(2.0,65.0);
            let across=(x as f32-center).abs()/radius;
            if across>=1.0 { continue; }
            let extent=(1.0-across*across).sqrt()*radius*if acid.splash {0.55} else {1.0};
            let row=cy+(eye-acid.height)*focal/z;
            for y in (row-extent).ceil().max(0.0) as usize..(row+extent).ceil().min(hud as f32) as usize {
                if z>=depth[y] { continue; }
                let up=(row-y as f32)/radius;
                let color=if acid.splash {
                    if progress>0.72 || ((y+x/2)%7)>2 { continue; }
                    0xacbe52
                } else if across*across+(up-0.30).powi(2)*2.1<0.17 {0xf6efab}
                else if across*across+up*up<0.55 {0xb6d65d}
                else {0x778d37};
                column[y]=color;
            }
        }
        hit.distance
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
