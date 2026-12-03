use super::combat::{PULSE_TIME, RIVETER_RELOAD_TIME, TONGUE_TIME};

pub(super) const RIVETER_FRAME_COUNT:usize=56;
const TONGUE_STEPS:&[(f32,usize)]=&[(0.16,0),(0.35,1),(0.58,2),(0.78,1),(1.0,0)];

fn phase(remaining:f32,total:f32)->f32 { (1.0-remaining/total).clamp(0.0,1.0) }

fn index(progress:f32,steps:&[(f32,usize)])->usize {
    steps.iter().find(|&&(end,_)| progress<end).map_or(0,|&(_,pose)|pose)
}

pub fn pistol(remaining:f32)->(f32,bool) {
    let progress=phase(remaining,PULSE_TIME);
    let ease = |part:f32| {
        let t=part.clamp(0.0,1.0);
        t*t*(3.0-2.0*t)
    };
    let kick=20.0*(ease(progress/0.16)-ease((progress-0.18)/0.82));
    (kick,remaining>0.0 && progress<0.24)
}

pub fn riveter(remaining:f32)->(usize,u8) {
    let progress=phase(remaining,RIVETER_RELOAD_TIME);
    let flash=if progress<4.0/41.0 {1} else if progress<7.0/41.0 {2} else {0};
    let frame=(progress*(RIVETER_FRAME_COUNT-1) as f32).round() as usize;
    (frame,flash)
}

pub fn tongue(remaining:f32)->f32 {
    if remaining<=0.0 { return 0.0; }
    [0.24,0.64,1.0][index(phase(remaining,TONGUE_TIME),TONGUE_STEPS)]
}

pub fn check()->Result<(),String> {
    let visited=|steps:&[(f32,usize)]| (0..100)
        .fold(0u32,|mask,i|mask|(1<<index((i as f32+0.5)/100.0,steps)));
    if pistol(0.0)!=(0.0,false) || pistol(PULSE_TIME*0.84).0<19.0
        || visited(TONGUE_STEPS)!=0b111 || pistol(0.0).1 || riveter(0.0).1!=0
        || riveter(RIVETER_RELOAD_TIME).1!=1 || riveter(RIVETER_RELOAD_TIME*0.88).1!=2 {
        return Err("The weapon frame or flash count changed".into());
    }
    for frame in 0..RIVETER_FRAME_COUNT {
        let remaining=RIVETER_RELOAD_TIME*(1.0-frame as f32/(RIVETER_FRAME_COUNT-1) as f32);
        if riveter(remaining).0!=frame {
            return Err(format!("Riveter animation skipped frame {frame}"));
        }
    }
    println!("Verified all 56 Riveter samples and the weapon flash timing");
    Ok(())
}
