// Generated opaque sprites can contain a wide, dark alpha fringe.
pub(super) fn sprite_alpha(alpha:u8)->u8 {
    (u16::from(alpha.saturating_sub(231)).min(17)*255/17) as u8
}

use super::*;

pub(super) const RESONATOR_STAND:&[u8;192*192*4]=include_bytes!("../assets/resonator-stand.bgra");
pub(super) const PICKUPS:&[u8;192*192*4*4]=include_bytes!("../assets/mine-pickups-finish.bgra");
pub(super) const RESONATOR: &[u8;116*116*4] = include_bytes!("../assets/resonator-aligned-grip.bgra");
pub(super) const MINE_FINISH:&[u8;4*256*256*4]=include_bytes!("../assets/mine-finish-materials.bgra");
pub(super) const MATERIALS:&[u8;4*256*256*4]=include_bytes!("../assets/nursery-materials.bgra");
pub(super) fn is_nursery(x:f32,y:f32)->bool {
    (8.95..20.85).contains(&x) && (6.70..15.20).contains(&y)
}

pub(super) fn light_pool(x:f32,y:f32,center:Point,radius:f32)->f32 {
    let dx=f64::from(x-center.x);
    let dy=f64::from(y-center.y);
    let squared=dx*dx+dy*dy;
    if squared>=f64::from(radius)*f64::from(radius) {return 0.0;}
    let strength=(1.0-squared.sqrt() as f32/radius).max(0.0);
    strength*strength
}

pub(super) fn mirrored_texel(value:f32)->usize {
    let period=value-(value*0.5).floor()*2.0;
    ((period.min(2.0-period)*256.0) as usize).min(255)
}

