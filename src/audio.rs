use std::cell::UnsafeCell;
use std::ffi::c_void;
use std::f32::consts::TAU;
use std::sync::OnceLock;
use std::io;
use std::sync::atomic::{AtomicBool,AtomicU32,AtomicU8,Ordering};
use crate::music::{self,Track};

pub const RATE: usize=22_050;
#[derive(Clone,Copy,PartialEq,Eq)]
pub enum Sound { Click, Lash, Pulse, Mechanism, RivetShot, RivetRack, Aardvark(bool), Ant(AntSound,bool) }

#[derive(Clone,Copy,PartialEq,Eq)]
pub enum AntSound { Alert, Windup, Snap, Hurt, Death, Spit, SpitWindup }

impl Sound {
    fn index(self)->usize {
        match self {
            Self::Click=>0,Self::Lash=>1,Self::Pulse=>2,Self::Mechanism=>3,
            Self::RivetShot=>4,Self::RivetRack=>5,
            Self::Aardvark(dead)=>20+usize::from(dead),
            Self::Ant(cue,guard)=>6+cue as usize*2+usize::from(guard),
        }
    }
}

#[repr(C, packed(2))]
struct WaveFormat {
    tag:u16, channels:u16, rate:u32, bytes_per_second:u32,
    block_align:u16, bits_per_sample:u16, extra_size:u16,
}

#[repr(C)]
struct WaveHeader {
    data:*mut i16, bytes:u32, recorded:u32, user:usize,
    flags:u32, loops:u32, next:*mut WaveHeader, reserved:usize,
}

#[link(name="winmm")]
extern "system" {
    fn waveOutOpen(handle:*mut usize,device:u32,format:*const WaveFormat,callback:usize,instance:usize,flags:u32)->u32;
    fn waveOutPrepareHeader(handle:usize,header:*mut WaveHeader,size:u32)->u32;
    fn waveOutWrite(handle:usize,header:*mut WaveHeader,size:u32)->u32;
    fn waveOutReset(handle:usize)->u32;
    fn waveOutUnprepareHeader(handle:usize,header:*mut WaveHeader,size:u32)->u32;
    fn waveOutClose(handle:usize)->u32;
}

#[link(name="kernel32")]
extern "system" {
    fn CreateEventW(attributes:*mut c_void,manual:i32,signaled:i32,name:*const u16)->*mut c_void;
    fn ResetEvent(event:*mut c_void)->i32;
    fn WaitForSingleObject(handle:*mut c_void,timeout:u32)->u32;
    fn CloseHandle(handle:*mut c_void)->i32;
}

pub fn wave(samples:&[i16])->Vec<u8> {
    let size=(samples.len()*2) as u32;
    let mut wav=Vec::with_capacity(size as usize+44);
    wav.extend(b"RIFF");
    wav.extend((size+36).to_le_bytes());
    wav.extend(b"WAVEfmt ");
    wav.extend(16u32.to_le_bytes());
    wav.extend(1u16.to_le_bytes());
    wav.extend(1u16.to_le_bytes());
    wav.extend((RATE as u32).to_le_bytes());
    wav.extend((RATE as u32*2).to_le_bytes());
    wav.extend(2u16.to_le_bytes());
    wav.extend(16u16.to_le_bytes());
    wav.extend(b"data");
    wav.extend(size.to_le_bytes());
    for x in samples { wav.extend(x.to_le_bytes()); }
    wav
}

