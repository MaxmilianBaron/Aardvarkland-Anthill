use std::collections::VecDeque;
use std::ops::{Deref,DerefMut};

pub(super) const W: usize = 256;
pub(super) const H: usize = 182;

fn tile_index(x:i32,y:i32)->Option<usize> {
    if (0..W as i32).contains(&x) && (0..H as i32).contains(&y) {
        Some(y as usize*W+x as usize)
    } else { None }
}

#[derive(Clone,Copy)]
pub(super) struct TileSet {
    bits: [u64;(W*H).div_ceil(64)],
}

impl TileSet {
    pub const fn empty()->Self { Self { bits:[0;(W*H).div_ceil(64)] } }

    pub fn insert(&mut self,x:i32,y:i32)->bool {
        let Some(index)=tile_index(x,y) else { return false; };
        let word=&mut self.bits[index/64];
        let mask=1u64<<(index%64);
        let new=*word&mask==0;
        *word|=mask;
        new
    }

    pub fn contains(&self,x:i32,y:i32)->bool {
        tile_index(x,y).is_some_and(|index|self.bits[index/64]&(1u64<<(index%64))!=0)
    }
}

#[derive(Clone,Copy,Debug,PartialEq)]
pub(super) struct Point { pub x: f32, pub y: f32 }
pub(super) const fn point(x:f32,y:f32)->Point { Point{x,y} }

pub(super) type Tiles=[[u8;W];H];
type Heights=[[f32;W];H];

pub(super) fn load_tiles(name: &str, source: &str, (width, height): (usize, usize), fill: u8) -> Tiles {
    let mut tiles = [[fill; W]; H];
    let mut lines = source.lines();
    for (index, row) in tiles[..height].iter_mut().enumerate() {
        let line = lines.next().unwrap_or_else(|| {
            panic!("{name}: expected {height} tile rows, found {index}")
        });
        assert_eq!(line.len(), width, "{name}: wrong width for tile row {}", index + 1);
        assert!(line.bytes().all(|tile| tile.is_ascii_graphic()), "{name}: invalid tile on row {}", index + 1);
        row[..width].copy_from_slice(line.as_bytes());
    }
    assert!(lines.next().is_none(), "{name}: expected {height} tile rows, found extra rows");
    tiles
}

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

    pub fn boxed_flat() -> Box<Self> {
        static FLAT: Geometry = Geometry::flat();
        let mut geometry = Box::<Self>::new_uninit();
        // Copy both initialized height layers directly into the distinct heap allocation.
        unsafe {
            geometry.as_mut_ptr().copy_from_nonoverlapping(&FLAT, 1);
            geometry.assume_init()
        }
    }

    pub fn set_floor(&mut self, (left, top, right, bottom): (usize,usize,usize,usize), height: f32) {
        for row in &mut self.floor[top..=bottom] { row[left..=right].fill(height); }
    }

    pub fn set_ceiling(&mut self, (left, top, right, bottom): (usize,usize,usize,usize), height: f32) {
        for row in &mut self.ceiling[top..=bottom] { row[left..=right].fill(height); }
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
    moving_floor:Option<((i32,i32,i32),f32)>,
    sector_interlocks:TileSet,
}

