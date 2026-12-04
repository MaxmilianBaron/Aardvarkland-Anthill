use super::*;
use std::cell::RefCell;
use std::sync::{Arc,OnceLock,mpsc};

const RAY_HEIGHT:usize=HUD as usize;
const LOOT_EDGE:usize=192;
const LOOT_ALPHA:u8=225;

struct LootBounds { left:usize, right:usize, bottom:usize, top:usize }
impl LootBounds {
    fn get(pixels:&[u8],tile:usize,slot:usize)->&'static Self {
        static BOUNDS:[OnceLock<LootBounds>;9]=[const {OnceLock::new()};9];
        BOUNDS[slot].get_or_init(|| {
            let mut bounds=Self{left:LOOT_EDGE,right:0,bottom:0,top:LOOT_EDGE};
            let offset=tile*LOOT_EDGE*LOOT_EDGE*4;
            for (i,pixel) in pixels[offset..offset+LOOT_EDGE*LOOT_EDGE*4].chunks_exact(4).enumerate() {
                if pixel[3]<LOOT_ALPHA { continue; }
                let (x,y)=(i%LOOT_EDGE,i/LOOT_EDGE);
                bounds.left=bounds.left.min(x);
                bounds.right=bounds.right.max(x+1);
                bounds.top=bounds.top.min(y);
                bounds.bottom=bounds.bottom.max(y+1);
            }
            bounds
        })
    }
}

struct ProjectedLoot {
    pos:Point, x:f32, depth:f32, size:f32, pixels:&'static [u8], tile:usize,
    bounds:&'static LootBounds,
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
    core:bool,
    exit_lever:LeverState,
    armory_lever:LeverState,
    lift_lever:LeverState,
    spillway_levers:[LeverState;2],
    survey_markers:u8,
    doors:[Option<f32>;256],
    cx:f32,
    cy:f32,
    dx:f32,
    dy:f32,
    focal:f32,
    dark:bool,
    actors:Vec<(f32,f32,Ant,ant_animation::SpritePose,bool)>,
    loot:Vec<ProjectedLoot>,
    acid_effects:Vec<(Acid,f32,f32)>,
    spray:Vec<(Blood,f32,f32)>,
    floor_marks:Vec<FloorStain>,
    burrows:Vec<(Point,f32,f32,usize)>,
    open_burrows:Vec<Option<Point>>,
    sky:[u32;RAY_HEIGHT],
}

impl Scene {
    fn new()->Self {
        Self {
            map:Chapter::BURROW.layout(),view_map:Chapter::BURROW.layout(),pos:point(0.0,0.0),
            floor:0.0,platform:0.0,chapter:Chapter::BURROW,core:false,exit_lever:LeverState::new(0.0,false),
            armory_lever:LeverState::new(0.0,false),lift_lever:LeverState::new(0.0,false),spillway_levers:[LeverState::new(0.0,true),LeverState::new(0.0,true)],survey_markers:0,doors:[None;256],
            cx:0.0,cy:0.0,dx:0.0,dy:0.0,focal:0.0,dark:false,
            actors:Vec::new(),loot:Vec::new(),
            acid_effects:Vec::new(),spray:Vec::new(),floor_marks:Vec::new(),burrows:Vec::new(),open_burrows:vec![None;W*H],
            sky:std::array::from_fn(|y| {
                let q=((1.0-(2.0*y as f32/HEIGHT as f32-1.0).abs())*18.0) as u32;
                rgb(53+q,31+q,26+q)
            }),
        }
    }

