use super::*;

pub const PULSE_TIME:f32=0.24;
pub const TONGUE_TIME:f32=0.28;

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum RiveterFrame { Aim, Lift, SlideForward, SlideBack }

const PISTOL_KICKS:[f32;3]=[0.0,23.0,9.0];
const RIVETER_FRAMES:[RiveterFrame;4]=[
    RiveterFrame::Aim,RiveterFrame::Lift,RiveterFrame::SlideForward,RiveterFrame::SlideBack,
];
const PISTOL_STEPS:&[(f32,usize)]=&[(0.10,0),(0.37,1),(0.70,2),(1.0,1)];
// Use the original reference's relative hold lengths after the shot,
// scaled to this game's own reload duration.
const RIVETER_STEPS:&[(f32,usize)]=&[
    (7.0/41.0,0),(12.0/41.0,1),(17.0/41.0,2),(21.0/41.0,3),
    (26.0/41.0,2),(31.0/41.0,1),(1.0,0),
];
pub const RIVETER_REAR_STOP:f32=17.0/41.0;
const TONGUE_STEPS:&[(f32,usize)]=&[(0.16,0),(0.35,1),(0.58,2),(0.78,1),(1.0,0)];

fn phase(remaining:f32,total:f32)->f32 { (1.0-remaining/total).clamp(0.0,1.0) }

fn index(progress:f32,steps:&[(f32,usize)])->usize {
    steps.iter().find(|&&(end,_)| progress<end).map_or(0,|&(_,pose)|pose)
}

pub fn pistol(remaining:f32)->(f32,bool) {
    let progress=phase(remaining,PULSE_TIME);
    (PISTOL_KICKS[index(progress,PISTOL_STEPS)],remaining>0.0 && progress<0.24)
}

pub fn riveter(remaining:f32)->(RiveterFrame,u8) {
    let progress=phase(remaining,foundry::LOAD_TIME);
    let flash=if progress<4.0/41.0 {1} else if progress<7.0/41.0 {2} else {0};
    (RIVETER_FRAMES[index(progress,RIVETER_STEPS)],flash)
}

// Muzzle relative to the center of the screen and the top edge of the HUD.
// The return stroke retraces the lift without a cut in position or scale.
pub fn riveter_motion(remaining:f32)->[f32;3] {
    const KEYS:[(f32,[f32;3]);8]=[
        (0.00,[23.0,-155.0,270.0]),
        (0.07,[19.0,-186.0,281.0]),
        (0.14,[12.0,-174.0,286.0]),
        (0.23,[-123.0,-248.0,426.0]),
        (0.36,[-286.0,-357.0,529.0]),
        (0.47,[-300.0,-346.0,541.0]),
        (0.60,[-281.0,-354.0,529.0]),
        (0.81,[23.0,-155.0,270.0]),
    ];
    let progress=phase(remaining,foundry::LOAD_TIME);
    for pair in KEYS.windows(2) {
        let [(start,from),(end,to)]=[pair[0],pair[1]];
        if progress<=end {
            let t=(progress-start)/(end-start);
            let eased=t*t*(3.0-2.0*t);
            return std::array::from_fn(|i|from[i]+(to[i]-from[i])*eased);
        }
    }
    KEYS[0].1
}

pub fn tongue(remaining:f32)->f32 {
    if remaining<=0.0 { return 0.0; }
    [0.24,0.64,1.0][index(phase(remaining,TONGUE_TIME),TONGUE_STEPS)]
}

pub fn check()->Result<(),String> {
    let visited=|steps:&[(f32,usize)]| (0..100)
        .fold(0u32,|mask,i|mask|(1<<index((i as f32+0.5)/100.0,steps)));
    if visited(PISTOL_STEPS)!=0b111 || visited(RIVETER_STEPS)!=0b1111
        || visited(TONGUE_STEPS)!=0b111 || pistol(0.0).1 || riveter(0.0).1!=0
        || riveter(foundry::LOAD_TIME).1!=1 || riveter(foundry::LOAD_TIME*0.88).1!=2 {
        return Err("The weapon frame or flash count changed".into());
    }
    let cycle=[0.0,0.22,0.35,0.46,0.58,0.71,0.86]
        .map(|progress|riveter(foundry::LOAD_TIME*(1.0-progress)).0);
    use RiveterFrame::*;
    if cycle!=[Aim,Lift,SlideForward,SlideBack,SlideForward,Lift,Aim] {
        return Err("The riveter cycle does not lift before the pump stroke".into());
    }
    println!("Verified unique poses: pistol 3 + 1 flash, riveter 4 + 2 flashes, tongue 3");
    Ok(())
}
