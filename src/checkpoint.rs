use super::*;
use crate::weapons::PlayerLoadout;
use std::io;
use std::path::{Path,PathBuf};

#[derive(Clone,Copy,Debug,PartialEq)]
pub struct Checkpoint {
    chapter: Chapter,
    loadout: PlayerLoadout,
    time: f32,
    complete: bool,
}

impl Checkpoint {
    pub fn from_entry(g:&Game)->Self {
        Self { chapter:g.chapter, loadout:g.loadout, time:g.episode_time, complete:false }
    }
    pub fn after_exit(finished:&Game,next:Option<&Game>)->Self {
        debug_assert!(finished.finished);
        if let Some(entry)=next { return Self::from_entry(entry); }
        Self{time:finished.episode_time+finished.time,complete:true,..Self::from_entry(finished)}
    }
    pub fn is_complete(self)->bool { self.complete }
    pub fn time(self)->f32 { self.time }
    pub fn title(self)->&'static str { self.chapter.title() }
    pub fn resume(self)->Option<Game> {
        if self.complete { return None; }
        let mut g=self.chapter.begin(None);
        g.loadout=self.loadout;
        g.episode_time=self.time;
        Some(g)
    }
    pub fn path()->io::Result<PathBuf> {
        let folder=std::env::var_os("AARDVARKLAND_SAVE_DIR").map(PathBuf::from)
            .or_else(crate::profile_store::default_directory)
            .ok_or_else(||io::Error::other("Local application data path unavailable"))?;
        Ok(folder.join("campaign-v1.txt"))
    }
    pub fn load(path:&Path)->io::Result<Option<Self>> {
        crate::profile_store::load(path, Self::parse)
    }
    fn parse(text: &str) -> Option<Self> {
        let parts=text.split_ascii_whitespace().collect::<Vec<_>>();
        let [version,chapter,hp,armor,owned,riveter,ammo,rivets,tool,time,extra @ ..]=parts.as_slice() else { return None; };
        let small=|value:&str|value.parse::<u8>().ok();
        let flag=|value:&str|match value {"0"=>Some(false),"1"=>Some(true),_=>None};
        let (repeater,complete)=match (*version,extra) {
            ("aardvarkland-1",[]) => (false,false),
            ("aardvarkland-1",[repeater]) => (flag(repeater)?,false),
            ("aardvarkland-2",[repeater,"active"]) => (flag(repeater)?,false),
            ("aardvarkland-2",[repeater,"complete"]) => (flag(repeater)?,true),
            _ => return None,
        };
        let chapter=Chapter::from_save_id(chapter)?;
        let mut loadout=PlayerLoadout::new();
        loadout.hp=small(hp)?;
        loadout.armor=small(armor)?;
        loadout.ammo=small(ammo)?;
        loadout.rivets=small(rivets)?;
        loadout.tool=Tool::from_save_id(small(tool)?)?;
        for (weapon, owned) in [(Tool::Resonator, flag(owned)?), (Tool::Riveter, flag(riveter)?), (Tool::Repeater, repeater)] {
            if owned { loadout.grant(weapon); }
        }
        let time: f32 = time.parse().ok()?;
        if loadout.hp==0 || loadout.hp>PLAYER_HP || loadout.armor>100 || !loadout.owns(loadout.tool)
            || !time.is_finite() || time<0.0 {
            return None;
        }
        Some(Self { chapter, loadout, time, complete })
    }
    pub fn write(self,path:&Path)->io::Result<()> {
        let progress=if self.complete {"complete"} else {"active"};
        let loadout = self.loadout;
        let text=format!("aardvarkland-2 {} {} {} {} {} {} {} {} {} {} {progress}\n",
            self.chapter.save_id(),loadout.hp,loadout.armor,
            u8::from(loadout.owns(Tool::Resonator)),u8::from(loadout.owns(Tool::Riveter)),
            loadout.ammo,loadout.rivets,loadout.tool.save_id(),self.time,u8::from(loadout.owns(Tool::Repeater)));
        crate::profile_store::save(path, text.as_bytes(), Self::parse)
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
    previous.loadout.hp=47;
    previous.loadout.armor=31;
    previous.loadout.ammo=19;
    previous.loadout.rivets=6;
    previous.loadout.tool=Tool::Riveter;
    previous.episode_time=226.25;
    previous.time=43.5;
    let entry=Chapter::RELAY.begin(Some(&previous));
    let data=Checkpoint::from_entry(&entry);
    std::fs::create_dir_all(path.parent().ok_or("Missing checkpoint folder")?).map_err(|error|error.to_string())?;
    std::fs::write(&path,b"aardvarkland-1 roots 47 31 1 1 19 6 2 226.25\n").map_err(|error|error.to_string())?;
    verify_new_process(Checkpoint::from_entry(&previous))?;
    data.write(&path).map_err(|error|error.to_string())?;
    verify_new_process(data)?;
    let restored=Checkpoint::load(&path).map_err(|e|e.to_string())?.and_then(Checkpoint::resume).ok_or("Missing active checkpoint")?;
    if Checkpoint::from_entry(&restored)!=data || restored.pos!=entry.pos || restored.items()!=0 || restored.secrets()!=0 {
        return Err("Restored checkpoint does not match the new map entry".into());
    }
    std::fs::write(&path, b"incomplete save").map_err(|e| e.to_string())?;
    verify_new_process(Checkpoint::from_entry(&previous))?;
    data.write(&path).map_err(|e| e.to_string())?;
    verify_new_process(data)?;
    println!("Cold-process resume, replacement and backup passed: {}. HP {}, armor {}, cells {}, rivets {}, both weapons, selected Riveter.",
        data.title(),restored.loadout.hp,restored.loadout.armor,restored.loadout.ammo,restored.loadout.rivets);
    Ok(())
}


#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn old_checkpoints_and_repeater_checkpoints_both_resume() {
        let old="aardvarkland-1 last-spillway 85 10 1 1 40 6 2 120.5";
        let new="aardvarkland-1 last-spillway 85 10 1 1 40 6 3 120.5 1";
        assert!(!Checkpoint::parse(old).unwrap().resume().unwrap().owns_tool(Tool::Repeater));
        let resumed=Checkpoint::parse(new).unwrap().resume().unwrap();
        assert!(resumed.owns_tool(Tool::Repeater) && resumed.loadout.tool==Tool::Repeater);
        assert!(Checkpoint::parse(new.trim_end_matches(" 1")).is_none());
    }

    #[test]
    fn shipped_map_ids_keep_their_meaning_in_legacy_saves() {
        let published=[("burrow",Chapter::BURROW),("foundry",Chapter::FOUNDRY),("roots",Chapter::ROOTS),
            ("relay",Chapter::RELAY),("signal-vault",Chapter::VAULT),("last-spillway",Chapter::SPILLWAY),
            ("elaras-survey",Chapter::SURVEY)];
        for (id,chapter) in published {
            let old=format!("aardvarkland-1 {id} 85 10 1 1 40 6 2 120.5");
            let saved=Checkpoint::parse(&old).unwrap();
            assert_eq!(saved.chapter,chapter);
            assert_eq!(saved.resume().unwrap().chapter,chapter);
        }
    }

    #[test]
    fn completed_save_is_terminal() {
        let data=Checkpoint::parse("aardvarkland-2 last-spillway 85 10 1 1 40 6 3 120.5 1 complete").unwrap();
        assert!(data.is_complete());
        assert_eq!(data.time(),120.5);
        assert!(data.resume().is_none());
        assert!(Checkpoint::parse("aardvarkland-2 last-spillway 85 10 1 1 40 6 3 120.5 1 unknown").is_none());
    }
}