pub(super) fn mine_material(tile:usize,u:f32,v:f32,light:f32)->u32 {
    let panel_texel=|value:f32| ((value.clamp(0.0,1.0)*256.0) as usize).min(255);
    let x=if tile==3 {panel_texel(u)} else {mirrored_texel(u)};
    let y=if tile==3 {panel_texel(v)} else {mirrored_texel(v)};
    let i=(tile*256*256+y*256+x)*4;
    let channel=|base:u8| (base as f32*light).clamp(0.0,255.0) as u32;
    rgb(channel(MINE_FINISH[i+2]),channel(MINE_FINISH[i+1]),channel(MINE_FINISH[i]))
}
pub(super) fn painted_surface(tile:usize,u:f32,v:f32,world:Point,depth:f32,light:f32)->u32 {
    let x=mirrored_texel(u);
    let y=mirrored_texel(v);
    let i=(tile*256*256+y*256+x)*4;
    let warm=light_pool(world.x,world.y,point(10.65,14.58),4.6);
    let green=light_pool(world.x,world.y,point(9.42,11.44),2.6)
        +0.65*light_pool(world.x,world.y,point(12.32,12.42),2.0);
    let falloff=light/(1.0+depth*0.09);
    let r=(MATERIALS[i+2] as f32*(falloff+warm*0.32)+warm*32.0).min(255.0);
    let g=(MATERIALS[i+1] as f32*(falloff+warm*0.18)+green*41.0+warm*11.0).min(255.0);
    let b=(MATERIALS[i] as f32*falloff+green*31.0).min(255.0);
    rgb(r as u32,g as u32,b as u32)
}
pub(super) fn dark_grade(color:u32,pos:Point,depth:f32,roof:bool)->u32 {
    let (r,g,b)=(((color>>16)&255) as f32,((color>>8)&255) as f32,(color&255) as f32);
    let lamp=if is_nursery(pos.x,pos.y) {point(11.2,14.66)}
        else if pos.x>23.0 && pos.y<12.0 {point(27.5,5.1)}
        else if pos.y>=17.0 && pos.x>9.0 {point(17.65,17.1)}
        else {point(6.6,15.2)};
    let warm=light_pool(pos.x,pos.y,lamp,if roof {5.0} else {5.8});
    let cold=light_pool(pos.x,pos.y,point(9.4,11.35),3.7)
        +light_pool(pos.x,pos.y,point(12.4,12.4),2.6)*0.45;
    let shade=((if roof {0.52} else {0.69})/(1.0+depth*0.058)).max(0.27);
    let luminance=r*0.33+g*0.50+b*0.17;
    let cap=|v:f32|v.clamp(0.0,255.0) as u32;
    rgb(cap(r*(shade+warm*0.38)+warm*35.0-cold*5.0),
        cap(g*(shade+warm*0.32)+warm*15.0+cold*(18.0+luminance*0.18)),
        cap(b*(shade+0.07+warm*0.13)+warm*3.0+cold*(23.0+luminance*0.17)))
}
pub(super) fn plane_color(wx:f32,wy:f32,t:f32,roof:bool,cozy:bool)->u32 {
    if !roof && wy>=11.95 && wy<14.0 && wx>=3.5 && wx<8.0 {
        let wire=(if (3.5..=7.28).contains(&wx) {(wy-12.25).abs()} else {1.0})
            .min(if (12.25..=13.55).contains(&wy) {(wx-7.28).abs()} else {1.0})
            .min(if wx>=7.28 {(wy-13.55).abs()} else {1.0})
            .min(if wy<=12.25 {(wx-3.5).abs()} else {1.0});
        if wire<0.042 {
            return if wire<0.019 {0x956148} else {0x453031};
        }
    }
    let spent_cell=((wx-18.42).abs()<0.075 && (wy-5.22).abs()<0.14)
        || ((wx-18.49).abs()<0.045 && (wy-5.13).abs()<0.046);
    if !roof && spent_cell {
        return if wy<5.17 {0x82a59a} else {0x565956};
    }
    let world=point(wx,wy);
    let border=(wx-8.95).min(20.85-wx).min(wy-6.70).min(15.20-wy);
    let nursery_mix=if cozy { (border/0.55).clamp(0.0,1.0) } else {0.0};
    let nursery_surface=|| painted_surface(
        if roof {3} else {1},wx*0.71,wy*0.70,world,t,if roof {0.72} else {1.25});
    if nursery_mix==1.0 { return nursery_surface(); }
    let blend_nursery=|base:u32| {
        if nursery_mix==0.0 { return base; }
        let painted=nursery_surface();
        let weight=nursery_mix*nursery_mix*(3.0-2.0*nursery_mix);
        let channel=|shift:u32| {
            let from=((base>>shift)&255) as f32;
            let to=((painted>>shift)&255) as f32;
            (from+(to-from)*weight).round() as u32
        };
        rgb(channel(16),channel(8),channel(0))
    };
    blend_nursery(ancient_burrow::paving(Chapter::BURROW,wx,wy,roof))
}

#[derive(Clone,Copy)]
pub(super) struct LeverState { pub(super) thrown:bool, pub(super) open:bool }

impl LeverState {
    pub(super) fn new(opening:f32,powered:bool)->Self {
        Self {thrown:powered && opening>=0.14,open:opening>=OPEN_TIME}
    }
}

pub(super) fn control_surface(u:f32,v:f32,state:LeverState)->u32 {
    sectors::surfaces::switch(u,v,state,None)
}

