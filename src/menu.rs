use super::*;
use checkpoint::Checkpoint;
use std::path::Path;
use std::sync::OnceLock;

pub enum Start { Continue(Checkpoint), Campaign, Practice(Chapter) }
pub enum Pause { Resume, Restart, MainMenu, Quit }

pub fn main(win:&mut win32::Window,frame:&mut [u32],path:Option<&Path>)->Option<Start> {
    let save=path.map(Checkpoint::load).transpose().map(Option::flatten);
    let checkpoint=save.as_ref().ok().copied().flatten();
    let options=main_options(checkpoint.is_some());
    let status=if path.is_none() {"SAVE FOLDER UNAVAILABLE"}
        else if save.is_err() {"SAVE COULD NOT BE READ"}
        else {checkpoint.map(Checkpoint::title).unwrap_or("No Campaign Checkpoint")};
    loop {
        match choose(win,frame,"Aardvarkland",status,&options,usize::from(checkpoint.is_none()))? {
            0=>return checkpoint.map(Start::Continue),
            1=>{
                if matches!(save,Ok(None)) || choose(win,frame,"New Campaign","REPLACE THE CURRENT CHECKPOINT?",
                    &[("Keep Checkpoint",true),("Start New Campaign",true)],0)==Some(1) {
                    return Some(Start::Campaign);
                }
            }
            2=>{
                let options=Chapter::all().map(|chapter|(chapter.title(),true)).collect::<Vec<_>>();
                if let Some(selected)=choose(win,frame,"Select Map","PRACTICE DOES NOT CHANGE YOUR CHECKPOINT",&options,0) {
                    return Chapter::all().nth(selected).map(Start::Practice);
                }
            }
            3=>{
                let _=std::process::Command::new("explorer.exe")
                    .arg("https://github.com/MaxmilianBaron/Aardvarkland-Anthill-Demo/issues/new/choose").spawn();
            }
            _=>return None,
        }
    }
}