impl Map {
    pub const fn new(tiles:Tiles,geometry:&'static Geometry)->Self {Self{tiles,geometry,moving_floor:None,sector_interlocks:TileSet::empty()}}
    pub fn close_sector_gate(&mut self, x:usize, y:usize, material:u8, core:bool) {
        // A shared gate stays shut while its underlying mechanism still blocks the passage.
        if solid(self,x as i32,y as i32,core) { self.sector_interlocks.insert(x as i32,y as i32); }
        self.tiles[y][x]=material;
    }

    pub fn sector_interlocked(&self,x:i32,y:i32)->bool { self.sector_interlocks.contains(x,y) }

    pub fn set_moving_floor(&mut self, (x,y):(usize,usize), height:f32) {
        self.set_floor_strip(x,y,y,height);
    }
    pub fn set_floor_strip(&mut self,x:usize,first:usize,last:usize,height:f32) {
        self.moving_floor=Some(((x as i32,first as i32,last as i32),height));
    }
    pub fn floor_at(&self,x:i32,y:i32)->f32 {
        if let Some(((col,first,last),height))=self.moving_floor {
            if x==col && (first..=last).contains(&y) { return height; }
        }
        height_at(&self.geometry.floor,x,y).unwrap_or(0.0)
    }
    pub fn ceiling_at(&self,x:i32,y:i32)->f32 {height_at(&self.geometry.ceiling,x,y).unwrap_or(1.12)}
    pub fn floor(&self,point:Point)->f32 {self.floor_at(point.x.floor() as i32,point.y.floor() as i32)}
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

pub(super) fn tile(map:&Map,x:i32,y:i32)->u8 {
    if x<0 || y<0 { return b'#'; }
    map.get(y as usize).and_then(|row| row.get(x as usize)).copied().unwrap_or(b'#')
}
pub(super) fn solid(map:&Map,x:i32,y:i32,core:bool)->bool {
    let t=tile(map,x,y);
    !matches!(t,b'.'|b'G') || (t==b'G' && !core)
}
pub(super) fn clear(map:&Map,p:Point,core:bool)->bool {
    [-0.19,0.19].into_iter().all(|dy| [-0.19,0.19].into_iter().all(|dx|
        !solid(map,(p.x+dx).floor() as i32,(p.y+dy).floor() as i32,core)))
}
pub(super) fn distance(a:Point,b:Point)->f32 { (a.x-b.x).hypot(a.y-b.y) }
pub(super) const PLAYER_RADIUS:f32=0.24;

pub(super) fn walk(map:&Map,p:&mut Point,dx:f32,dy:f32,core:bool) {
    walk_blocked(map,p,dx,dy,core,&|_,_|false);
}

pub(super) fn walk_blocked(map:&Map,p:&mut Point,dx:f32,dy:f32,core:bool,blocked:&impl Fn(Point,Point)->bool) {
    let steps=(dx.hypot(dy)/0.11).ceil().max(1.0) as usize;
    for _ in 0..steps {
        for delta in [point(dx/steps as f32,0.0),point(0.0,dy/steps as f32)] {
            let next=point(p.x+delta.x,p.y+delta.y);
            if clear(map,next,core) && map.legal_step(*p,next) && !blocked(*p,next) { *p=next; }
        }
    }
}

pub(super) fn body_blocks(from:Point,next:Point,center:Point,radius:f32)->bool {
    let squared=|p:Point|(p.x-center.x).powi(2)+(p.y-center.y).powi(2);
    let after=squared(next);
    after<radius*radius && after<squared(from)
}

#[derive(Clone,Copy)]
pub(super) struct Hit { pub distance:f32, pub along:f32, pub side:bool, pub x:i32, pub y:i32 }
pub(super) fn trace(map:&Map,p:Point,dx:f32,dy:f32,core:bool,mut visit:impl FnMut(i32,i32,Hit)) -> Hit {
    let (mut x,mut y)=(p.x.floor() as i32,p.y.floor() as i32);
    let ax=1.0/dx.abs().max(0.00001);
    let ay=1.0/dy.abs().max(0.00001);
    let sx=if dx<0.0 {-1} else {1};
    let sy=if dy<0.0 {-1} else {1};
    let mut tx=if dx<0.0 {p.x-x as f32} else {x as f32+1.0-p.x}*ax;
    let mut ty=if dy<0.0 {p.y-y as f32} else {y as f32+1.0-p.y}*ay;
    loop {
        let (old_x,old_y)=(x,y);
        let side=tx<ty;
        let t;
        if side { x+=sx; t=tx; tx+=ax; } else { y+=sy; t=ty; ty+=ay; }
        let edge=Hit{distance:t,along:if side {p.y+dy*t} else {p.x+dx*t},side,x,y};
        visit(old_x,old_y,edge);
        if solid(map,x,y,core) { return edge; }
    }
}
pub(super) fn visible(map:&Map,a:Point,b:Point,core:bool)->bool {
    visible_at_height(map,a,map.floor(a)+0.56,b,map.floor(b)+0.48,core)
}

pub(super) fn visible_at_height(map:&Map,a:Point,from:f32,b:Point,to:f32,core:bool)->bool {
    let d=distance(a,b);
    if d<0.001 { return true; }
    let mut occluded=false;
    let wall=trace(map,a,(b.x-a.x)/d,(b.y-a.y)/d,core,|_,_,edge| {
        if edge.distance>=d { return; }
        let z=from+(to-from)*edge.distance/d;
        if z<=map.floor_at(edge.x,edge.y) || z>=map.ceiling_at(edge.x,edge.y) { occluded=true; }
    });
    !occluded && wall.distance>=d
}

pub(super) fn route(map:&Map,start:Point,end:Point,core:bool)->Vec<Point> {
    const { assert!(W*H<=u16::MAX as usize); }
    let id=|p:Point| tile_index(p.x.floor() as i32,p.y.floor() as i32);
    let (Some(first),Some(last))=(id(start),id(end)) else { return Vec::new(); };
    let mut previous=[u16::MAX;W*H];
    previous[first]=first as u16;
    let mut queue=VecDeque::from([first]);
    while let Some(cell)=queue.pop_front() {
        if cell==last {
            let mut cells=Vec::new();
            let mut current=last;
            while current!=first {
                cells.push(point((current%W) as f32+0.5,(current/W) as f32+0.5));
                current=usize::from(previous[current]);
            }
            cells.reverse();
            return cells;
        }
        let (x,y)=((cell%W) as i32,(cell/W) as i32);
        for (a,b) in [(x+1,y),(x-1,y),(x,y+1),(x,y-1)] {
            if solid(map,a,b,core) || (map.floor_at(x,y)-map.floor_at(a,b)).abs()>0.235 { continue; }
            let n=b as usize*W+a as usize;
            if previous[n]==u16::MAX { previous[n]=cell as u16; queue.push_back(n); }
        }
    }
    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn authored_tiles_keep_crlf_rows_and_map_padding() {
        let tiles = load_tiles("test map", ".#\r\nRZ\r\n", (2, 2), b'X');
        assert_eq!(&tiles[0][..3], b".#X");
        assert_eq!(&tiles[1][..3], b"RZX");
        assert_eq!(tiles[2][0], b'X');
    }

    #[test]
    #[should_panic(expected = "test map: wrong width for tile row 2")]
    fn report_the_map_and_row_when_width_changes() {
        load_tiles("test map", "##\n#", (2, 2), b'#');
    }

    #[test]
    #[should_panic(expected = "test map: expected 2 tile rows, found 1")]
    fn reject_missing_rows_instead_of_filling_them() {
        load_tiles("test map", "##", (2, 2), b'#');
    }
}