pub(super) fn right_paw(frame:&mut [u32],left:i32,top:i32,tilt:f32,shot:f32,continuation:f32,factor:usize)->(i32,i32) {
    const WIDTH_ON_SCREEN:i32=139;
    const HEIGHT_ON_SCREEN:i32=139;
    const PIVOT:(f32,f32)=(69.0,116.0);
    const MUZZLE_TEXEL:(f32,f32)=(35.5,4.0);
    let stride=WIDTH*factor;
    let scale=factor as i32;
    let (sin,cos)=tilt.sin_cos();
    const CUFF_START:f32=119.0;
    let cuff_scale=(HEIGHT_ON_SCREEN as f32-CUFF_START)
        /(HEIGHT_ON_SCREEN as f32-CUFF_START+continuation);

    for y in (top-20*scale).max(0)..(top+(HEIGHT_ON_SCREEN+12+continuation.ceil() as i32)*scale).min(HUD*scale) {
        for x in (left-27*scale).max(0)..(left+(WIDTH_ON_SCREEN+32)*scale).min(stride as i32) {
            let u=(x-left) as f32/factor as f32-PIVOT.0;
            let v=(y-top) as f32/factor as f32-PIVOT.1;
            let sx=u*cos+v*sin+PIVOT.0;
            let raw_y=-u*sin+v*cos+PIVOT.1;
            // Keep the cuff anchored below the viewport even when recoil lifts the hand.
            let sy=if raw_y>CUFF_START {CUFF_START+(raw_y-CUFF_START)*cuff_scale} else {raw_y};
            if sx<0.0 || sx>=WIDTH_ON_SCREEN as f32 || sy<0.0 || sy>=HEIGHT_ON_SCREEN as f32 { continue; }
            let fx=(sx+0.5)*116.0/WIDTH_ON_SCREEN as f32-0.5;
            let fy=(sy+0.5)*116.0/HEIGHT_ON_SCREEN as f32-0.5;
            let tx=fx.floor() as i32;
            let ty=fy.floor() as i32;
            let dx=fx-tx as f32;
            let dy=fy-ty as f32;
            let at=|x:i32,y:i32|->Option<usize> {
                if (0..116).contains(&x) && (0..116).contains(&y) {
                    Some((y as usize*116+x as usize)*4)
                } else {None}
            };
            let samples=[
                (at(tx,ty),(1.0-dx)*(1.0-dy)),(at(tx+1,ty),dx*(1.0-dy)),
                (at(tx,ty+1),(1.0-dx)*dy),(at(tx+1,ty+1),dx*dy),
            ];
            let mut opacity=0.0;
            let mut channels=[0.0f32;3];
            for (p,weight) in samples {
                let Some(i)=p else {continue};
                let alpha=f32::from(sprite_alpha(RESONATOR[i+3]))/255.0*weight;
                opacity+=alpha;
                for c in 0..3 { channels[c]+=RESONATOR[i+c] as f32*alpha; }
            }
            if opacity<0.015 { continue; }
            if opacity>0.995 {
                if let Some(i)=at(fx.round() as i32,fy.round() as i32) {
                    channels=[RESONATOR[i] as f32,RESONATOR[i+1] as f32,RESONATOR[i+2] as f32];
                    opacity=1.0;
                }
            }
            let highlight=if shot<0.18 && sy<44.0 { (1.0-shot/0.18)*26.0 } else {0.0};
            channels[0]+=highlight*0.5*opacity;
            channels[1]+=highlight*opacity;
            let out=&mut frame[y as usize*stride+x as usize];
            let mix=|index:usize| {
                let background=((*out>>(index*8))&255) as f32;
                (channels[index]+background*(1.0-opacity)).clamp(0.0,255.0) as u32
            };
            *out=rgb(mix(2),mix(1),mix(0));
        }
    }
    let sx=(MUZZLE_TEXEL.0+0.5)*WIDTH_ON_SCREEN as f32/116.0-0.5-PIVOT.0;
    let sy=(MUZZLE_TEXEL.1+0.5)*HEIGHT_ON_SCREEN as f32/116.0-0.5-PIVOT.1;
    (left+((PIVOT.0+sx*cos-sy*sin)*factor as f32).round() as i32,
        top+((PIVOT.1+sx*sin+sy*cos)*factor as f32).round() as i32)
}
pub(super) fn clay_door(edge:Hit,v:f32)->u32 {
    let u=edge.along.rem_euclid(1.0);
    let jamb=!(0.11..0.89).contains(&u) || v<0.07;
    let h=v;
    let trim=u<0.18 || u>0.82 || (h*4.0).fract()<0.055;
    let seal=(u-0.5).abs()*0.8+(h-0.32).abs()<0.075;
    let knob=((u-0.72)*1.5).powi(2)+(h-0.61).powi(2)<0.003;
    let shade=((u*113.0) as i32*17+(h*125.0) as i32*29).rem_euclid(13) as u32;
    if jamb {rgb(104+shade,63+shade,46+shade)}
    else if knob || seal {0xe5a65f}
    else if trim {rgb(102+shade,56+shade,40+shade)}
    else {mine_material(3,u,h,1.10)}
}
pub(super) const RIVETER_PICKUP:&[u8;192*192*4]=include_bytes!("../assets/riveter-matching-pickup.bgra");
const RIVETER_WIDTH:usize=320;
const RIVETER_HEIGHT:usize=240;
const RIVETER_FRAME_BYTES:usize=RIVETER_WIDTH*RIVETER_HEIGHT*4;
const RIVETER_FRAME_COUNT:usize=weapon_animation::RIVETER_FRAME_COUNT;
const RIVETER_CYCLE:&[u8;RIVETER_FRAME_BYTES*RIVETER_FRAME_COUNT]=
    include_bytes!("../assets/riveter-fixed-assembly.bgra");
