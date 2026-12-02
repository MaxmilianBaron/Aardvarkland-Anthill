use super::*;

pub(super) const HUD: i32 = 506;
pub(super) const STATUS_Y:i32=506;
pub(super) const PORTRAIT_W:usize=424;
pub(super) const PORTRAIT_H:usize=308;
pub(super) const PORTRAIT:&[u8;PORTRAIT_W*PORTRAIT_H*4]=include_bytes!("../assets/hud-aardvark-neck-hd.bgra");
pub(super) fn rect_on(frame:&mut [u32],stride:usize,rows:usize,x:i32,y:i32,w:i32,h:i32,color:u32) {
    let start=x.max(0).min(stride as i32) as usize;
    let end=(x+w).max(0).min(stride as i32) as usize;
    if start>=end { return; }
    for row in y.max(0)..(y+h).min(rows as i32) {
        frame[row as usize*stride+start..row as usize*stride+end].fill(color);
    }
}
pub(super) fn rgb(r:u32,g:u32,b:u32)->u32 { r<<16|g<<8|b }

pub(super) fn draw_label_at(frame:&mut [u32],stride:usize,rows:usize,x:i32,y:i32,label:&str,scale:i32,color:u32) {
    let width=6*scale;
    let height=8*scale;
    for (offset,code) in label.bytes().enumerate() {
        if !(33..=126).contains(&code) { continue; }
        let glyph=(code as usize-32)*STATUS_GLYPH_W*STATUS_GLYPH_H;
        for row in 0..height {
            let py=y+row;
            if !(0..rows as i32).contains(&py) { continue; }
            for col in 0..width {
                let px=x+offset as i32*width+col;
                if !(0..stride as i32).contains(&px) { continue; }
                let sx=(col*STATUS_GLYPH_W as i32/width) as usize;
                let sy=(row*STATUS_GLYPH_H as i32/height) as usize;
                let opacity=u32::from(STATUS_FONT[glyph+sy*STATUS_GLYPH_W+sx]);
                if opacity==0 { continue; }
                let pixel=&mut frame[py as usize*stride+px as usize];
                let mix=|shift:u32| (((color>>shift)&255)*opacity+((*pixel>>shift)&255)*(255-opacity)+127)/255;
                *pixel=rgb(mix(16),mix(8),mix(0));
            }
        }
    }
}
pub(super) const STATUS_GLYPH_W:usize=6;
pub(super) const STATUS_GLYPH_H:usize=8;
static STATUS_FONT:&[u8;95*STATUS_GLYPH_W*STATUS_GLYPH_H]=&aardvark_mono::atlas();

