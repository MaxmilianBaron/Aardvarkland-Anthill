use super::*;
use std::f32::consts::FRAC_PI_2;

pub const FLINCH_TIME:f32=0.15;

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
enum Pose { Idle(usize), Walk(usize), Windup, Release, Recover, Hurt(usize), Fall(usize) }

fn pose(ant:&Ant,time:f32)->Pose {
    if ant.hp==0 {
        return Pose::Fall(((ant.fall/0.085) as usize).min(5));
    }
    if ant.windup>0.0 { return Pose::Windup; }
    if ant.charge>0.0 || (ant.spitter && ant.recovery>1.17) { return Pose::Release; }
    if ant.flinch>0.0 { return Pose::Hurt(usize::from(ant.flinch<0.074)); }
    if ant.recovery>0.66 { return Pose::Recover; }
    if ant.moving { return Pose::Walk((ant.step/FRAC_PI_2) as usize%4); }
    Pose::Idle(((time*2.7+ant.pos.x*0.63+ant.pos.y*0.41) as usize)%2)
}

pub struct SpritePose {
    pub pixels:&'static [u8],
    pub tile:usize,
    pub height:f32,
    pub cutoff:u8,
    leg_lift:i32,
    recoil:i32,
    facing:usize,
}

impl SpritePose {
    pub fn new(ant:&Ant,facing:usize,time:f32)->Self {
        let pose=pose(ant,time);
        let attack=match pose { Pose::Windup=>1,Pose::Release=>2,Pose::Recover=>3,_=>0 };
        let species=ant.species();
        let landed=matches!(pose,Pose::Fall(3..=5));
        let side_attack=attack!=0 && facing!=0 && facing!=3 && species<3 && !matches!(pose,Pose::Recover);
        let (pixels,tile)=if landed {
            (ant_models::CORPSES.as_slice(),species)
        } else if side_attack {
            (ant_models::SIDE_ATTACK.as_slice(),species)
        } else {
            let frame=if attack!=0 && facing==0 && !matches!(pose,Pose::Recover) {4} else {facing};
            (ant_models::ATLAS.as_slice(),species*5+frame)
        };
        let cutoff=110;
        let height=match pose {
            Pose::Fall(n)=>[0.84,0.70,0.57,0.49,0.44,0.40][n],
            Pose::Idle(1)=>1.024,
            Pose::Walk(n)=>[0.985,1.015,0.985,1.015][n],
            Pose::Windup=>0.90,
            Pose::Release=>1.055,
            Pose::Recover=>0.955,
            Pose::Hurt(n)=>[0.93,0.98][n],
            _=>1.0,
        };
        let leg_lift=if let Pose::Walk(n)=pose {[12,5,-12,-5][n]} else {0};
        let recoil=match pose {
            Pose::Windup=>if ant.warden {-10} else {-5},
            Pose::Release if facing<=1=>if ant.spitter {1} else {-11},
            Pose::Recover=>6,
            Pose::Hurt(n)=>[13,5][n],
            Pose::Fall(0)=>9,
            Pose::Release if facing>=2=>-7,
            _=>0,
        };
        Self {pixels,tile,height,cutoff,leg_lift,recoil,facing}
    }

    pub fn sample(&self,x:usize,y:usize)->usize {
        if self.leg_lift==0 && self.recoil==0 {
            return ((self.tile*264+y)*288+x)*4;
        }
        let x=x as i32;
        let y=y as i32;
        // Alternate the legs below the thorax in groups. The upper shell keeps its shape.
        let front=self.facing==0 || self.facing==3;
        let lane=if front {y+if x>=144 {64} else {0}} else {x};
        let weight=((lane%128)-64).abs()-32;
        let outer=if front {(x-144).abs().min(115)} else {115};
        let gait=self.leg_lift*weight*(y-135).clamp(0,83)*outer/(32*83*115);
        let bend=self.recoil*(214-y).max(0)/214;
        let sx=(x+bend).clamp(0,287) as usize;
        let leg_shift=if front {0} else {gait*((y-119).clamp(0,100))/122};
        let sx=(sx as i32+leg_shift).clamp(0,287) as usize;
        let sy=(y+gait).clamp(0,263) as usize;
        ((self.tile*264+sy)*288+sx)*4
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn locomotion_reaction_and_corpse_have_distinct_phases() {
        let mut ant=Ant::new(point(0.0,0.0),false);
        assert_eq!([pose(&ant,0.0),pose(&ant,0.4)],[Pose::Idle(0),Pose::Idle(1)]);
        ant.moving=true;
        for i in 0..4 {
            ant.step=(i as f32+0.5)*FRAC_PI_2;
            assert_eq!(pose(&ant,0.0),Pose::Walk(i));
        }
        ant.flinch=FLINCH_TIME;
        assert_eq!(pose(&ant,0.0),Pose::Hurt(0));
        ant.charge=0.15;
        assert_eq!(pose(&ant,0.0),Pose::Release);
        ant.hp=0;
        for i in 0..6 {
            ant.fall=(i as f32+0.5)*0.085;
            assert_eq!(pose(&ant,0.0),Pose::Fall(i));
        }
        ant.fall=0.65;
        assert_eq!(pose(&ant,0.0),Pose::Fall(5));
    }
}