const RIVETER_MUZZLE:&[u8;2*RIVETER_FRAME_COUNT]=
    include_bytes!("../assets/riveter-fixed-assembly-muzzle.bin");

pub(super) fn render_riveter(frame:&mut [u32],g:&Game,factor:usize,phase:f32) {
    const VIEW_SCALE:f32=1.82;
    const VIEW_DROP:f32=162.0;
    let remaining=g.rivet_reload-(RIVETER_COOLDOWN_TIME-RIVETER_RELOAD_TIME);
    let (pose,flash,drop,recoil)=weapon_animation::riveter_view(remaining);
    let view_scale=VIEW_SCALE+0.18*recoil;
    let view_width=(RIVETER_WIDTH as f32*view_scale).round() as usize;
    let view_height=(RIVETER_HEIGHT as f32*view_scale).round() as usize;
    let sprite=&RIVETER_CYCLE[pose*RIVETER_FRAME_BYTES..(pose+1)*RIVETER_FRAME_BYTES];
    let stride=WIDTH*factor;
    let rows=HUD as usize*factor;
    let scale=factor as i32;
    let px=|value:f32| (value*scale as f32).round() as i32;
    let swap=if g.swap>SWAP_IN {(SWAP_TIME-g.swap)/SWAP_OUT} else {g.swap/SWAP_IN};
    let left=(stride/2) as i32-(view_width*factor/2) as i32
        +px(g.lean*10.0+phase.sin()*g.gait*7.0+swap*55.0);
    let top=rows as i32-(view_height*factor) as i32
        +px(VIEW_DROP+drop+46.0*recoil+swap*170.0+(phase*2.0).cos()*g.gait*4.0);
    for row in top.max(0)..(top+(view_height*factor) as i32).min(rows as i32) {
        let source_y=(row-top) as usize/factor*RIVETER_HEIGHT/view_height;
        for column in left.max(0)..(left+(view_width*factor) as i32).min(stride as i32) {
            let source_x=(column-left) as usize/factor*RIVETER_WIDTH/view_width;
            let source=(source_y*RIVETER_WIDTH+source_x)*4;
            if sprite[source+3]==0 { continue; }
            frame[row as usize*stride+column as usize]=rgb(
                u32::from(sprite[source+2]),u32::from(sprite[source+1]),u32::from(sprite[source]),
            );
        }
    }
    if flash!=0 {
        let muzzle_x=left+px(f32::from(RIVETER_MUZZLE[2*pose])*view_width as f32/RIVETER_WIDTH as f32);
        let muzzle_y=top+px(f32::from(RIVETER_MUZZLE[2*pose+1])*view_height as f32/RIVETER_HEIGHT as f32);
        let length=px(if flash==1 {24.0} else {13.0});
        let spread=px(if flash==1 {10.0} else {6.0});
        for y in 0..length {
            let half=((length-y)*spread/length).max(1);
            let tint=if y<6*scale {0xfff3be} else {0xec9e39};
            rect_on(frame,stride,rows,muzzle_x-half,muzzle_y-y,half*2+1,1,tint);
        }
    }
}