pub(super) struct StatusSurface<'a> {
    frame:&'a mut [u32],
    factor:usize,
}
impl StatusSurface<'_> {
    fn x(&self,x:i32)->usize { x as usize*WIDTH*self.factor/1056 }
    fn y(&self,y:i32)->usize { HUD as usize*self.factor+(y-STATUS_Y) as usize*(HEIGHT-HUD as usize)*self.factor/88 }
    fn width(&self)->usize { WIDTH*self.factor }

    fn rect(&mut self,x:i32,y:i32,w:i32,h:i32,color:u32) {
        let start=self.x(x);
        let end=self.x(x+w);
        let stride=self.width();
        for row in self.y(y)..self.y(y+h) {
            self.frame[row*stride+start..row*stride+end].fill(color);
        }
    }

    fn label(&mut self,x:i32,y:i32,text:&str,scale:i32,color:u32) {
        let stride=self.width();
        let top=self.y(y);
        let height=self.y(y+8*scale)-top;
        for (i,code) in text.bytes().enumerate() {
            if !(33..=126).contains(&code) { continue; }
            let cell=x+i as i32*6*scale;
            let left=self.x(cell);
            let width=self.x(cell+6*scale)-left;
            let glyph=(code as usize-32)*STATUS_GLYPH_W*STATUS_GLYPH_H;
            for dy in 0..height {
                let source=glyph+(dy*STATUS_GLYPH_H/height)*STATUS_GLYPH_W;
                for dx in 0..width {
                    let alpha=u32::from(STATUS_FONT[source+dx*STATUS_GLYPH_W/width]);
                    let pixel=&mut self.frame[(top+dy)*stride+left+dx];
                    let mix=|shift:u32| (((color>>shift)&255)*alpha+((*pixel>>shift)&255)*(255-alpha)+127)/255;
                    *pixel=rgb(mix(16),mix(8),mix(0));
                }
            }
        }
    }

    fn center(&mut self,center:i32,y:i32,text:&str,scale:i32,color:u32) {
        let x=center-((text.len() as i32*6-1)*scale)/2;
        self.label(x+1,y+2,text,scale,0x201a1b);
        self.label(x,y,text,scale,color);
    }

    fn portrait(&mut self,g:&Game) {
        let dead=g.hp==0;
        let hurt=(g.hurt/0.22).clamp(0.0,1.0);
        let stage=match g.hp {76.. =>0,51..=75=>1,26..=50=>2,1..=25=>3,0=>4};
        self.rect(468,STATUS_Y,120,88,0x261815);
        self.rect(469,STATUS_Y+1,118,86,if dead || hurt>0.0 {0xa34b46} else {0x9a6346});
        self.rect(470,STATUS_Y+2,116,84,if dead {0x21151d} else {0x342322});
        let stride=self.width();
        let left=self.x(470);
        let top=self.y(STATUS_Y+2);
        let width=self.x(586)-left;
        let height=self.y(STATUS_Y+86)-top;
        let angle=if dead {-0.18} else {0.075*hurt*g.hurt_side};
        let (sin,cos)=angle.sin_cos();
        let shift_x=12.0*g.hurt_side*hurt;
        let shift_y=if dead {31.0} else {8.0*hurt};
        for dy in 0..height {
            for dx in 0..width {
                let x=dx as f32*PORTRAIT_W as f32/width as f32;
                let y=dy as f32*PORTRAIT_H as f32/height as f32;
                let x=x-212.0-shift_x;
                let y=y-154.0-shift_y;
                let sx=212.0+cos*x+sin*y;
                let mut sy=154.0-sin*x+cos*y;
                let centered=((sx-229.0).abs()/32.0).clamp(0.0,1.0);
                if (sy-170.0).abs()<27.0 {
                    let squeeze=if dead {2.9} else {hurt*1.35+stage as f32*0.10};
                    sy+=(sy-170.0)*squeeze*(1.0-centered)*(1.0-(sy-170.0).abs()/27.0);
                }
                if !(0.0..PORTRAIT_W as f32).contains(&sx) || !(0.0..PORTRAIT_H as f32).contains(&sy) { continue; }
                if dead && sx<40.5 && sy>239.0 { continue; }
                let source=(sy as usize*PORTRAIT_W+sx as usize)*4;
                let alpha=u32::from(PORTRAIT[source+3]);
                if alpha==0 { continue; }
                let pixel=&mut self.frame[(top+dy)*stride+left+dx];
                let tint=1.0-hurt*0.23;
                let mut fur=[
                    f32::from(PORTRAIT[source+2]),
                    f32::from(PORTRAIT[source+1])*tint,
                    f32::from(PORTRAIT[source])*tint,
                ];
                let bruise=(1.0-((sx-230.0)/29.0).powi(2)-((sy-175.0)/19.0).powi(2)).max(0.0);
                let graze=((sx-277.0)*0.63+sy-195.0).abs()<2.3 && (257.0..294.0).contains(&sx);
                let blood=((sx-200.0-(sy-217.0)*0.21).abs()<3.2 && (189.0..244.0).contains(&sy))
                    || ((sx-124.0+(sy-241.0)*0.30).abs()<5.0 && (230.0..255.0).contains(&sy));
                let closed=dead && (213.0..244.0).contains(&sx) && (sy-172.0-(sx-229.0)*0.12).abs()<2.4;
                if stage>=2 {
                    let strength=bruise*0.64;
                    for (channel,color) in fur.iter_mut().zip([58.0,28.0,48.0]) { *channel+= (color-*channel)*strength; }
                }
                if (stage>=1 && graze) || (stage>=3 && blood) { fur=[108.0,31.0,30.0]; }
                if dead {
                    let gray=(fur[0]+fur[1]+fur[2])/3.0;
                    fur=[fur[0]*0.52+gray*0.23,fur[1]*0.53+gray*0.23,fur[2]*0.59+gray*0.23];
                    if closed {fur=[39.0,20.0,27.0];}
                }
                let blend=|channel:usize,shift:u32| {
                    let base=(*pixel>>shift)&255;
                    (fur[channel] as u32*alpha+base*(255-alpha)+127)/255
                };
                *pixel=rgb(blend(0,16),blend(1,8),blend(2,0));
            }
        }
        if !dead {
            // The ember is part of the portrait bitmap. Project that same point into the HUD.
            let (x,y)=(26.0-212.0,252.0-154.0);
            let tip_x=(212.0+cos*x-sin*y+shift_x)*width as f32/PORTRAIT_W as f32;
            let tip_y=(154.0+sin*x+cos*y+shift_y)*height as f32/PORTRAIT_H as f32;
            self.cigar_smoke(left,top,width,height,tip_x,tip_y,g.time);
        }
    }

    fn cigar_smoke(&mut self,left:usize,top:usize,width:usize,height:usize,
                   tip_x:f32,tip_y:f32,time:f32) {
        let scale=self.factor as f32;
        let stride=self.width();
        for offset in [0.0,0.5] {
            let age=(time*0.68+0.22+offset).fract();
            let x=tip_x+scale*(-age*5.0-(age*4.6).sin()*1.3);
            let y=tip_y-scale*(1.0+age*15.0);
            let radius=scale*(0.8+age*1.65);
            let opacity=0.34*(1.0-age)*(age*7.0).min(1.0);
            for row in ((y-radius).floor() as i32).max(0)..((y+radius).ceil() as i32).min(height as i32) {
                for col in ((x-radius).floor() as i32).max(0)..((x+radius).ceil() as i32).min(width as i32) {
                    let distance=((col as f32+0.5-x)/radius).powi(2)
                        +((row as f32+0.5-y)/radius).powi(2);
                    let alpha=opacity*(1.0-distance).max(0.0);
                    let pixel=&mut self.frame[(top+row as usize)*stride+left+col as usize];
                    let mix=|shift:u32,gray:f32| {
                        let base=((*pixel>>shift)&255) as f32;
                        (base+(gray-base)*alpha).round() as u32
                    };
                    *pixel=rgb(mix(16,190.0),mix(8,181.0),mix(0,177.0));
                }
            }
        }
    }

    fn falling_cigar(&mut self,age:f32) {
        if age>=0.43 { return; }
        let x=479.0-age*13.0;
        let y=STATUS_Y as f32+68.0+89.0*age*age+age*12.0;
        let angle= -0.75+age*5.7;
        let (sin,cos)=angle.sin_cos();
        for n in 0..7 {
            let t=n as f32-2.0;
            let row=(y+sin*t) as i32;
            if row>=STATUS_Y+86 { continue; }
            self.rect((x+cos*t) as i32,row,2,2,match n {
                0=>0xd17348,1=>0x867169,2=>0x59423c,_=>0x806454,
            });
        }
    }

    fn plate(&mut self,x:i32,w:i32,dark:bool) {
        let stride=self.width();
        let left=self.x(x);
        let width=self.x(x+w)-left;
        let top=self.y(STATUS_Y);
        let height=self.y(STATUS_Y+88)-top;
        let factor=self.factor as i32;
        for y in 0..height as i32 {
            for column in 0..width as i32 {
                let px=left+column as usize;
                let hash=(px as u32).wrapping_mul(0x9e3779b1) ^ (y as u32).wrapping_mul(0x85ebca77);
                let grit=((hash^(hash>>15))&7) as i32-3;
                let strata=((px as f32/factor as f32*0.069).sin()*1.7+
                    ((y as f32*0.23+px as f32*0.037)/factor as f32).sin()*2.2) as i32;
                let edge=column.min(width as i32-1-column).min(y).min(height as i32-1-y)/factor;
                let bevel=match edge {
                    0=>-26,
                    1=>if y<4*factor || column<4*factor {18} else {-14},
                    2..=3=>7,
                    4=>-12,
                    _=>0,
                };
                let separator=if y==60*factor && column>=8*factor && column<width as i32-8*factor {-9} else {0};
                let pores=if hash%71==0 {-6} else {0};
                let variation=grit+strata+bevel+separator+pores+(height as i32/2-y)/(10*factor);
                let channel=|base:i32| (base+variation).max(0) as u32;
                self.frame[(top+y as usize)*stride+px]=
                    if dark {rgb(channel(73),channel(41),channel(29))} else {rgb(channel(95),channel(55),channel(39))};
            }
        }
    }
}