fn synth(sound:Sound)->Vec<i16> {
    let seconds=match sound {
        Sound::Click=>0.20,Sound::Lash=>0.24,Sound::Pulse=>0.32,Sound::Mechanism=>0.99,Sound::RivetShot=>0.41,Sound::RivetRack=>0.36,
        Sound::Aardvark(false)=>0.40,Sound::Aardvark(true)=>0.83,
        Sound::Ant(AntSound::Alert,_)=>0.44,Sound::Ant(AntSound::Windup,_)=>0.39,
        Sound::Ant(AntSound::Snap,_)=>0.19,Sound::Ant(AntSound::Hurt,_)=>0.25,
        Sound::Ant(AntSound::Death,_)=>0.57,Sound::Ant(AntSound::Spit,_)=>0.38,Sound::Ant(AntSound::SpitWindup,_)=>0.69,
    };
    let mut seed=0x5169a349u32;
    let mut smooth=0.0;
    let mut bass=0.0;
    let mut vocal_phase=0.0;
    (0..(seconds*RATE as f32) as usize).map(|i|{
        let t=i as f32/RATE as f32;
        seed=seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let noise=(seed>>16) as f32/32768.0-1.0;
        smooth+=(noise-smooth)*0.14;
        bass+=(smooth-bass)*0.045;
        let attack=(t*400.0).min(1.0);
        let ending=(1.0-t/seconds).powi(2);
        let tone=|hz:f32,bend:f32| ((hz+bend*t)*t*TAU).sin();
        let sample=match sound {
            Sound::Click => (noise*0.28+tone(1180.0,-3200.0)*0.27)
                *( (-75.0*t).exp() + if t>0.066 {(-92.0*(t-0.066)).exp()*0.7} else {0.0} ),
            Sound::Lash => (smooth*0.59+tone(530.0,-1750.0)*0.13)*(-5.0*t).exp(),
            Sound::Pulse => (tone(220.0,-160.0)*0.42+tone(724.0,-720.0)*0.28+smooth*0.16)*(-5.0*t).exp(),
            Sound::Mechanism => {
                let travel=((t-0.045)/0.82).clamp(0.0,1.0);
                let motion=(std::f32::consts::PI*travel).sin();
                let release=(1.0-(t/0.058)).max(0.0);
                let seat=if t>=0.84 { (-(t-0.84)*32.0).exp() } else {0.0};
                let scrape=(smooth-bass)*0.63+bass*1.7;
                let roll=(t*TAU*(51.0+7.0*travel)).sin()*0.16;
                let latch=(bass*1.2+tone(113.0,-32.0)*0.22)*release;
                let stop=(bass*1.9+tone(79.0,-14.0)*0.18)*seat;
                // The opening motion is continuous, with a latch and a soft stop at either end.
                (scrape+roll)*motion*(0.62+0.38*motion)+latch+stop
            }
            Sound::RivetShot => (noise*0.47+smooth*0.55)*(-23.0*t).exp()
                +(bass*1.6+tone(105.0,-93.0)*0.43)*(-8.0*t).exp(),
            Sound::RivetRack => {
                let click=if t>0.19 {(-52.0*(t-0.19)).exp()} else {0.0};
                (noise*0.32+tone(380.0,-433.0)*0.20)*((-34.0*t).exp()+click)
                    +smooth*0.39*(t*30.0).sin().abs()*ending
            }
            Sound::Aardvark(dead) => {
                let p=t/seconds;
                let flutter=(TAU*t*(if dead {12.0} else {17.0})).sin();
                let pitch=if dead {174.0-96.0*p} else {207.0+40.0*(p*4.9).sin()-92.0*p};
                vocal_phase+=(pitch+flutter*18.0+smooth*19.0)/RATE as f32;
                let phase=vocal_phase*TAU;
                let throat=phase.sin()*0.43+(phase*2.0).sin()*0.22+(phase*3.0).sin()*0.16+(phase*5.0).sin()*0.09;
                let nasal=(phase*3.0+0.15*(phase*0.5).sin()).sin()*0.13;
                let breath=(smooth-bass)*0.46*(-5.2*t).exp();
                let bleat=(0.73+0.27*flutter)*((p*27.0).min(1.0));
                (throat*0.68+nasal+breath+bass*0.25)*bleat
            }
            Sound::Ant(cue,guard) => {
                let size=if guard {0.72} else {1.0};
                let p=t/seconds;
                let rasp=smooth-bass;
                let (pitch,grain,voice,gain)=match cue {
                    AntSound::Alert=>(220.0+94.0*(p*3.1).sin()-44.0*p,15.0,0.42,0.86),
                    AntSound::Windup=>(158.0+76.0*p,28.0,0.22,0.69),
                    AntSound::Snap=>(135.0-60.0*p,45.0,0.11,1.0),
                    AntSound::Hurt=>(355.0-174.0*p,30.0,0.44,0.90),
                    AntSound::Death=>(192.0-117.0*p,17.0,0.45,0.94),
                    AntSound::Spit=>(155.0-94.0*p,43.0,0.34,0.86),
                    AntSound::SpitWindup=>(108.0+146.0*p,11.0+19.0*p,0.31,0.82),
                };
                vocal_phase+=(pitch*size+rasp*32.0)/RATE as f32;
                let voice_phase=vocal_phase*TAU;
                let throat=voice_phase.sin()*0.44+(voice_phase*2.0).sin()*0.31
                    +(voice_phase*3.0).sin()*0.16+(voice_phase*5.0).sin()*0.09;
                let chatter=0.50+0.50*(-7.0*(t*grain*size).fract()).exp();
                let click=if cue==AntSound::Snap {
                    (noise*0.48+bass*1.1)*(-88.0*t).exp()
                } else {0.0};
                let shell=if cue==AntSound::Death && t>0.23 {
                    (bass+rasp*0.4)*(-14.0*(t-0.23)).exp()*0.48
                } else {0.0};
                (throat*voice*chatter+rasp*0.62*chatter+bass*0.38+click+shell)*gain
            }
        };
        let fade=if sound==Sound::Mechanism { ((seconds-t)*75.0).clamp(0.0,1.0) } else {ending};
        (sample*attack*fade*23000.0) as i16
    }).collect()
}

