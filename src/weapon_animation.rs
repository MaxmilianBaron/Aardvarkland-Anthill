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

const RIVETER_PUMP_READY:usize=17;
const RIVETER_PUMP_END:usize=37;

pub fn riveter_view(remaining:f32)->(usize,u8,f32,f32) {
    const READY_DROP:f32=3.0;
    if remaining<=0.0 {
        return (0,0,READY_DROP,0.0);
    }
    let progress=phase(remaining,RIVETER_RELOAD_TIME);
    let (_,flash)=riveter(remaining);
    // Both the ready pose and pump stroke share the same fixed assembly.
    // Raise and lower it as one piece while the supporting paw cycles.
    const RECOIL_END:f32=0.20;
    const PUMP_START:f32=0.305;
    const PUMP_END:f32=0.69;
    let ease=|start:f32,end:f32| {
        let t=((progress-start)/(end-start)).clamp(0.0,1.0);
        t*t*(3.0-2.0*t)
    };
    if progress<RECOIL_END {
        let recoil=ease(0.0,0.045)-ease(0.045,RECOIL_END);
        return (RIVETER_PUMP_READY,flash,READY_DROP,recoil);
    }
    if progress<PUMP_START {
        return (0,0,READY_DROP,0.0);
    }
    if progress<PUMP_END {
        let pose=(progress*(RIVETER_FRAME_COUNT-1) as f32).round() as usize;
        let lift=ease(PUMP_START,0.38)-ease(0.62,PUMP_END);
        return (pose.clamp(RIVETER_PUMP_READY,RIVETER_PUMP_END),0,READY_DROP-3.0*lift,0.0);
    }
    (0,0,READY_DROP,0.0)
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
        || riveter(RIVETER_RELOAD_TIME).1!=1 || riveter(RIVETER_RELOAD_TIME*0.88).1!=2
        || riveter_view(0.0)!=(0,0,3.0,0.0) {
        return Err("The weapon frame or flash count changed".into());
    }
    for frame in 0..RIVETER_FRAME_COUNT {
        let remaining=RIVETER_RELOAD_TIME*(1.0-frame as f32/(RIVETER_FRAME_COUNT-1) as f32);
        if riveter(remaining).0!=frame {
            return Err(format!("Riveter animation skipped frame {frame}"));
        }
    }
    for step in 0..=100 {
        let remaining=RIVETER_RELOAD_TIME*(1.0-step as f32/100.0);
        let (pose,flash,_,_)=riveter_view(remaining);
        if flash!=0 && pose!=RIVETER_PUMP_READY {
            return Err("Riveter flash changed the silhouette".into());
        }
    }
    let view_at=|progress:f32| riveter_view(RIVETER_RELOAD_TIME*(1.0-progress));
    if view_at(0.05).3<0.9 || view_at(0.25)!=(0,0,3.0,0.0)
        || view_at(0.48).0<=RIVETER_PUMP_READY || view_at(0.48).3!=0.0 {
        return Err("Riveter must settle after recoil before cycling the pump".into());
    }
    println!("Verified Riveter atlas indexing and rigid firing pose");
    Ok(())
}
