use super::*;
use std::io::{self,Write};
use std::path::{Path,PathBuf};

#[derive(Clone,Copy,Debug,PartialEq)]
pub struct Checkpoint {
    chapter:usize, hp:u8, armor:u8, owned:bool, riveter:bool,
    ammo:u8, rivets:u8, tool:u8, time:f32,
}

impl Checkpoint {
    pub fn from_entry(g:&Game)->Self {
        Self{chapter:g.chapter.index(),hp:g.hp,armor:g.armor,owned:g.owned,riveter:g.riveter,
            ammo:g.ammo,rivets:g.rivets,tool:g.tool as u8,time:g.episode_time}
    }
    pub fn title(self)->&'static str {
        Chapter::all().nth(self.chapter).expect("validated chapter").title()
    }
    pub fn resume(self)->Game {
        let chapter=Chapter::all().nth(self.chapter).expect("validated chapter");
        let mut g=chapter.begin(None);
        g.hp=self.hp;
        g.armor=self.armor;
        g.owned=self.owned;
        g.riveter=self.riveter;
        g.ammo=self.ammo;
        g.rivets=self.rivets;
        g.tool=match self.tool {1=>Tool::Resonator,2=>Tool::Riveter,_=>Tool::Tongue};
        g.episode_time=self.time;
        g
    }
    pub fn path()->io::Result<PathBuf> {
        let folder=std::env::var_os("AARDVARKLAND_SAVE_DIR").map(PathBuf::from)
            .or_else(||std::env::var_os("LOCALAPPDATA").map(|dir|PathBuf::from(dir).join("Aardvarkland")))
            .ok_or_else(||io::Error::other("Local application data path unavailable"))?;
        Ok(folder.join("campaign-v1.txt"))
    }
    pub fn load(path:&Path)->io::Result<Option<Self>> {
        let text=match std::fs::read_to_string(path) {
            Ok(text)=>text,
            Err(error) if error.kind()==io::ErrorKind::NotFound=>return Ok(None),
            Err(error)=>return Err(error),
        };
        let invalid=||io::Error::new(io::ErrorKind::InvalidData,"Invalid campaign checkpoint");
        let parts=text.split_ascii_whitespace().collect::<Vec<_>>();
        let [version,chapter,hp,armor,owned,riveter,ammo,rivets,tool,time]=parts.as_slice() else { return Err(invalid()); };
        if *version!="aardvarkland-1" {return Err(invalid());}
        let small=|value:&str|value.parse::<u8>().map_err(|_|invalid());
        let flag=|value:&str|match value {"0"=>Ok(false),"1"=>Ok(true),_=>Err(invalid())};
        let chapter=Chapter::all().find(|map|map.definition().save_id==*chapter).ok_or_else(invalid)?.index();
        let data=Self{chapter,hp:small(hp)?,armor:small(armor)?,owned:flag(owned)?,riveter:flag(riveter)?,
            ammo:small(ammo)?,rivets:small(rivets)?,tool:small(tool)?,time:time.parse().map_err(|_|invalid())?};
        if data.hp==0 || data.hp>PLAYER_HP || data.armor>100 || data.tool>2
            || (data.tool==1 && !data.owned) || (data.tool==2 && !data.riveter)
            || !data.time.is_finite() || data.time<0.0 {
            return Err(invalid());
        }
        Ok(Some(data))
    }
    pub fn write(self,path:&Path)->io::Result<()> {
        std::fs::create_dir_all(path.parent().ok_or_else(||io::Error::other("Missing checkpoint directory"))?)?;
        let temp=path.with_extension(format!("{}.tmp",std::process::id()));
        let mut file=std::fs::OpenOptions::new().write(true).create_new(true).open(&temp)?;
        let result=(|| {
            let map=Chapter::all().nth(self.chapter).expect("current chapter");
            writeln!(file,"aardvarkland-1 {} {} {} {} {} {} {} {} {}",
                map.definition().save_id,self.hp,self.armor,u8::from(self.owned),u8::from(self.riveter),
                self.ammo,self.rivets,self.tool,self.time)?;
            file.sync_all()
        })();
        drop(file);
        let result=result.and_then(|_|std::fs::rename(&temp,path));
        if result.is_err() {let _=std::fs::remove_file(temp);}
        result
    }
}

pub fn verify_new_process(expected:Checkpoint)->Result<(),String> {
    let output=std::process::Command::new(std::env::current_exe().map_err(|e|e.to_string())?)
        .arg("--probe-checkpoint").output().map_err(|e|e.to_string())?;
    if !output.status.success() || String::from_utf8_lossy(&output.stdout).trim()!=format!("{expected:?}") {
        return Err(format!("New process did not restore the expected checkpoint: {:?} {}",output.status,String::from_utf8_lossy(&output.stderr)));
    }
    Ok(())
}

pub fn check()->Result<(),String> {
    let path=Checkpoint::path().map_err(|error|error.to_string())?;
    let mut previous=Chapter::ROOTS.begin(None);
    previous.hp=47;
    previous.armor=31;
    previous.ammo=19;
    previous.rivets=6;
    previous.tool=Tool::Riveter;
    previous.episode_time=226.25;
    previous.time=43.5;
    let entry=Chapter::RELAY.begin(Some(&previous));
    let data=Checkpoint::from_entry(&entry);
    Checkpoint::from_entry(&previous).write(&path).map_err(|error|error.to_string())?;
    data.write(&path).map_err(|error|error.to_string())?;
    verify_new_process(data)?;
    let restored=Checkpoint::load(&path).map_err(|e|e.to_string())?.ok_or("Missing checkpoint")?.resume();
    if Checkpoint::from_entry(&restored)!=data || restored.pos!=entry.pos || restored.items()!=0 || restored.secrets()!=0 {
        return Err("Restored checkpoint does not match the new map entry".into());
    }
    println!("Cold-process resume and replacement passed: {}. HP {}, armor {}, cells {}, rivets {}, both weapons, selected Riveter.",
        data.title(),restored.hp,restored.armor,restored.ammo,restored.rivets);
    Ok(())
}