pub fn samples(sound:Sound)->&'static [i16] {
    static CLIPS:[OnceLock<Vec<i16>>;22]=[const {OnceLock::new()};22];
    CLIPS[sound.index()].get_or_init(||synth(sound))
}

pub fn mix(destination:&mut [i16],sounds:impl IntoIterator<Item=Sound>) {
    for sound in sounds {
        for (dst,sample) in destination.iter_mut().zip(samples(sound)) {
            *dst=dst.saturating_add(*sample);
        }
    }
}

static MUSIC_ENABLED:AtomicBool=AtomicBool::new(true);
static MASTER_VOLUME:AtomicU8=AtomicU8::new(100);
static MUSIC_VOLUME:AtomicU8=AtomicU8::new(100);

pub fn set_volumes(master:u8,music:u8) {
    MASTER_VOLUME.store(master,Ordering::Relaxed);
    MUSIC_VOLUME.store(music,Ordering::Relaxed);
}

static LEVEL_SCORE:AtomicU8=AtomicU8::new(0);

pub fn toggle_music() { MUSIC_ENABLED.fetch_xor(true,Ordering::Relaxed); }
pub fn select_music(track:Track) { LEVEL_SCORE.store(track as u8,Ordering::Relaxed); }

struct MusicMix { position:usize, effect_peak:i32, level:i32 }

impl MusicMix {
    fn new()->Self { Self{position:0,effect_peak:0,level:0} }

    fn sample(&mut self,score:&[i16],effects:i32,music_volume:i32)->i16 {
        self.effect_peak=(self.effect_peak-4).max(effects.abs());
        let target=(256-(self.effect_peak/104).min(100))*music_volume/100;
        self.level+=(target-self.level).clamp(-1,1);
        let background=i32::from(score[self.position])*self.level/256;
        self.position+=1;
        if self.position==score.len() { self.position=0; }
        let sum=effects+background;
        let knee=24_000;
        let headroom=i16::MAX as i32-knee;
        let over=(sum.abs()-knee).max(0);
        let magnitude=sum.abs().min(knee) + ((i64::from(over)*i64::from(headroom))
            / i64::from(over+headroom)) as i32;
        (sum.signum()*magnitude) as i16
    }
}

pub fn mix_music(track:&mut [i16],music_track:Track) {
    let score=music::samples(music_track);
    let mut mixer=MusicMix::new();
    for sample in track { *sample=mixer.sample(score,i32::from(*sample),100); }
}

static DROPPED_EFFECTS:AtomicU32=AtomicU32::new(0);

pub fn play(primary:Option<Sound>,ant:Option<Sound>) {
    use std::sync::{Mutex,mpsc::{sync_channel,SyncSender,TrySendError}};
    static OUTPUT:Mutex<Option<SyncSender<Sound>>>=Mutex::new(None);
    let Ok(mut output)=OUTPUT.lock() else { return; };
    let open=|| {
        let (sender,receiver)=sync_channel(64);
        std::thread::spawn(move || playback(receiver));
        sender
    };
    let sender=output.get_or_insert_with(open);
    for sound in primary.into_iter().chain(ant) {
        match sender.try_send(sound) {
            Ok(())=>{},
            Err(TrySendError::Full(_))=>{ DROPPED_EFFECTS.fetch_add(1,Ordering::Relaxed); },
            Err(TrySendError::Disconnected(sound))=>{
                audio_status("Audio worker stopped. Restarting output.");
                *sender=open();
                if sender.try_send(sound).is_err() {DROPPED_EFFECTS.fetch_add(1,Ordering::Relaxed);}
            },
        }
    }
}

fn audio_status(message: &str) {
    eprintln!("Audio: {message}");
    if let Ok(profile)=crate::checkpoint::Checkpoint::path() {
        let _=crate::file_store::write(&profile.with_file_name("audio-status.txt"),message.as_bytes());
    }
}

