use super::{H,W,Point};
use std::ops::{Deref,DerefMut};

pub(super) type Tiles=[[u8;W];H];
type Heights=[[f32;W];H];

pub(super) struct Geometry {
    floor:Heights,
    ceiling:Heights,
}

impl Geometry {
    pub const fn flat()->Self { Self{floor:[[0.0;W];H],ceiling:[[1.12;W];H]} }
    pub fn floor(&self,point:Point)->f32 {
        height_at(&self.floor,point.x.floor() as i32,point.y.floor() as i32).unwrap_or(0.0)
    }

    pub const fn floor_region(mut self,(x0,y0,x1,y1):(usize,usize,usize,usize),height:f32)->Self {
        let mut y=y0;
        while y<=y1 {
            let mut x=x0;
            while x<=x1 {
                self.floor[y][x]=height;
                self.ceiling[y][x]=height+1.12;
                x+=1;
            }
            y+=1;
        }
        self
    }

    pub const fn ceiling_region(mut self,(x0,y0,x1,y1):(usize,usize,usize,usize),height:f32)->Self {
        let mut y=y0;
        while y<=y1 {
            let mut x=x0;
            while x<=x1 {
                self.ceiling[y][x]=height;
                x+=1;
            }
            y+=1;
        }
        self
    }
}

#[derive(Clone,Copy)]
pub(super) struct Map {
    tiles:Tiles,
    geometry:&'static Geometry,
}

impl Map {
    pub const fn new(tiles:Tiles,geometry:&'static Geometry)->Self {Self{tiles,geometry}}
    pub fn floor_at(&self,x:i32,y:i32)->f32 {height_at(&self.geometry.floor,x,y).unwrap_or(0.0)}
    pub fn ceiling_at(&self,x:i32,y:i32)->f32 {height_at(&self.geometry.ceiling,x,y).unwrap_or(1.12)}
    pub fn floor(&self,point:Point)->f32 {self.geometry.floor(point)}
    pub fn legal_step(&self,from:Point,to:Point)->bool {(self.floor(from)-self.floor(to)).abs()<=0.235}
}

fn height_at(heights:&Heights,x:i32,y:i32)->Option<f32> {
    heights.get(y as usize).and_then(|row| row.get(x as usize)).copied()
}

impl Deref for Map {
    type Target=Tiles;
    fn deref(&self)->&Tiles {&self.tiles}
}

impl DerefMut for Map {
    fn deref_mut(&mut self)->&mut Tiles {&mut self.tiles}
}
