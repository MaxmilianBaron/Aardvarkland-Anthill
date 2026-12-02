use super::*;
use checkpoint::Checkpoint;
use settings::{Action,Settings};
use std::path::Path;
use std::sync::OnceLock;

pub enum Start { Continue(Checkpoint), Campaign, Practice(Chapter) }
pub enum Pause { Resume, Restart, MainMenu, Quit }

pub fn main(win:&mut win32::Window,frame:&mut [u32],path:Option<&Path>,config:&mut Settings,config_path:Option<&Path>)->Option<Start> {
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
            3=>keybinds(win,frame,config,config_path),
            4=>sounds(win,frame,config,config_path),
            5=>{
                let _=std::process::Command::new("explorer.exe")
                    .arg("https://github.com/MaxmilianBaron/Aardvarkland-Anthill-Demo/issues/new/choose").spawn();
            }
            _=>return None,
        }
    }
}

fn main_options(has_checkpoint:bool)->[(&'static str,bool);7] {
    [("Continue",has_checkpoint),("New Campaign",true),("Select Map",true),("Keybinds",true),("Sounds",true),("Feedback",true),("Quit",true)]
}

pub fn preview(path:Option<&Path>)->Result<(),String> {
    let checkpoint=path.map(Checkpoint::load).transpose().map_err(|error|error.to_string())?.flatten();
    let mut frame=vec![0;WIDTH*HEIGHT];
    draw(&mut frame,"Aardvarkland",checkpoint.map(Checkpoint::title).unwrap_or("No Campaign Checkpoint"),
        &main_options(checkpoint.is_some()),usize::from(checkpoint.is_none()));
    write_preview("Aardvarkland-Main-Menu.bmp",frame).map_err(|error|error.to_string())
}

pub fn pause(win:&mut win32::Window,frame:&mut [u32],chapter:Chapter,config:&mut Settings,config_path:Option<&Path>)->Pause {
    loop {
        match choose(win,frame,"Paused",chapter.title(),
            &[("Resume",true),("Restart Map",true),("Keybinds",true),("Sounds",true),("Main Menu",true),("Quit",true)],0) {
            Some(1)=>return Pause::Restart,
            Some(2)=>keybinds(win,frame,config,config_path),
            Some(3)=>sounds(win,frame,config,config_path),
            Some(4)=>return Pause::MainMenu,
            Some(5)=>return Pause::Quit,
            None if !win.focused()=>return Pause::MainMenu,
            _=>return Pause::Resume,
        }
    }
}

const SETTINGS_ROW_LEFT:i32=238;
const SETTINGS_ROW_RIGHT:i32=818;
const SETTINGS_ROW_TOP:i32=201;
const SETTINGS_ROW_STRIDE:i32=34;
const SETTINGS_ROWS:usize=7;
const SETTINGS_BUTTONS_Y:i32=450;

fn bounds(x0:i32,x1:i32,y0:i32,y1:i32,(x,y):(i32,i32))->bool {
    (x0..x1).contains(&x) && (y0..y1).contains(&y)
}

fn settings_button(frame:&mut [u32],x:i32,w:i32,text:&str,hover:bool) {
    ui_rect(frame,1,x,SETTINGS_BUTTONS_Y,w,41,if hover {0x784c35} else {0x493026});
    ui_center(frame,1,x+w/2,SETTINGS_BUTTONS_Y+13,text,2,0xffdfad);
}

fn save_settings(config:&Settings,path:Option<&Path>,status:&mut &'static str) {
    *status=if config.save(path).is_ok() { "Saved" } else { "Could not save settings" };
}

fn keybinds(win:&mut win32::Window,frame:&mut [u32],config:&mut Settings,path:Option<&Path>) {
    let mut pacer=win32::FramePacer::new();
    win.aim(false);
    let mut page=0;
    let mut row=0;
    let mut waiting=false;
    let mut status="";
    while win.poll() {
        let click=win.primary_click_in_frame();
        let cursor=win.cursor_in_frame();
        let over_button=|point,x0,x1|bounds(x0,x1,SETTINGS_BUTTONS_Y,SETTINGS_BUTTONS_Y+41,point);
        if waiting {
            if win.pressed(27) {
                waiting=false;
                status="";
            } else if let Some(key)=(0u8..=255).find(|key|settings::valid_key(*key) && win.pressed(*key as usize)) {
                config.rebind(Action::ALL[page*SETTINGS_ROWS+row],key);
                save_settings(config,path,&mut status);
                waiting=false;
            }
        } else {
            if win.pressed(27) || click.is_some_and(|p|over_button(p,642,804)) { break; }
            if win.pressed(37) || win.pressed(39) || click.is_some_and(|p|over_button(p,252,414)) {
                page=1-page;
                row=0;
                status="";
            } else if click.is_some_and(|p|over_button(p,447,609)) {
                config.reset_keys();
                save_settings(config,path,&mut status);
            } else if let Some((_,y))=click.filter(|p|bounds(SETTINGS_ROW_LEFT,SETTINGS_ROW_RIGHT,SETTINGS_ROW_TOP,SETTINGS_ROW_TOP+SETTINGS_ROWS as i32*SETTINGS_ROW_STRIDE,*p)) {
                row=((y-SETTINGS_ROW_TOP)/SETTINGS_ROW_STRIDE) as usize;
                waiting=true;
            } else if win.pressed(38) {
                row=(row+SETTINGS_ROWS-1)%SETTINGS_ROWS;
            } else if win.pressed(40) {
                row=(row+1)%SETTINGS_ROWS;
            } else if win.pressed(13) {
                waiting=true;
            }
        }
        draw_keybinds(frame,config,page,row,waiting,status);
        for (x,w,label) in [(252,162,if page==0 {"Next page"} else {"Previous page"}),(447,162,"Reset keys"),(642,162,"Back")] {
            settings_button(frame,x,w,label,!waiting && cursor.is_some_and(|p|over_button(p,x,x+w)));
        }
        win.present(frame,WIDTH,HEIGHT);
        pacer.wait();
    }
}

fn draw_keybinds(frame:&mut [u32],config:&Settings,page:usize,selected:usize,waiting:bool,status:&str) {
    draw_panel(frame,"Keybinds",if page==0 {"Movement   1 / 2"} else {"Actions   2 / 2   |   Mouse fires / switches gear"});
    for (row,&action) in Action::ALL[page*SETTINGS_ROWS..][..SETTINGS_ROWS].iter().enumerate() {
        let y=SETTINGS_ROW_TOP+row as i32*SETTINGS_ROW_STRIDE;
        let key=if waiting && row==selected {"Press a key...".to_owned()} else {settings::key_name(config.key(action))};
        ui_rect(frame,1,SETTINGS_ROW_LEFT,y,580,29,if row==selected {0x63402f} else {0x30231f});
        ui_label(frame,1,249,y+6,action.label(),2,0xe4c3a7);
        ui_label(frame,1,802-key.len() as i32*12,y+6,&key,2,0xffd0a0);
    }
    let footer=if waiting {"Esc cancels"} else if !status.is_empty() {status} else {"Click or Enter to rebind   Esc to go back"};
    ui_center(frame,1,528,503,footer,2,0xa78a79);
}

pub fn preview_keybinds()->Result<(),String> {
    let mut frame=vec![0;WIDTH*HEIGHT];
    draw_keybinds(&mut frame,&Settings::default(),1,0,false,"");
    settings_button(&mut frame,252,162,"Previous page",false);
    settings_button(&mut frame,447,162,"Reset keys",false);
    settings_button(&mut frame,642,162,"Back",false);
    write_preview("Aardvarkland-Keybinds.bmp",frame).map_err(|error|error.to_string())
}

fn sounds(win:&mut win32::Window,frame:&mut [u32],config:&mut Settings,path:Option<&Path>) {
    const SLIDER_LEFT:i32=293;
    const SLIDER_WIDTH:i32=470;
    let mut pacer=win32::FramePacer::new();
    win.aim(false);
    let mut selected=0;
    let mut drag=None;
    let mut dirty=false;
    let mut status="";
    while win.poll() {
        let click=win.primary_click_in_frame();
        if win.pressed(27) || win.pressed(13) || click.is_some_and(|p|bounds(642,804,450,491,p)) {
            break;
        }
        if win.pressed(38) || win.pressed(40) {selected=1-selected;}
        if let Some((x,y))=click.filter(|p|bounds(SLIDER_LEFT-6,SLIDER_LEFT+SLIDER_WIDTH+7,255,387,*p)) {
            selected=usize::from(y>=330);
            drag=Some((selected,x));
        }
        if !win.held(1) && click.is_none() {
            if drag.take().is_some() && dirty {save_settings(config,path,&mut status);dirty=false;}
        }
        if let Some((row,x))=drag {
            let x=win.cursor_in_frame().map_or(x,|(x,_)|x);
            let value=((x-SLIDER_LEFT)*100/SLIDER_WIDTH).clamp(0,100) as u8;
            let target=if row==0 {&mut config.master} else {&mut config.music};
            dirty|=*target!=value;
            *target=value;
        }
        let step=if win.pressed(37) {-5} else if win.pressed(39) {5} else {0};
        if step!=0 {
            let value=if selected==0 {&mut config.master} else {&mut config.music};
            *value=(i32::from(*value)+step).clamp(0,100) as u8;
            save_settings(config,path,&mut status);
        }
        if click.is_some_and(|p|bounds(252,414,450,491,p)) {
            config.master=100;
            config.music=100;
            save_settings(config,path,&mut status);
        }
        audio::set_volumes(config.master,config.music);
        draw_sounds(frame,config,selected,status);
        win.present(frame,WIDTH,HEIGHT);
        pacer.wait();
    }
    if dirty {let _=config.save(path);}
}

fn draw_sounds(frame:&mut [u32],config:&Settings,selected:usize,status:&str) {
    const SLIDER_LEFT:i32=293;
    const SLIDER_WIDTH:i32=470;
    draw_panel(frame,"Sounds","Game and music volume");
    for (row,(label,value)) in [("Game volume",config.master),("Music volume",config.music)].into_iter().enumerate() {
        let y=226+row as i32*81;
        ui_label(frame,1,SLIDER_LEFT,y,label,3,if selected==row {0xffdfad} else {0xe4c3a7});
        let percentage=format!("{value}%");
        ui_label(frame,1,SLIDER_LEFT+SLIDER_WIDTH-percentage.len() as i32*18,y,&percentage,3,0xffdfad);
        ui_rect(frame,1,SLIDER_LEFT,y+38,SLIDER_WIDTH,9,0x493026);
        let filled=SLIDER_WIDTH*i32::from(value)/100;
        if filled>0 {ui_rect(frame,1,SLIDER_LEFT,y+38,filled,9,0xcb8d5c);}
        ui_rect(frame,1,SLIDER_LEFT+filled-4,y+33,8,19,0xffdfad);
    }
    settings_button(frame,252,162,"Reset volumes",false);
    settings_button(frame,642,162,"Back",false);
    ui_center(frame,1,528,503,if status.is_empty() {"Drag a slider or use arrow keys"} else {status},2,0xa78a79);
}

pub fn preview_sounds()->Result<(),String> {
    let mut frame=vec![0;WIDTH*HEIGHT];
    draw_sounds(&mut frame,&Settings::default(),0,"");
    write_preview("Aardvarkland-Sounds.bmp",frame).map_err(|error|error.to_string())
}

const ROW_LEFT:i32=288;
const ROW_TOP:i32=202;
const ROW_WIDTH:i32=480;
const ROW_HEIGHT:i32=33;
const ROW_STRIDE:i32=39;
const VISIBLE_ROWS:usize=7;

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

fn draw_panel(frame:&mut [u32],title:&str,subtitle:&str) {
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
}

fn draw(frame:&mut [u32],title:&str,subtitle:&str,options:&[(&str,bool)],selected:usize) {
    draw_panel(frame,title,subtitle);
    let cx=WIDTH as i32/2;
    let first=selected.saturating_sub(VISIBLE_ROWS-1);
    for (row,&(label,enabled)) in options.iter().skip(first).take(VISIBLE_ROWS).enumerate() {
        let y=ROW_TOP+row as i32*ROW_STRIDE;
        let active=row+first==selected;
        ui_rect(frame,1,ROW_LEFT,y,ROW_WIDTH,ROW_HEIGHT,if active {0x784c35} else {0x33231f});
        ui_rect(frame,1,ROW_LEFT,y,3,ROW_HEIGHT,if active {0xe8a45e} else {0x533a2e});
        ui_center(frame,1,cx,y+8,label,3,if active {0xffdfad} else if enabled {0xe4c3a7} else {0x9e8b81});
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
        assert_eq!(option_at(&options,1,(ROW_LEFT,ROW_TOP+5*ROW_STRIDE)),Some(5));
        assert_eq!(option_at(&options,1,(ROW_LEFT,ROW_TOP+6*ROW_STRIDE)),Some(6));
    }
}