const FRAMES:usize=384;
const BLOCKS:usize=4;
const HEADER_BYTES:u32=std::mem::size_of::<WaveHeader>() as u32;
type Blocks = [UnsafeCell<[i16; FRAMES]>; BLOCKS];
type Headers = [UnsafeCell<WaveHeader>; BLOCKS];

fn wave_result(result: u32, operation: &str) -> io::Result<()> {
    if result == 0 { Ok(()) } else { Err(io::Error::other(format!("{operation} (WinMM {result})"))) }
}

struct AudioDevice {
    device:usize,
    event:*mut c_void,
    blocks:Box<Blocks>,
    headers:Box<Headers>,
    prepared:usize,
}

impl AudioDevice {
    fn open()->io::Result<Self> {
        let event=unsafe {CreateEventW(std::ptr::null_mut(),1,0,std::ptr::null())};
        if event.is_null() {return Err(io::Error::last_os_error());}
        let format=WaveFormat{tag:1,channels:1,rate:RATE as u32,bytes_per_second:(RATE*2) as u32,
            block_align:2,bits_per_sample:16,extra_size:0};
        let mut device=0;
        const CALLBACK_EVENT:u32=0x50000;
        if let Err(failure)=wave_result(unsafe {waveOutOpen(&mut device,u32::MAX,&format,event as usize,0,CALLBACK_EVENT)},
            "Could not open the default output") {
            unsafe {CloseHandle(event);}
            return Err(failure);
        }
        let blocks=Box::new(std::array::from_fn(|_|UnsafeCell::new([0;FRAMES])));
        let headers=Box::new(std::array::from_fn(|i| UnsafeCell::new(WaveHeader{
            data:blocks[i].get().cast(),bytes:(FRAMES*2) as u32,recorded:0,user:0,
            flags:0,loops:0,next:std::ptr::null_mut(),reserved:0,
        })));
        let mut output=Self{device,event,blocks,headers,prepared:0};
        for header in output.headers.iter_mut() {
            wave_result(unsafe {waveOutPrepareHeader(device,header.get(),HEADER_BYTES)},"Could not prepare an audio buffer")?;
            output.prepared+=1;
        }
        Ok(output)
    }

    fn wait(&self,index:usize)->io::Result<()> {
        use std::{ptr::addr_of,time::{Duration,Instant}};
        const DONE:u32=1;
        let deadline=Instant::now()+Duration::from_secs(1);
        loop {
            // Reset before inspecting WHDR_DONE so a later completion signals the event.
            if unsafe {ResetEvent(self.event)}==0 {return Err(io::Error::last_os_error());}
            let header=self.headers[index].get();
            if unsafe {addr_of!((*header).flags).read_volatile()} & DONE!=0 {return Ok(());}
            let remaining=deadline.saturating_duration_since(Instant::now()).as_millis() as u32;
            match unsafe {WaitForSingleObject(self.event,remaining)} {
                0 if remaining>0=>{},
                0 | 0x102=>return Err(io::Error::new(io::ErrorKind::TimedOut,"Output stopped returning audio buffers")),
                _=>return Err(io::Error::last_os_error()),
            }
        }
    }

    fn queue(&mut self,index:usize)->io::Result<()> {
        wave_result(unsafe {waveOutWrite(self.device,self.headers[index].get(),HEADER_BYTES)},
            "Could not submit an audio buffer")
    }
}

impl Drop for AudioDevice {
    fn drop(&mut self) {
        unsafe {
            waveOutReset(self.device);
            for header in &mut self.headers[..self.prepared] {
                waveOutUnprepareHeader(self.device,header.get(),HEADER_BYTES);
            }
            if waveOutClose(self.device)==0 {
                CloseHandle(self.event);
            } else {
                // A failed driver may still own these addresses and signal this event.
                // Keep that memory alive and let Windows reclaim it when the process exits.
                let buffers=std::mem::replace(&mut self.blocks,Box::new(std::array::from_fn(|_|UnsafeCell::new([0;FRAMES]))));
                let headers=std::mem::replace(&mut self.headers,Box::new(std::array::from_fn(|_|UnsafeCell::new(std::mem::zeroed()))));
                std::mem::forget(buffers);
                std::mem::forget(headers);
            }
        }
    }
}