    fn update(&mut self,map:&Map,g:&Game,dark:bool) {
        let fall=(g.death_age/0.62).clamp(0.0,1.0);
        let drop=fall*fall*(3.0-2.0*fall)*0.49;
        let phase=g.stride*std::f32::consts::TAU/1.52;
        let bob=(phase*2.0).cos()*g.gait*2.2;
        let (cx,cy)=(WIDTH as f32/2.0,HEIGHT as f32/2.0+(bob-(g.view_floor-drop)*68.0));
        let focal=WIDTH as f32*0.66;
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
            if matches!(spawn.when,Activation::Buried) && g.enemy_active(index) {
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
        self.loot.clear();
        for (index,pickup) in g.chapter.definition().pickups.iter().enumerate() {
            if g.collected[index] || !pickup.when.met(g) { continue; }
            let (pixels,tile,slot,scale)=pickup.kind.sprite();
            let (x,depth)=project(pickup.pos);
            let bounds=LootBounds::get(pixels,tile,slot);
            if depth>0.1 && bounds.bottom>bounds.top {
                self.loot.push(ProjectedLoot{pos:pickup.pos,x,depth,size:pickup.size*scale,pixels,tile,bounds});
            }
        }
        self.loot.sort_by(|a,b|b.depth.total_cmp(&a.depth));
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
        self.map=*map;
        self.view_map=view_map;
        self.pos=g.pos;
        self.floor=g.view_floor-drop;
        self.platform=g.platform_height();
        self.chapter=g.chapter;
        self.core=g.core;
        self.exit_lever=LeverState::new(g.door,g.chapter.definition().exit.ready(g));
        self.armory_lever=LeverState::new(g.armory_door,true);
        self.lift_lever=LeverState::new(g.lift_gate,g.core);
        self.spillway_levers=g.spillway_gate.map(|phase|LeverState::new(phase,true));
        self.survey_markers=g.survey_markers;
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
        let hud=HUD;
        let cozy=true;
        let (ant_w_px,ant_h_px)=(288,264);
        let map_definition=self.chapter.definition();
        let shade=|color,position,range,roof| {
            let lit=(map_definition.shade)(color,position,range,roof);
            let brightest=((lit>>16)&255).max((lit>>8)&255).max(lit&255);
            let gain=if roof { 210+brightest/7 } else { 222+brightest/8 };
            rgb(((lit>>16)&255)*gain/255,((lit>>8)&255)*gain/255,(lit&255)*gain/255)
        };
        let surface_floor=|x:i32,y:i32| if map_definition.burrow_mechanisms && (x,y)==(LIFT_ENTRY.0 as i32,LIFT_ENTRY.1 as i32) {
            self.platform
        } else { self.map.floor_at(x,y) };
        let u=(x as f32-cx)/focal;
        let (rx,ry)=(dx-dy*u,dy+dx*u);
        let ray_length=rx.hypot(ry);
        let mut enter=0.024;
        let eye=self.floor+0.56;
        let hit=trace(&self.view_map,self.pos,rx,ry,self.core,|tx,ty,edge| {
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
                for y in first..end {
                    let t=(eye-height)*focal/(y as f32-cy);
                    if t>=depth[y] { continue; }
                    depth[y]=t;
                    let wx=self.pos.x+rx*t;
                    let wy=self.pos.y+ry*t;
                    let mut c=if map_definition.burrow_mechanisms && !is_roof && (tx,ty)==(LIFT_ENTRY.0 as i32,LIFT_ENTRY.1 as i32) {
                        let cross=wx.rem_euclid(1.0);
                        if !(0.10..=0.90).contains(&cross) {0x8e6335}
                        else {mine_material(0,cross,wy.rem_euclid(1.0),1.04)}
                    } else if map_definition.burrow_mechanisms {
                        plane_color(wx,wy,t,is_roof,cozy)
                    } else {
                        campaign_plane(wx,wy,t,is_roof)
                    };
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
                        c=shade(c,point(wx,wy),t,is_roof);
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
                    column[y]=c;
                }
            }
            let material=tile(&self.map,edge.x,edge.y);
            let blocked=solid(&self.view_map,edge.x,edge.y,self.core);
            let next_low=surface_floor(edge.x,edge.y);
            let next_high=self.map.ceiling_at(edge.x,edge.y);
            let bars=material==b'W';
            let sill=low.max(next_low).max(if edge.x==LIFT_VIEW.0 as i32 && edge.y==LIFT_VIEW.1 as i32 {0.44} else {0.0})+0.04;
            let lintel=(sill+0.69).min(high.min(next_high));
            let full_window=bars && (edge.along.rem_euclid(1.0)*5.0).fract()<0.22;
            let door=self.doors[material as usize];
            let empty=(0.0,0.0,false);
            let floor_band=(low,low.max(next_low),false);
            let ceiling_band=(high.min(next_high),high,false);
            let frame_height=(high-low).max(0.001);
            let bands=if let Some(open)=door {
                if open==0.0 {
                    [(low,high,true),empty,empty]
                } else {
                    let panel_bottom=low+open*frame_height;
                    [(panel_bottom,high,true),floor_band,ceiling_band]
                }
            } else if blocked || full_window {[(low,high,false),empty,empty]}
                else if bars {[(low,sill,false),(lintel,high,false),empty]}
                else {[floor_band,ceiling_band,empty]};
            let door_top=project(high,exit);
            let door_bottom=project(low,exit);
            for (low,high,panel) in bands {
                if high-low<=0.001 { continue; }
                let top=project(high,exit);
                let bottom=project(low,exit);
                let first=top.ceil().max(0.0) as usize;
                let end=bottom.ceil().min(hud as f32) as usize;
                for y in first..end {
                    if exit>depth[y] { continue; }
                    depth[y]=exit;
                    let v=(y as f32-top)/(bottom-top).max(0.01);
                    let v=if panel {
                        let shift=door.unwrap_or(0.0);
                        ((y as f32-door_top)/(door_bottom-door_top).max(0.01)+shift).clamp(0.0,1.0)
                    } else {v};
                    let mut color=match if door.is_some() && !panel {b'.'} else {material} {
                        b'D'=>clay_door(edge,v),
                        b'C'=> {
                            let rim=edge.along.rem_euclid(1.0);
                            if rim<0.025 || rim>0.975 {0x825c40}
                            else {mine_material(1,edge.along*0.72,v,0.93)}
                        }
                        b'A'=> {
                            let u=edge.along.rem_euclid(1.0);
                            if (u-0.77).abs()<0.038 && (v-0.59).abs()<0.07 {0xa66c3c}
                            else {clay_door(edge,v)}
                        }
                        b'Z'=>roots::bark(edge.along.rem_euclid(1.0),v,exit),
                        b'I'=>foundry::wall_lamp(edge.along.rem_euclid(1.0),v),
                        b'1'..=b'4'=>{
                            let u=edge.along.rem_euclid(1.0);
                            if matches!(self.chapter,Chapter::ROOTS|Chapter::SURVEY) {roots::secret_bark(material,u,v,exit)}
                            else {foundry::secret_panel(material,u,v)}
                        },
                        b'R'=>relay::relay_wall(edge.along.rem_euclid(1.0),v),
                        b'M'=>foundry::storage_wall(edge.along.rem_euclid(1.0),v),
                        b'X'=>foundry::furnace(edge.along.rem_euclid(1.0),v),
                        b'J'|b'K'|b'Y'=>foundry::route_plate(material,edge.along.rem_euclid(1.0),v),
                        b'7'|b'8'=>control_surface(edge.along.rem_euclid(1.0),v,self.spillway_levers[usize::from(material-b'7')]),
                        b'a'..=b'c'=>control_surface(edge.along.rem_euclid(1.0),v,
                            LeverState::new(if material-b'a'<self.survey_markers {OPEN_TIME} else {0.0},true)),
                        b'd'|b'e'=>roots::secret_bark(b'2',edge.along.rem_euclid(1.0),v,exit),
                        b'T'=>control_surface(edge.along.rem_euclid(1.0),v,self.exit_lever),
                        b'S'|b'B'=>control_surface(edge.along.rem_euclid(1.0),v,
                            if material==b'S' {self.armory_lever} else {self.lift_lever}),
                        b'W'=>if full_window {0x6a4839} else {mine_material(1,edge.along*0.72,v,0.98)},
                        b'L'|b'U'|b'G'|b'Q'|b'F'|b'5'|b'6'=>mine_material(0,edge.along.rem_euclid(1.0),v,0.9),
                        _=>wall_color(&self.map,edge,v,cozy,blocked,point(tx as f32+0.5,ty as f32+0.5)),
                    };
                    if dark {
                        let position=point(self.pos.x+rx*exit,self.pos.y+ry*exit);
                        color=shade(color,position,exit,false);
                    }
                    column[y]=color;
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

        for loot in &self.loot {
            let z=loot.depth;
            if z>=hit.distance { continue; }
            let scale=(focal*loot.size/z).min(310.0)/LOOT_EDGE as f32;
            let bounds=loot.bounds;
            let source_center=(bounds.left+bounds.right) as f32*0.5;
            let source_x=(x as f32+0.5-loot.x)/scale+source_center;
            if source_x<bounds.left as f32 || source_x>=bounds.right as f32 { continue; }
            let ground=surface_floor(loot.pos.x.floor() as i32,loot.pos.y.floor() as i32);
            let foot=cy+focal*(eye-ground)/z;
            let top=foot-bounds.bottom as f32*scale;
            let first=(top+bounds.top as f32*scale-0.5).ceil().max(0.0) as usize;
            let end=(foot-0.5).ceil().min(hud as f32) as usize;

            // Ground contact darkens only the visible floor plane under the pickup.
            let shadow_radius=(bounds.right-bounds.left) as f32*scale*0.42;
            let across=(x as f32-loot.x)/shadow_radius;
            if across.abs()<1.0 {
                let half_height=(shadow_radius*0.28).max(0.6)*(1.0-across*across).sqrt();
                for y in (foot-half_height).ceil().max(0.0) as usize..(foot+half_height).ceil().min(hud as f32) as usize {
                    if (depth[y]-z).abs()>loot.size*0.40 { continue; }
                    let surface_height=eye-(y as f32-cy)*depth[y]/focal;
                    if (surface_height-ground).abs()>0.02 { continue; }
                    let wx=self.pos.x+rx*depth[y];
                    let wy=self.pos.y+ry*depth[y];
                    if (surface_floor(wx.floor() as i32,wy.floor() as i32)-ground).abs()>0.01 { continue; }
                    let c=column[y];
                    let dim=|shift:u32| ((c>>shift)&255)*4/5;
                    column[y]=rgb(dim(16),dim(8),dim(0));
                }
            }

            let light=(1.03/(1.0+z*0.08)).max(0.65);
            for y in first..end {
                if z>depth[y] { continue; }
                let sy=(((y as f32+0.5-top)/scale) as usize).min(bounds.bottom-1);
                let i=((loot.tile*LOOT_EDGE+sy)*LOOT_EDGE+source_x as usize)*4;
                if loot.pixels[i+3]<LOOT_ALPHA { continue; }
                let sample=|offset:usize| (loot.pixels[i+offset] as f32*light).min(255.0) as u32;
                let source=rgb(sample(2),sample(1),sample(0));
                column[y]=if dark {
                    let ambient=shade(source,loot.pos,z*0.35,false);
                    let mix=|shift:u32| ((ambient>>shift)&255)/3+(((source>>shift)&255)*2)/3;
                    rgb(mix(16),mix(8),mix(0))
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
            let ant_w=focal*(if ant.lockkeeper {1.52} else if ant.warden {1.30} else if ant.guard {1.18} else {0.9})/z;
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
                    let (mouth_x,mouth_y)=if ant.lockkeeper {(101.0,226.0)} else {(mouth_x,mouth_y)};
                    let streak=|origin_x:f32,origin_y:f32,length:f32,width:f32| {
                        let u=sx as f32-origin_x;
                        let v=sy as f32-origin_y;
                        let bend=(v*0.16).sin()*3.8+v*0.18;
                        let edge=(u-bend).abs();
                        (v>0.0 && v<progress*length && edge<width*(1.0-v/length*0.7))
                            .then_some(slime_color(ant.remains_family(),edge<1.6))
                    };
                    let wound_x=[135.0,129.0,122.0,132.0][ant.species()];
                    if ant.lockkeeper {
                        streak(165.0,207.0,38.0,3.0).or_else(||streak(mouth_x,mouth_y,32.0,3.5))
                    } else {
                        streak(wound_x,167.0,94.0,4.0).or_else(||streak(mouth_x,mouth_y,58.0,3.8))
                    }
                } else {None};
                if (drip.is_some() || sprite[i+3]>=pose.cutoff) && z<=depth[y] {
                    let (r,g,b)=if let Some(color)=drip {((color>>16)&255,(color>>8)&255,color&255)}
                        else {(sprite[i+2] as u32,sprite[i+1] as u32,sprite[i] as u32)};
                    let shell=if ant.warden {
                        if ant.shell_braced() {rgb(r,g,b)} else {rgb(r*5/6,g*4/5,b*5/6)}
                    } else if ant.spitter {
                        let signal=if ant.spit_target.is_some() && (118..170).contains(&sx)
                            && (56..101).contains(&sy) {23} else {0};
                        rgb((r+signal/2).min(255),(g+signal).min(255),b)
                    } else if ant.guard {rgb(r*9/10,g*9/10,(b+13).min(255))}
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
                    column.copy_from_slice(&scene.sky);
                    depth.fill(f32::INFINITY);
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
        for (y,row) in frame.chunks_exact_mut(WIDTH).take(RAY_HEIGHT).enumerate() {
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