fn main_options(has_checkpoint:bool)->[(&'static str,bool);5] {
    [("Continue",has_checkpoint),("New Campaign",true),("Select Map",true),("Feedback",true),("Quit",true)]
}

pub fn preview(path:Option<&Path>)->Result<(),String> {
    let checkpoint=path.map(Checkpoint::load).transpose().map_err(|error|error.to_string())?.flatten();
    let mut frame=vec![0;WIDTH*HEIGHT];
    draw(&mut frame,"Aardvarkland",checkpoint.map(Checkpoint::title).unwrap_or("No Campaign Checkpoint"),
        &main_options(checkpoint.is_some()),usize::from(checkpoint.is_none()));
    write_preview("Aardvarkland-Main-Menu.bmp",frame).map_err(|error|error.to_string())
}

pub fn pause(win:&mut win32::Window,frame:&mut [u32],chapter:Chapter)->Pause {
    match choose(win,frame,"Paused",chapter.title(),&[("Resume",true),("Restart Map",true),("Main Menu",true),("Quit",true)],0) {
        Some(1)=>Pause::Restart,Some(2)=>Pause::MainMenu,Some(3)=>Pause::Quit,
        None if !win.focused()=>Pause::MainMenu,
        _=>Pause::Resume,
    }
}

const ROW_LEFT:i32=288;
const ROW_TOP:i32=202;
const ROW_WIDTH:i32=480;
const ROW_HEIGHT:i32=43;
const ROW_STRIDE:i32=53;
const VISIBLE_ROWS:usize=5;

fn option_at(options:&[(&str,bool)],selected:usize,(x,y):(i32,i32))->Option<usize> {
    let offset=y-ROW_TOP;
    if !(ROW_LEFT..ROW_LEFT+ROW_WIDTH).contains(&x) || offset<0 || offset%ROW_STRIDE>=ROW_HEIGHT {
        return None;
    }
    let row=(offset/ROW_STRIDE) as usize;
    let index=selected.saturating_sub(VISIBLE_ROWS-1)+row;
    (row<VISIBLE_ROWS && options.get(index).is_some_and(|(_,enabled)| *enabled)).then_some(index)
}

fn choose(win:&mut win32::Window,frame:&mut [u32],title:&str,subtitle:&str,options:&[(&str,bool)],mut selected:usize)->Option<usize> {
    let mut pacer=win32::FramePacer::new();
    win.aim(false);
    let mut previous_cursor=None;
    while win.poll() {
        if win.pressed(27) { return None; }
        if let Some(index)=win.primary_click_in_frame().and_then(|point| option_at(options,selected,point)) {
            return Some(index);
        }
        let cursor=win.cursor_in_frame();
        if cursor!=previous_cursor {
            if let Some(index)=cursor.and_then(|point| option_at(options,selected,point)) { selected=index; }
            previous_cursor=cursor;
        }
        let step=if win.pressed(38) { options.len()-1 } else if win.pressed(40) {1} else {0};
        if step!=0 {
            loop {
                selected=(selected+step)%options.len();
                if options[selected].1 {break;}
            }
        }
        if win.pressed(13) && options[selected].1 {return Some(selected);}
        draw(frame,title,subtitle,options,selected);
        win.present(frame,WIDTH,HEIGHT);
        pacer.wait();
    }
    None
}

fn draw(frame:&mut [u32],title:&str,subtitle:&str,options:&[(&str,bool)],selected:usize) {
    static BACKDROP:OnceLock<Vec<u32>>=OnceLock::new();
    let texture=BACKDROP.get_or_init(|| {
        (0..WIDTH*HEIGHT).map(|p| {
            let x=(p%WIDTH) as f32/WIDTH as f32;
            let y=(p/WIDTH) as f32/HEIGHT as f32;
            let light=(0.44-((x-0.50).abs()*0.42+(y-0.30).abs()*0.24)).max(0.13);
            mine_material(0,x*2.7,y*1.6,light)
        }).collect()
    });
    frame.copy_from_slice(texture);
    let cx=WIDTH as i32/2;
    ui_rect(frame,1,216,65,624,464,0x684431);
    ui_rect(frame,1,219,68,618,458,0x201817);
    ui_rect(frame,1,267,186,522,2,0x79523a);
    ui_center(frame,1,cx,105,title,5,0xffd0a0);
    ui_center(frame,1,cx,157,subtitle,2,0xaac7b7);
    let first=selected.saturating_sub(VISIBLE_ROWS-1);
    for (row,&(label,enabled)) in options.iter().skip(first).take(VISIBLE_ROWS).enumerate() {
        let y=ROW_TOP+row as i32*ROW_STRIDE;
        let active=row+first==selected;
        ui_rect(frame,1,ROW_LEFT,y,ROW_WIDTH,ROW_HEIGHT,if active {0x784c35} else {0x33231f});
        ui_rect(frame,1,ROW_LEFT,y,3,ROW_HEIGHT,if active {0xe8a45e} else {0x533a2e});
        ui_center(frame,1,cx,y+12,label,3,if active {0xffdfad} else if enabled {0xe4c3a7} else {0x9e8b81});
    }
    ui_center(frame,1,cx,484,"Mouse Or Arrows    Click Or Enter    Esc Back",2,0xa78a79);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn menu_hit_test_matches_drawn_buttons() {
        let options=main_options(false);
        assert_eq!(option_at(&options,1,(ROW_LEFT,ROW_TOP)),None);
        assert_eq!(option_at(&options,1,(ROW_LEFT,ROW_TOP+ROW_STRIDE)),Some(1));
        assert_eq!(option_at(&options,1,(ROW_LEFT,ROW_TOP+ROW_STRIDE+ROW_HEIGHT)),None);
        assert_eq!(option_at(&options,1,(ROW_LEFT+ROW_WIDTH,ROW_TOP+ROW_STRIDE)),None);
        assert_eq!(option_at(&options,1,(ROW_LEFT,ROW_TOP+4*ROW_STRIDE)),Some(4));
    }
}