fn playback(receiver:std::sync::mpsc::Receiver<Sound>) {
    use std::{sync::mpsc::RecvTimeoutError,time::{Duration,Instant}};
    for sound in [Sound::Click,Sound::Lash,Sound::Pulse,Sound::Mechanism,
                  Sound::RivetShot,Sound::RivetRack,Sound::Aardvark(false),Sound::Aardvark(true)] {
        samples(sound);
    }
    for cue in [AntSound::Alert,AntSound::Windup,AntSound::Snap,AntSound::Hurt,
                AntSound::Death,AntSound::Spit,AntSound::SpitWindup] {
        samples(Sound::Ant(cue,false));
        samples(Sound::Ant(cue,true));
    }
    let scores=[Track::Burrow,Track::Foundry,Track::Roots,Track::Relay].map(music::samples);
    let mut previous=String::new();
    loop {
        let result=AudioDevice::open().and_then(|mut output| {
            audio_status("Default audio output active.");
            previous.clear();
            stream(&receiver,&scores,&mut output)
        });
        let Err(failure)=result else {return;};
        let message=format!("{failure}. Retrying the default output.");
        if message!=previous {
            audio_status(&message);
            previous=message;
        }
        // Avoid playing old combat effects after getting a device back.
        let retry=Instant::now()+Duration::from_secs(1);
        while let Some(remaining)=retry.checked_duration_since(Instant::now()) {
            match receiver.recv_timeout(remaining) {
                Ok(_)=>{DROPPED_EFFECTS.fetch_add(1,Ordering::Relaxed);},
                Err(RecvTimeoutError::Timeout)=>break,
                Err(RecvTimeoutError::Disconnected)=>return,
            }
        }
    }
}

fn stream(receiver:&std::sync::mpsc::Receiver<Sound>,scores:&[&[i16];4],output:&mut AudioDevice)->io::Result<()> {
    use std::{sync::mpsc::TryRecvError,time::{Duration,Instant}};
    let mut voices=Vec::<(&[i16],usize)>::new();
    let mut queued=[false;BLOCKS];
    let mut index=0;
    let mut music_track=Track::Burrow;
    let mut music=MusicMix::new();
    let mut master_gain=256;
    let mut last_status=Instant::now()-Duration::from_secs(5);
    loop {
        if queued[index] {output.wait(index)?;}
        for _ in 0..32 {
            match receiver.try_recv() {
                Ok(sound)=>voices.push((samples(sound),0)),
                Err(TryRecvError::Empty)=>break,
                Err(TryRecvError::Disconnected)=>return Ok(()),
            }
        }
        let requested=match LEVEL_SCORE.load(Ordering::Relaxed) {1=>Track::Foundry,2=>Track::Roots,3=>Track::Relay,_=>Track::Burrow};
        if requested!=music_track && music.level==0 {
            music_track=requested;
            music.position=0;
        }
        let enabled=MUSIC_ENABLED.load(Ordering::Relaxed) && requested==music_track;
        let score=scores[music_track as usize];
        let volume=if enabled {i32::from(MUSIC_VOLUME.load(Ordering::Relaxed))} else {0};
        let master_target=i32::from(MASTER_VOLUME.load(Ordering::Relaxed))*256/100;
        // The driver has returned this buffer (or it has never been queued).
        for sample in unsafe {&mut *output.blocks[index].get()} {
            let mut sum=0;
            for (clip,offset) in &mut voices {
                if let Some(value)=clip.get(*offset) {
                    sum+=i32::from(*value);
                    *offset+=1;
                }
            }
            master_gain+=(master_target-master_gain).clamp(-1,1);
            *sample=(i32::from(music.sample(score,sum,volume))*master_gain/256) as i16;
        }
        voices.retain(|(clip,offset)| *offset<clip.len());
        output.queue(index)?;
        queued[index]=true;
        index=(index+1)%BLOCKS;
        if last_status.elapsed()>=Duration::from_secs(5) {
            let dropped=DROPPED_EFFECTS.swap(0,Ordering::Relaxed);
            if dropped>0 {audio_status(&format!("Output active. Skipped {dropped} stale or excess sound effects."));}
            last_status=Instant::now();
        }
    }
}

pub fn check_device()->io::Result<()> {
    let mut output=AudioDevice::open()?;
    output.queue(0)?;
    output.wait(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loud_overlaps_have_headroom_without_flat_clipping() {
        let mut mixer=MusicMix::new();
        let sample=|mixer:&mut MusicMix,effect| mixer.sample(&[0],effect,0);
        assert_eq!(sample(&mut mixer,18_000),18_000);
        let loud=sample(&mut mixer,42_000);
        let louder=sample(&mut mixer,64_000);
        assert!(24_000<loud && loud<louder && louder<i16::MAX);
        assert_eq!(sample(&mut mixer,-64_000),-louder);
    }
}