pub(super) fn render(map:&Map,g:&Game,frame:&mut [u32],show_map:bool,dark:bool) {
    render_with_settings(map,g,frame,show_map,dark,&settings::Settings::default());
}

pub(super) fn render_with_settings(map:&Map,g:&Game,frame:&mut [u32],show_map:bool,dark:bool,settings:&settings::Settings) {
    if show_map && !g.finished && g.loadout.hp>0 {
        automap::render(map,g,frame,1);
        return;
    }
    let (cy,center_wall)=scene::render(map,g,frame,dark);
    let flash=if g.hurt>0.0 {Some((0xab241e,g.hurt/0.22,0.22))}
        else {g.pickup_flash.map(|(color,left)|(color,left/0.28,0.15))};
    if let Some((color,phase,peak))=flash {
        let opacity=(phase.clamp(0.0,1.0)*peak*256.0) as u32;
        let tint=|shift:u32| ((color>>shift)&255)*opacity;
        let (r,g,b)=(tint(16),tint(8),tint(0));
        let retain=256-opacity;
        for pixel in &mut frame[..HUD as usize*WIDTH] {
            let blend=|shift:u32,tint:u32| (((*pixel>>shift)&255)*retain+tint)>>8;
            *pixel=rgb(blend(16,r),blend(8,g),blend(0,b));
        }
    }
    render_foreground(map,g,frame,dark,1,cy,center_wall,settings);
}

