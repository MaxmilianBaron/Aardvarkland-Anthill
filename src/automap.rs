use super::*;

pub type Survey = [u64;H];

pub fn survey(level:&Map,seen:&mut Survey,pos:Point,angle:f32,core:bool) {
    // Follow the same solid cells as the player view. Solid doors stop discovery.
    for ray in -28..=28 {
        let heading=angle+ray as f32*0.026;
        trace(level,pos,heading.cos(),heading.sin(),core,|x,y,edge| {
            if edge.distance<=12.0 || (x,y)==(pos.x as i32,pos.y as i32) {
                if (0..W as i32).contains(&x) && (0..H as i32).contains(&y) {
                    seen[y as usize]|=1u64<<x;
                }
            }
        });
    }
}

fn hidden(g:&Game,x:i32,y:i32)->bool {
    if !g.chapter.definition().burrow_mechanisms { return false; }
    (!g.armory_found && y<=10 && (2..=4).contains(&x))
        || (!g.cache && y<=3 && x==18)
        || (!g.lift_found && y>=21 && (20..=22).contains(&x))
}

fn known(g:&Game,x:i32,y:i32)->bool {
    (0..W as i32).contains(&x) && (0..H as i32).contains(&y)
        && g.survey[y as usize] & (1u64<<x)!=0 && !hidden(g,x,y)
}

fn line(frame:&mut [u32],from:(i32,i32),to:(i32,i32),factor:usize,color:u32) {
    let (mut x,mut y)=from;
    let (x2,y2)=to;
    let dx=(x2-x).abs();
    let dy=-(y2-y).abs();
    let (sx,sy)=((x2-x).signum(),(y2-y).signum());
    let mut error=dx+dy;
    loop {
        let half=factor as i32;
        rect_on(frame,WIDTH*factor,HEIGHT*factor,x-half,y-half,half*2,half*2,color);
        if (x,y)==to { break; }
        let next=error*2;
        if next>=dy { error+=dy; x+=sx; }
        if next<=dx { error+=dx; y+=sy; }
    }
}

pub fn render(level:&Map,g:&Game,frame:&mut [u32],factor:usize) {
    let scale=factor as i32;
    let stride=WIDTH*factor;
    let rows=HEIGHT*factor;
    let (columns, lines)=g.chapter.definition().map_extent;
    let tile_size=((WIDTH as i32-48)/columns as i32)
        .min((HEIGHT as i32-62)/lines as i32).min(19)*scale;
    const WALL:u32=0xd68160;
    const STEP:u32=0x9b7052;
    const CLOSED:u32=0xffbd62;
    const OPEN:u32=0xa59464;
    let (ox,oy)=((stride as i32-columns as i32*tile_size)/2,45*scale);
    let at=|x:i32,y:i32| (ox+x*tile_size,oy+y*tile_size);
    frame.fill(0x151013);
    for x in (ox%tile_size..stride as i32).step_by(tile_size as usize) {
        rect_on(frame,stride,rows,x,0,1,rows as i32,0x21181b);
    }
    for y in (oy%tile_size..rows as i32).step_by(tile_size as usize) {
        rect_on(frame,stride,rows,0,y,stride as i32,1,0x21181b);
    }
    let base=g.chapter.layout();
    for y in 0..lines as i32 {
        for x in 0..columns as i32 {
            if !known(g,x,y) || solid(level,x,y,g.core) { continue; }
            let (left,top)=at(x,y);
            let height=(level.floor_at(x,y)*15.0).round() as i32;
            let intensity=(height+29).clamp(20,46) as u32;
            rect_on(frame,stride,rows,left+1,top+1,tile_size-1,tile_size-1,rgb(intensity+10,intensity,intensity-4));
        }
    }
    for y in 0..lines as i32 {
        for x in 0..columns as i32 {
            if !known(g,x,y) || solid(level,x,y,g.core) { continue; }
            let (left,top)=at(x,y);
            let (right,bottom)=at(x+1,y+1);
            for (dx,dy,from,to) in [
                (-1,0,(left,top),(left,bottom)),(1,0,(right,top),(right,bottom)),
                (0,-1,(left,top),(right,top)),(0,1,(left,bottom),(right,bottom)),
            ] {
                let (nx,ny)=(x+dx,y+dy);
                let next=tile(&base,nx,ny);
                let door=match next {
                    b'A'=>g.armory_found,
                    b'C'=>g.cache_open(),
                    b'G'|b'D'|b'F'|b'5'|b'6'|b'd'=>true,
                    b'L'|b'U'=>g.lift_found,
                    _=>false,
                };
                if door {
                    let color=if solid(level,nx,ny,g.core) {CLOSED} else {OPEN};
                    let unit=(to.0-from.0,to.1-from.1);
                    let inset=|margin:i32| (from.0+unit.0*margin/tile_size,from.1+unit.1*margin/tile_size);
                    line(frame,inset(3*scale),inset(tile_size-3*scale),factor,color);
                } else if hidden(g,nx,ny) || solid(level,nx,ny,g.core) {
                    line(frame,from,to,factor,WALL);
                } else if known(g,nx,ny) && (level.floor_at(nx,ny)-level.floor_at(x,y)).abs()>0.01 {
                    line(frame,from,to,factor,STEP);
                }
            }
        }
    }

    let px=ox as f32+g.pos.x*tile_size as f32;
    let py=oy as f32+g.pos.y*tile_size as f32;
    let (sin,cos)=g.angle.sin_cos();
    let arrow=|forward:f32,side:f32| ((px+(forward*cos-side*sin)*factor as f32).round() as i32,
        (py+(forward*sin+side*cos)*factor as f32).round() as i32);
    let tip=arrow(11.0,0.0);
    let left=arrow(-6.0,-6.0);
    let right=arrow(-6.0,6.0);
    for (from,to) in [(tip,left),(tip,right),(left,right)] {
        line(frame,from,to,factor,0xffefd0);
    }
    rect_on(frame,stride,rows,0,0,stride as i32,43*scale,0x151013);
    rect_on(frame,stride,rows,0,42*scale,stride as i32,1,0x523733);
    ui_label(frame,factor,24,15,g.chapter.title(),2,0xd7b39d);
    ui_center(frame,factor,WIDTH as i32-73,15,"TAB  CLOSE",2,0xc0a49a);
}
