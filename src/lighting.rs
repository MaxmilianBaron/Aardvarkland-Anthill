use super::*;
use std::sync::OnceLock;

#[derive(Clone,Copy,Default)]
pub(super) struct Light {
    lamp: [u8;3],
    fire: u8,
    torch: u8,
    phase: u8,
}

impl Light {
    pub fn torchlight(mut self,time:f32)->Self {
        if self.torch==0 { return self; }
        let variation=torches::flicker(time,self.phase);
        let warm=f32::from(self.torch)*variation;
        self.lamp=std::array::from_fn(|i| {
            (f32::from(self.lamp[i])*(0.45+0.40*variation)+warm*[0.49,0.28,0.12][i]) as u8
        });
        self
    }

    pub fn shade(self,color:u32,fire_level:u32)->u32 {
        if self.lamp==[0;3] && self.fire==0 { return color; }
        let heat=u32::from(self.fire)*fire_level/255;
        let channel=|shift:u32,lift:u8,glow:u32| (((color>>shift)&255)+u32::from(lift)+glow).min(255);
        rgb(channel(16,self.lamp[0],heat),channel(8,self.lamp[1],heat*43/100),channel(0,self.lamp[2],heat/18))
    }
}

pub(super) fn field(chapter:Chapter)->&'static [Light] {
    static FIELDS:[OnceLock<Box<[Light]>>;Chapter::COUNT]=[const { OnceLock::new() };Chapter::COUNT];
    FIELDS[chapter.index()].get_or_init(|| bake(chapter))
}

pub(super) fn at(field:&[Light],x:i32,y:i32)->Light {
    if (0..W as i32).contains(&x) && (0..H as i32).contains(&y) {
        field[y as usize*W+x as usize]
    } else { Light::default() }
}

pub(super) fn fire_level(time:f32)->u32 {
    (185.0+(time*7.7).sin()*36.0+(time*13.9+0.9).sin()*19.0) as u32
}

fn bake(chapter:Chapter)->Box<[Light]> {
    let map=chapter.layout();
    let (columns,rows)=chapter.extent();
    let lamp=match chapter {
        Chapter::BURROW => [69,39,19],
        Chapter::FOUNDRY => [64,45,26],
        Chapter::ROOTS => [30,56,30],
        Chapter::RELAY => [23,45,65],
        Chapter::VAULT => [34,52,61],
        Chapter::SPILLWAY => [52,46,26],
        Chapter::SURVEY => [54,32,63],
    };
    let mut field=vec![Light::default();W*H];
    let mut emit=|x:i32,y:i32,dx:i32,dy:i32,fire:bool| {
        let radius=if fire {8} else {5};
        let (sx,sy)=(x+dx,y+dy);
        if solid(&map,sx,sy,true) { return; }
        let origin=point(sx as f32+0.5-dx as f32*0.39,sy as f32+0.5-dy as f32*0.39);
        for py in (sy-radius).max(0)..=(sy+radius).min(rows as i32-1) {
            for px in (sx-radius).max(0)..=(sx+radius).min(columns as i32-1) {
                if solid(&map,px,py,true) {continue;}
                let target=point(px as f32+0.5,py as f32+0.5);
                let weight=1.0-super::distance(origin,target)/radius as f32;
                if weight<=0.0 || !visible(&map,origin,target,true) {continue;}
                let falloff=weight*weight;
                let cell=&mut field[py as usize*W+px as usize];
                if fire {
                    cell.fire=cell.fire.max((105.0*falloff) as u8);
                } else {
                    let emitted=(75.0*falloff) as u8;
                    if emitted>cell.torch {
                        cell.torch=emitted;
                        cell.phase=torches::phase(x,y);
                    }
                    for (channel,strength) in cell.lamp.iter_mut().zip(lamp) {
                        *channel=(*channel).max((strength as f32*falloff) as u8);
                    }
                }
            }
        }
    };
    for mount in torches::mounts(chapter) {
        emit(mount.tile.0,mount.tile.1,mount.facing.0,mount.facing.1,false);
    }
    for y in 1..rows-1 {
        for x in 1..columns-1 {
            if map[y][x]==b'X' {
                for (dx,dy) in [(0,-1),(-1,0),(0,1),(1,0)] {
                    emit(x as i32,y as i32,dx,dy,true);
                }
            }
        }
    }
    field.into_boxed_slice()
}