pub(super) fn render_foreground(map:&Map,g:&Game,frame:&mut [u32],dark:bool,factor:usize,cy:i32,center_wall:f32,settings:&settings::Settings) {
    let interact=settings::key_name(settings.key(settings::Action::Interact));
    if g.is_resting() {
        render_rest_status(frame,g,factor,&interact);
        return;
    }
    let stride=WIDTH*factor;
    let rows=HEIGHT*factor;
    let scale=factor as i32;
    let phase=g.stride*std::f32::consts::TAU/1.52;
    let cx=(WIDTH/2) as i32;
    if g.loadout.hp>0 && g.loadout.tool==Tool::Resonator {
        let (kick,flash)=weapon_animation::pistol(g.pulse);
        let shot=if flash {0.0} else {1.0};
        let lower=if g.swap>SWAP_IN {(SWAP_TIME-g.swap)/SWAP_OUT} else {g.swap/SWAP_IN};
        let lower=lower.clamp(0.0,1.0);
        let lowered=lower*lower*(3.0-2.0*lower);
        let sway=phase.sin()*g.gait*7.0+g.lean*9.0;
        let rise=(phase*2.0).cos()*g.gait*5.4;
        let left=cx-36+(sway+lowered*89.0) as i32;
        let top=HUD-131+(rise+lowered*171.0-kick) as i32;
        let tilt=lowered*0.20+g.lean*0.035;
        let (mx,my)=right_paw(frame,left*scale,top*scale,tilt,shot,(kick-rise).max(0.0)+11.0,factor);
        if flash {
            let (sin,cos)=tilt.sin_cos();
            for y in 0..11i32 {
                let half=(5-y/2).max(1);
                let offset=(y*scale) as f32;
                let center=mx+(offset*sin).round() as i32;
                let row=my-(offset*cos).round() as i32;
                rect_on(frame,stride,rows,center-half*scale,row,(half*2+1)*scale,scale,
                    if y<6 {0xdcf8ff} else {0x75c7e9});
            }
        }
    }
    if g.loadout.hp>0 && g.loadout.tool==Tool::Repeater { render_repeater(frame,g,factor,phase); }
    if g.loadout.hp>0 && g.loadout.tool==Tool::Riveter { render_riveter(frame,g,factor,phase); }
    if g.loadout.hp>0 && g.tongue>0.0 {
        let length=weapon_animation::tongue(g.tongue);
        let base=HUD;
        let stop=cy+((2.65-center_wall).max(0.0)*25.0) as i32;
        for y in (base-((base-stop) as f32*length) as i32)..base {
            let width=(2+(y-cy)/40).max(2);
            ui_rect(frame,factor,cx-width,y,width*2,1,0xed8d9d);
        }
    }
    render_status(frame,g,dark,factor,settings);
    let interact_upper=interact.to_ascii_uppercase();
    let control_hint=|hint:&str| hint.replace("SPACE",&interact_upper);
    if matches!(g.chapter,Chapter::ROOTS|Chapter::SURVEY) && !g.finished && g.loadout.hp>0 && center_wall<=1.40 {
        let edge=trace(map,g.pos,g.angle.cos(),g.angle.sin(),g.core,|_,_,_|{});
        if let Some((name,hint))=lost_survey::control_hint(g,(edge.x as usize,edge.y as usize)) {
            ui_rect(frame,factor,cx-196,cy+18,392,46,0x29233c);
            ui_center(frame,factor,cx,cy+22,name,2,0xd1c4f6);
            ui_center(frame,factor,cx,cy+43,&control_hint(hint),2,0xe2d6c3);
        }
    }
    if g.chapter==Chapter::SPILLWAY && !g.finished && g.loadout.hp>0 && center_wall<=1.40 {
        let edge=trace(map,g.pos,g.angle.cos(),g.angle.sin(),g.core,|_,_,_|{});
        if let Some((index,crossing))=spillway::CROSSINGS.iter().enumerate()
            .find(|(_,crossing)|crossing.panel==(edge.x as usize,edge.y as usize)) {
            ui_rect(frame,factor,cx-174,cy+18,348,47,0x38241e);
            ui_center(frame,factor,cx,cy+22,crossing.name,2,0xffd3a4);
            let label=if g.map_progress.spillway_gate[index]==0.0 {"SPACE TO OPEN"} else {"CROSSING RELEASED"};
            ui_center(frame,factor,cx,cy+44,&control_hint(label),2,0xe2d6c3);
        }
    }
    if let Some(lever)=g.chapter.lever().filter(|_|!g.finished && g.map_progress.door==0.0) {
        let control=trace(map,g.pos,g.angle.cos(),g.angle.sin(),g.core,|_,_,_|{});
        if control.distance<=1.40 && (control.x as usize,control.y as usize)==lever {
            ui_rect(frame,factor,cx-131,cy+18,262,24,0x38241e);
            let label=if !g.chapter.definition().exit.ready(g) {g.chapter.definition().exit.required_label} else {"SPACE TO RELEASE"};
            ui_center(frame,factor,cx,cy+22,&control_hint(label),2,0xffd3a4);
        }
    }
    if !g.finished && g.loadout.hp>0 && g.facing_exit(map) {
        let label=if g.chapter.definition().exit.ready(g) {"SPACE TO OPEN"} else {g.chapter.definition().exit.required_label};
        ui_rect(frame,factor,cx-131,cy+18,262,24,0x38241e);
        ui_center(frame,factor,cx,cy+22,&control_hint(label),2,0xffd3a4);
    }
    if !g.finished && g.loadout.hp>0 && center_wall<=2.2 {
        let (dx,dy)=(g.angle.cos(),g.angle.sin());
        let edge=trace(map,g.pos,dx,dy,g.core,|_,_,_|{});
        let material=tile(map,edge.x,edge.y);
        let plan=sectors::plan(g.chapter);
        if let Some((name,description))=ancient_burrow::relief_on_face(g.chapter,edge,dx,dy)
            .and_then(|(tag, _)| ancient_burrow::inscription(tag)) {
            let width=(description.len().max(name.len()) as i32*12+30).max(240);
            ui_rect(frame,factor,cx-width/2,HUD-115,width,44,0x272326);
            ui_center(frame,factor,cx,HUD-109,name,2,0xecc88d);
            ui_center(frame,factor,cx,HUD-90,description,2,0xe0ded2);
        } else if center_wall<=1.40 && plan.exit.faces_panel(edge,dx,dy) {
            ui_rect(frame,factor,cx-142,HUD-105,284,26,0x38241e);
            let hint=if g.can_depart() {"SPACE TO EXIT"} else {"EXIT LOCKED"};
            ui_center(frame,factor,cx,HUD-99,&control_hint(hint),2,0xfac8b5);
        } else if let Some(index)=sectors::panel_index(material)
            .filter(|&index|center_wall<=1.40 && plan.links[index].faces_panel(edge,dx,dy)) {
            let hint=match sectors::gate_state(g.map_progress.sector_gates,index) {
                sectors::GateState::Locked=>format!("Open gate {} first",sectors::IDENTIFIERS[index-1]),
                sectors::GateState::Ready=>format!("{interact} - Open gate"),
                sectors::GateState::Opening=>"Gate opening".to_owned(),
                sectors::GateState::Open=>"Gate open".to_owned(),
            };
            render_gate_hint(frame,factor,index,plan.links[index].destination,&hint);
        } else if let Some(index)=sectors::gate_index(material) {
            let hint=if sectors::gate_state(g.map_progress.sector_gates,index)==sectors::GateState::Opening {"Gate opening"}
                else {"Find the matching lever"};
            render_gate_hint(frame,factor,index,plan.links[index].destination,hint);
        } else if g.chapter==Chapter::ROOTS && roots::SHORTCUT_GATES.contains(&(edge.x as usize,edge.y as usize)) {
            let hint=if g.core {"Opening"} else {"Root Seed Required"};
            ui_rect(frame,factor,28,HUD-117,250,44,0x272326);
            ui_label(frame,factor,40,HUD-111,"Seed Shortcut",2,0xb2d9be);
            ui_label(frame,factor,40,HUD-92,hint,2,0xe2d6c3);
        }
    }
    if let Some((index,_))=g.map_progress.sector_notice.filter(|(_,until)|g.time<*until && !g.finished && g.loadout.hp>0) {
        let destination=sectors::plan(g.chapter).links[index].destination;
        let motion=if g.map_progress.sector_gates[index]>=OPEN_TIME {"open"} else {"opening"};
        let notice=format!("Gate {} {motion}",sectors::IDENTIFIERS[index]);
        ui_rect(frame,factor,20,50,(destination.len().max(notice.len()) as i32*12+24).max(194),43,0x272326);
        ui_label(frame,factor,32,55,destination,2,sectors::COLORS[index+1]);
        ui_label(frame,factor,32,74,&notice,2,0xe2d6c3);
    }
    if let Some(cue)=g.chapter.radio(g) {
        // Keep the subtitle below discovery notices and above the aiming area.
        let top=108;
        ui_rect(frame,factor,cx-336,top,672,49,0x211c23);
        ui_center(frame,factor,cx,top+5,cue.speaker,2,0xecc88d);
        ui_center(frame,factor,cx,top+25,cue.message,2,0xe0ded2);
    }
    if let Some((name,_))=g.map_progress.secret_notice.filter(|(_,until)|g.time<*until) {
        ui_rect(frame,factor,cx-151,52,302,47,0x38241e);
        ui_center(frame,factor,cx,59,"SECRET FOUND",2,0xffd3a4);
        ui_center(frame,factor,cx,78,name,2,0xe2d6c3);
    }
    if g.facing_hearth_chair(map) {
        ui_rect(frame,factor,cx-93,HUD-193,186,26,0x38241e);
        ui_center(frame,factor,cx,HUD-187,&format!("{interact} - Sit"),2,0xffd3a4);
    }
    if g.map_progress.survey_exit_prompt && g.loadout.hp>0 {
        ui_rect(frame,factor,cx-255,cy-77,510,154,0x563f52);
        ui_rect(frame,factor,cx-252,cy-74,504,148,0x211c29);
        ui_center(frame,factor,cx,cy-58,"SECRET EXIT",3,0xe2c0fa);
        ui_center(frame,factor,cx,cy-19,"Descend into Elara's Lost Survey?",2,0xf4ddc4);
        ui_center(frame,factor,cx,cy+6,"This ends Whispering Roots.",2,0xd7beb0);
        ui_center(frame,factor,cx,cy+44,&format!("{interact} - Descend"),2,0xe9c5a5);
    } else if g.finished {
        render_results(frame,g,factor);
    } else if g.loadout.hp==0 && g.death_age>=0.68 {
        ui_rect(frame,factor,cx-177,cy-50,354,100,0x18131a);
        ui_label(frame,factor,cx-90,cy-27,"THE COLONY WINS",2,0xf7ba7b);
        ui_label(frame,factor,cx-72,cy+10,"R TO RESTART",2,0xf3ddc1);
    }

}

