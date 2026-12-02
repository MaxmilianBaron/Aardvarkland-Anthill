use std::{io,path::{Path,PathBuf}};

#[derive(Clone,Copy,PartialEq,Eq)]
pub enum Action {
    Forward, Backward, Left, Right, TurnLeft, TurnRight, Sprint,
    Interact, Map, Restart, Tongue, Resonator, Riveter, Music,
}

impl Action {
    pub const ALL:[Self;14]=[
        Self::Forward,Self::Backward,Self::Left,Self::Right,Self::TurnLeft,Self::TurnRight,
        Self::Sprint,Self::Interact,Self::Map,Self::Restart,Self::Tongue,Self::Resonator,
        Self::Riveter,Self::Music,
    ];
    pub fn label(self)->&'static str {
        ["Move forward","Move backward","Strafe left","Strafe right","Turn left","Turn right",
         "Sprint","Doors and levers","Automap","Restart map","Equip tongue","Equip Resonator",
         "Equip Riveter","Toggle music"][self as usize]
    }
}

#[derive(Clone,Copy)]
pub struct Settings {
    keys:[u8;14],
    pub master:u8,
    pub music:u8,
}

impl Default for Settings {
    fn default()->Self { Self{keys:[b'W',b'S',b'A',b'D',37,39,16,32,9,b'R',b'1',b'2',b'3',119],master:100,music:100} }
}

impl Settings {
    pub fn path()->Option<PathBuf> {
        crate::checkpoint::Checkpoint::path().ok().map(|path|path.with_file_name("settings-v1.txt"))
    }

    pub fn load(path:Option<&Path>)->Self {
        path.and_then(|path|std::fs::read_to_string(path).ok())
            .and_then(|text|Self::parse(&text)).unwrap_or_default()
    }

    fn parse(text:&str)->Option<Self> {
        let mut values=text.split_ascii_whitespace();
        if values.next()? != "anthill-settings-1" { return None; }
        let mut settings=Self::default();
        for index in 0..settings.keys.len() {
            let code=values.next()?.parse().ok()?;
            if !valid_key(code) || settings.keys[..index].contains(&code) {return None;}
            settings.keys[index]=code;
        }
        settings.master=values.next()?.parse().ok()?;
        settings.music=values.next()?.parse().ok()?;
        if settings.master>100 || settings.music>100 || values.next().is_some() {return None;}
        Some(settings)
    }

    fn encode(self)->String {
        let mut text=String::from("anthill-settings-1");
        for key in self.keys { text.push_str(&format!(" {key}")); }
        text.push_str(&format!(" {} {}\n",self.master,self.music));
        text
    }

    pub fn save(self,path:Option<&Path>)->io::Result<()> {
        use io::Write;
        let path=path.ok_or_else(||io::Error::other("Settings folder unavailable"))?;
        std::fs::create_dir_all(path.parent().ok_or_else(||io::Error::other("Settings folder unavailable"))?)?;
        let temp=path.with_extension(format!("{}.tmp",std::process::id()));
        let mut file=std::fs::OpenOptions::new().write(true).create_new(true).open(&temp)?;
        let result=file.write_all(self.encode().as_bytes()).and_then(|_|file.sync_all());
        drop(file);
        let result=result.and_then(|_|std::fs::rename(&temp,path));
        if result.is_err() {let _=std::fs::remove_file(temp);}
        result
    }

    pub fn key(self,action:Action)->usize {usize::from(self.keys[action as usize])}

    pub fn rebind(&mut self,action:Action,key:u8) {
        let index=action as usize;
        if let Some(other)=self.keys.iter().position(|code|*code==key) { self.keys.swap(index,other); }
        else { self.keys[index]=key; }
    }

    pub fn reset_keys(&mut self) {self.keys=Self::default().keys;}
}

pub fn valid_key(code:u8)->bool {
    matches!(code,9|16..=18|32|33..=40|45..=46|b'0'..=b'9'|b'A'..=b'Z'|96..=105|112..=123)
}

pub fn key_name(code:usize)->String {
    match code {
        9=>"Tab",16=>"Shift",17=>"Ctrl",18=>"Alt",32=>"Space",
        33=>"Page Up",34=>"Page Down",35=>"End",36=>"Home",
        37=>"Left",38=>"Up",39=>"Right",40=>"Down",45=>"Insert",46=>"Delete",
        48..=57|65..=90=>return (code as u8 as char).to_string(),
        96..=105=>return format!("Num {}",code-96),
        112..=123=>return format!("F{}",code-111),
        _=>"?",
    }.to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn settings_round_trip_and_rebinding_swaps_conflicts() {
        let mut config=Settings::default();
        config.rebind(Action::Interact,b'W');
        assert_eq!(config.key(Action::Forward),32);
        config.music=42;
        let decoded=Settings::parse(&config.encode()).unwrap();
        assert_eq!(decoded.key(Action::Interact),b'W' as usize);
        assert_eq!(decoded.music,42);
        assert!(Settings::parse("invalid").is_none());
    }
}