pub(super) fn hud_center_at(frame:&mut [u32],stride:usize,rows:usize,center:i32,y:i32,text:&str,scale:i32,color:u32) {
    let x=center-((text.len() as i32*6-1)*scale)/2;
    let factor=(stride/WIDTH) as i32;
    draw_label_at(frame,stride,rows,x+factor,y+2*factor,text,scale,0x201a1b);
    draw_label_at(frame,stride,rows,x,y,text,scale,color);
}

pub(super) fn render_status(frame:&mut [u32],g:&Game,dark:bool,factor:usize) {
    static PLATES:[std::sync::OnceLock<Vec<u32>>;4]=[const { std::sync::OnceLock::new() };4];
    let start=HUD as usize*WIDTH*factor*factor;
    let base=PLATES[usize::from(factor==3)*2+usize::from(dark)].get_or_init(|| {
        let mut pixels=vec![0;WIDTH*HEIGHT*factor*factor];
        let mut surface=StatusSurface { frame:&mut pixels, factor };
        for (x,w) in [(0,146),(146,159),(305,163),(468,120),(588,153),(741,165),(906,150)] {
            surface.plate(x,w,dark);
        }
        pixels.split_off(start)
    });
    frame[start..].copy_from_slice(base);
    let mut surface=StatusSurface { frame, factor };
    let count=if g.tool==Tool::Riveter {g.rivets} else {g.ammo}.to_string();
    let hp=format!("{}%",g.hp);
    surface.center(73,STATUS_Y+12,&count,6,0xffde69);
    surface.center(225,STATUS_Y+12,&hp,6,if g.hp<=25 {0x8dd16b} else {0xa8f28c});
    surface.center(73,STATUS_Y+65,if g.tool==Tool::Riveter {"Rivets"} else {"Cells"},2,0xe2d6c3);
    surface.center(225,STATUS_Y+65,"Health",2,0xe2d6c3);

    for (x,id,selected,unlocked) in [
        (if !g.chapter.definition().burrow_mechanisms {323} else {341},"1",g.tool==Tool::Tongue,true),
        (if !g.chapter.definition().burrow_mechanisms {368} else {397},"2",g.tool==Tool::Resonator,g.owned),
        (413,"3",g.tool==Tool::Riveter,g.riveter),
    ] {
        if id=="3" && g.chapter.definition().burrow_mechanisms { continue; }
        surface.rect(x,STATUS_Y+16,36,37,0x35211d);
        surface.rect(x+2,STATUS_Y+18,32,33,if selected {0xa16242} else {0x65402f});
        surface.center(x+18,STATUS_Y+24,id,3,if selected {0xffdf8b} else if unlocked {0xdad1c0} else {0x8c827b});
    }
    surface.center(386,STATUS_Y+65,"Gear",2,0xe2d6c3);

    surface.portrait(g);
    if g.hp==0 { surface.falling_cigar(g.death_age); }

    let active=match g.tool {Tool::Tongue=>"TONGUE",Tool::Resonator=>"RESONATOR",Tool::Riveter=>"RIVETER"};
    surface.center(823,STATUS_Y+36,active,2,0xffd797);
    surface.center(981,STATUS_Y+19,g.chapter.definition().exit.status,2,0xe6d6c4);
    let state=if !g.chapter.definition().burrow_mechanisms {if g.door_open() {"OPEN"} else {"SEALED"}} else if g.core {"SECURED"} else {"MISSING"};
    let signal=if g.core || (!g.chapter.definition().burrow_mechanisms && g.door_open()) {0x90dcb2} else {0xffc478};
    surface.rect(928,STATUS_Y+48,8,8,signal);
    surface.label(942,STATUS_Y+44,state,2,signal);
    let armor=format!("{}%",g.armor);
    surface.center(664,STATUS_Y+12,&armor,5,0x83bbff);
    surface.center(664,STATUS_Y+65,"Armor",2,0xe2d6c3);

}
pub(super) fn ui_rect(frame:&mut [u32],factor:usize,x:i32,y:i32,w:i32,h:i32,color:u32) {
    let scale=factor as i32;
    rect_on(frame,WIDTH*factor,HEIGHT*factor,x*scale,y*scale,w*scale,h*scale,color);
}
pub(super) fn ui_label(frame:&mut [u32],factor:usize,x:i32,y:i32,text:&str,scale:i32,color:u32) {
    let unit=factor as i32;
    draw_label_at(frame,WIDTH*factor,HEIGHT*factor,x*unit,y*unit,text,scale*unit,color);
}
pub(super) fn ui_center(frame:&mut [u32],factor:usize,x:i32,y:i32,text:&str,scale:i32,color:u32) {
    let unit=factor as i32;
    hud_center_at(frame,WIDTH*factor,HEIGHT*factor,x*unit,y*unit,text,scale*unit,color);
}