fn render_gate_hint(frame:&mut [u32],factor:usize,index:usize,destination:&str,hint:&str) {
    let title=format!("{}  {destination}",sectors::IDENTIFIERS[index]);
    let width=(title.len().max(hint.len()) as i32*12+24).max(218);
    ui_rect(frame,factor,28,HUD-117,width,44,0x272326);
    ui_label(frame,factor,40,HUD-111,&title,2,sectors::COLORS[index+1]);
    ui_label(frame,factor,40,HUD-92,hint,2,0xe2d6c3);
}

fn render_repeater(frame:&mut [u32],g:&Game,factor:usize,phase:f32) {
    const SPRITE:&[u8;400*260*4]=include_bytes!("../assets/repeater-view.bgra");
    let scale=factor as i32;
    let stride=WIDTH*factor;
    let bottom=HUD as i32*scale;
    let recoil=((g.repeat_cd-0.09)/0.07).clamp(0.0,1.0);
    let swap=if g.swap>SWAP_IN {(SWAP_TIME-g.swap)/SWAP_OUT} else {g.swap/SWAP_IN};
    let left=stride as i32/2-266*scale+((g.lean*10.0+phase.sin()*g.gait*7.0)*scale as f32) as i32;
    let top=bottom-246*scale+((swap*175.0-recoil*5.0)*scale as f32) as i32;
    if g.repeat_cd>=0.119 {
        const FLASH:&[u8;48*32*4]=include_bytes!("../assets/repeater-flash.bgra");
        let flash_x=left+(266-24)*scale;
        let flash_y=top+(113-16)*scale;
        for y in flash_y.max(0)..(flash_y+32*scale).min(bottom) {
            for x in flash_x.max(0)..(flash_x+48*scale).min(stride as i32) {
                let i=(((y-flash_y)/scale) as usize*48+((x-flash_x)/scale) as usize)*4;
                if FLASH[i+3]>=150 {
                    frame[y as usize*stride+x as usize]=rgb(FLASH[i+2] as u32,FLASH[i+1] as u32,FLASH[i] as u32);
                }
            }
        }
    }
    for y in top.max(0)..bottom.min(top+260*scale) {
        for x in left.max(0)..(stride as i32).min(left+400*scale) {
            let i=(((y-top)/scale) as usize*400+((x-left)/scale) as usize)*4;
            if SPRITE[i+3]>=150 {
                let glow=(recoil*27.0) as u32;
                frame[y as usize*stride+x as usize]=rgb(
                    (SPRITE[i+2] as u32+glow).min(255),
                    (SPRITE[i+1] as u32+glow/2).min(255),
                    SPRITE[i] as u32);
            }
        }
    }
}