pub(super) fn render_results(frame:&mut [u32],g:&Game,factor:usize) {
    for pixel in frame.iter_mut().take(HUD as usize*WIDTH*factor*factor) {
        *pixel=(*pixel & 0x00fcfcfc)>>2;
    }
    let cx=WIDTH as i32/2;
    let cy=HUD/2;
    let x=cx-231;
    let top=cy-165;
    ui_rect(frame,factor,x,top,462,330,0x603c2b);
    ui_rect(frame,factor,x+3,top+3,456,324,0x251a19);
    ui_center(frame,factor,cx,top+26,g.chapter.title(),4,0xffca87);
    let status=if g.complete_clear() {"100% CLEAR"}
        else {g.chapter.definition().exit.results};
    ui_center(frame,factor,cx,top+68,status,3,0x9fe0bb);
    let progress=(g.results_age/0.85).clamp(0.0,1.0);
    let counted=|n:usize| (n as f32*progress).floor() as usize;
    for (i,(caption,found,total)) in [
        ("KILLS",g.kills(),g.chapter.foes()),("ITEMS",g.items(),g.chapter.item_total()),
        ("SECRET",g.secrets(),g.chapter.definition().secret_total),
    ].into_iter().enumerate() {
        if total==0 {continue;}
        let y=top+108+i as i32*36;
        let found=counted(found);
        ui_rect(frame,factor,x+30,y-4,402,30,0x382722);
        ui_label(frame,factor,x+49,y,caption,3,0xf1cfa9);
        ui_center(frame,factor,cx+20,y,&format!("{found} / {total}"),3,0xfbc58e);
        ui_center(frame,factor,cx+131,y,&format!("{}%",found*100/total),3,0xfbc58e);
    }
    for (i,(label,seconds)) in [
        ("TIME",g.time as u32),("PAR",g.chapter.par()),("TOTAL",(g.episode_time+g.time) as u32),
    ].into_iter().enumerate() {
        let middle=x+97+i as i32*134;
        let elapsed=counted(seconds as usize);
        ui_center(frame,factor,middle,top+222,label,2,0xdfbb98);
        ui_center(frame,factor,middle,top+242,&format!("{:02}:{:02}",elapsed/60,elapsed%60),3,0xffd5a5);
    }
    let footer=if g.chapter.next().is_some() {"ENTER  CONTINUE    ESC  PAUSE"} else {"ENTER  MAP MENU    ESC  PAUSE"};
    ui_center(frame,factor,cx,top+294,footer,2,0xc3a88d);

}
