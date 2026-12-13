mod encounters;

use super::audio::{AntSound, AntVoice, Sound};
use super::combat::{death_slime, Acid, REGENT_ACID_DAMAGE, PLAYER_HURT_TIME, PORTRAIT_HURT_TIME};
#[cfg(test)]
use super::maps::Activation;
use super::world::{
    body_blocks, distance, point, route, solid, visible, walk_blocked, Map, Point,
    PLAYER_RADIUS, TileSet,
};
use super::Game;
use std::collections::VecDeque;

pub(super) const fn tougher(hp:u16)->u16 { (hp*5+2)/4 }
pub(super) const WORKER_HP: u16 = tougher(32);
pub(super) const GUARD_HP: u16 = tougher(60);
pub(super) const WORKER_BITE: u8 = 12;
pub(super) const GUARD_BITE: u8 = 20;
pub(super) const ATTACK_TIME_FACTOR: f32 = 0.8;
const SPIT_INTERVAL: f32 = 1.45 * ATTACK_TIME_FACTOR;
const SPIT_RECOVERY: f32 = 2.10 * ATTACK_TIME_FACTOR;
const BITE_RECOVERY: f32 = 1.35 * ATTACK_TIME_FACTOR;
pub(super) const REGENT_VOLLEY_WINDUP: f32 = 1.18 * ATTACK_TIME_FACTOR;
pub(super) const REGENT_LUNGE_WINDUP: f32 = 0.96 * ATTACK_TIME_FACTOR;
const REGENT_VOLLEY_RECOVERY: f32 = 1.72 * ATTACK_TIME_FACTOR;
pub(super) const BURROW_WARNING_TIME: f32 = 0.42;
pub(super) const BURROW_CLIMB_TIME: f32 = 1.24;
pub(super) const EMERGENCE_TIME: f32 = BURROW_WARNING_TIME + BURROW_CLIMB_TIME;
pub(super) const BURROW_INTERVAL: f32 = EMERGENCE_TIME + 0.75;
const WORKER_WALK_SPEED:f32=3.40;
const SIGHT_RANGE: f32 = 15.0;
pub(super) const ENCOUNTER_INTERVAL: f32 = 0.46;
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum EnemyTactics {
    Pursuit,
    Tactical,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum AntKind {
    Worker,
    Guard,
    Spitter,
    Warden,
    Regent,
}

#[derive(Clone)]
pub(super) struct Ant {
    kind: AntKind,
    pub(super) pos: Point,
    pub(super) hp: u16,
    pub(super) windup: f32,
    pub(super) recovery: f32,
    pub(super) patrol: bool,
    pub(super) dormant: bool,
    pub(super) shattered: bool,
    pub(super) death_slime: bool,
    pub(super) heading: f32,
    pub(super) step: f32,
    pub(super) moving: bool,
    pub(super) emergence: f32,
    pub(super) flinch: f32,
    pub(super) rivet_flinch: bool,
    pub(super) hit_visual: f32,
    pub(super) charge: f32,
    pub(super) fall: f32,
    pub(super) alerted: bool,
    pub(super) spit_target: Option<Point>,
    pub(super) last_seen: Option<Point>,
    pub(super) flank_step: Option<Point>,
    pub(super) combat_position: Option<Point>,
    rethink: f32,
    attack_cd: f32,
    pub(super) repath: f32,
    pub(super) interrupt_cooldown: f32,
}
impl Ant {
    pub(super) fn is_worker(&self) -> bool { self.kind == AntKind::Worker }
    pub(super) fn is_spitter(&self) -> bool { self.kind == AntKind::Spitter }
    pub(super) fn is_regent(&self) -> bool { self.kind == AntKind::Regent }
    pub(super) fn has_shell(&self) -> bool { matches!(self.kind, AntKind::Warden | AntKind::Regent) }

    pub(super) fn shell_braced(&self) -> bool {
        self.has_shell()
            && self.hp > 0
            && self.windup <= 0.0
            && self.charge <= 0.0
            && self.recovery <= 0.10
    }
    pub(super) fn new(pos: Point, kind: AntKind) -> Self {
        Self {
            kind,
            pos,
            hp: match kind {
                AntKind::Worker => WORKER_HP,
                AntKind::Guard | AntKind::Spitter => GUARD_HP,
                AntKind::Warden => tougher(90),
                AntKind::Regent => tougher(400),
            },
            windup: 0.0,
            recovery: 0.0,
            patrol: false,
            dormant: false,
            shattered: false,
            death_slime: false,
            heading: 1.75,
            step: 0.0,
            moving: false,
            emergence: 0.0,
            flinch: 0.0,
            rivet_flinch: false,
            hit_visual: 0.0,
            charge: 0.0,
            fall: 0.0,
            alerted: false,
            spit_target: None,
            last_seen: None,
            flank_step: None,
            combat_position: None,
            rethink: 0.0,
            attack_cd: 0.0,
            repath: 0.0,
            interrupt_cooldown: 0.0,
        }
    }
    pub(super) fn remains_family(&self) -> usize {
        if self.is_regent() { 4 } else { self.species() }
    }

    pub(super) fn voice(&self) -> AntVoice { AntVoice::ALL[self.remains_family()] }

    pub(super) fn species(&self) -> usize {
        match self.kind {
            AntKind::Worker => 0,
            AntKind::Guard => 1,
            AntKind::Spitter => 2,
            AntKind::Warden | AntKind::Regent => 3,
        }
    }
    pub(super) fn radius(&self) -> f32 {
        match self.kind {
            AntKind::Worker => 0.24,
            AntKind::Regent => 0.36,
            _ => 0.30,
        }
    }
    pub(super) fn attack_cooldown(&self) -> f32 {
        self.attack_cd
    }

    fn step_toward(
        &mut self,
        map: &Map,
        target: Point,
        dt: f32,
        core: bool,
        blocked: &impl Fn(Point, Point) -> bool,
    ) -> bool {
        let delta = point(target.x - self.pos.x, target.y - self.pos.y);
        let length = delta.x.hypot(delta.y);
        let speed = match self.kind {
            AntKind::Worker => WORKER_WALK_SPEED,
            AntKind::Guard | AntKind::Warden => 3.10,
            AntKind::Spitter => 2.45,
            AntKind::Regent => 2.55,
        };
        let fraction = (dt * speed / length.max(0.001)).min(1.0);
        let before = self.pos;
        walk_blocked(
            map,
            &mut self.pos,
            delta.x * fraction,
            delta.y * fraction,
            core,
            blocked,
        );
        if distance(before, self.pos) <= 0.001 {
            return false;
        }
        self.heading = (self.pos.y - before.y).atan2(self.pos.x - before.x);
        self.step += dt * 13.0;
        self.moving = true;
        true
    }

    fn leave_flank(&mut self) {
        self.combat_position = None;
        self.flank_step = None;
        self.repath = 0.0;
    }

    fn move_to_combat_position(
        &mut self,
        map: &Map,
        target: Point,
        dt: f32,
        core: bool,
        slot: usize,
        blocked: &impl Fn(Point, Point) -> bool,
        occupied: &impl Fn(Point) -> bool,
    ) -> bool {
        // The player may have left the original lane. Reconsider using only the
        // last observed position, without searching for a fresh path every tick.
        if self.rethink == 0.0 {
            if let Some(goal) = self.combat_position {
                let range = distance(goal, target);
                let useful = if self.is_spitter() { 1.8..8.25 } else { 0.8..3.25 };
                if !useful.contains(&range) || !visible(map,goal,target,core) || occupied(goal) {
                    self.leave_flank();
                } else {
                    self.rethink = 0.4;
                }
            }
        }
        if self.combat_position.is_none() && self.rethink == 0.0 {
            self.combat_position = combat_position(map, self.pos, target, core, self.is_spitter(), slot,occupied);
            self.rethink = 1.20;
            self.flank_step = None;
            self.repath = 0.0;
        }
        let Some(destination) = self.combat_position else {
            return false;
        };
        if distance(self.pos, destination) < 0.20 {
            self.leave_flank();
            self.rethink = 1.35;
            return false;
        }
        if self.flank_step.is_none() && self.repath == 0.0 {
            self.flank_step = next_open_step(map,self.pos,destination,core,blocked);
            self.repath = 0.20;
        }
        let Some(waypoint)=self.flank_step else {return false;};
        let moving = self.step_toward(map, waypoint, dt, core, blocked);
        if distance(self.pos, waypoint) < 0.04 || !moving {
            self.flank_step = None;
            if !moving && waypoint == destination {
                self.combat_position = None;
            }
        }
        moving
    }
}

fn next_open_step(map:&Map,from:Point,target:Point,core:bool,blocked:&impl Fn(Point,Point)->bool)->Option<Point> {
    let obstructed=|a:Point,b:Point| {
        let mid=point((a.x+b.x)*0.5,(a.y+b.y)*0.5);
        blocked(a,mid) || blocked(mid,b)
    };
    if (from.x.floor(),from.y.floor())==(target.x.floor(),target.y.floor()) {
        return (!obstructed(from,target)).then_some(target);
    }
    let path=route(map,from,target,core);
    let first=*path.first()?;
    if !obstructed(from,first) {return Some(first);}
    // Rejoin the static route beyond a blocking body. Keep this local to the congestion.
    let mut visited=TileSet::empty();
    visited.insert(from.x as i32,from.y as i32);
    let mut queue=VecDeque::from([(from,None,0)]);
    while let Some((at,initial,steps))=queue.pop_front() {
        if steps==7 {continue;}
        let (x,y)=(at.x as i32,at.y as i32);
        for (nx,ny) in [(x+1,y),(x-1,y),(x,y+1),(x,y-1)] {
            let next=point(nx as f32+0.5,ny as f32+0.5);
            if solid(map,nx,ny,core) || visited.contains(nx,ny)
                || !map.legal_step(at,next) || obstructed(at,next) {continue;}
            let step=initial.unwrap_or(next);
            if path.iter().take(7).any(|&waypoint|waypoint==next) {return Some(step);}
            visited.insert(nx,ny);
            queue.push_back((next,Some(step),steps+1));
        }
    }
    None
}

// Commit to a point at the start of the tell. Only lead visible lateral movement,
// never a hidden destination or a runner who has already changed direction.
fn spit_aim(map: &Map, from: Point, player: Point, velocity: Point, core: bool) -> Point {
    let d = distance(from, player).max(0.01);
    let tangent = point((from.y - player.y) / d, (player.x - from.x) / d);
    let lateral = velocity.x * tangent.x + velocity.y * tangent.y;
    let lead = (lateral * 0.19).clamp(-0.74, 0.74);
    let aim = point(player.x + tangent.x * lead, player.y + tangent.y * lead);
    if lead.abs() > 0.08 && crate::clear(map, aim, core) && map.legal_step(player, aim)
        && visible(map, from, aim, core) && visible(map, player, aim, core)
    { aim } else { player }
}

fn blocks_volley(from: Point, target: Point, ally: &Ant) -> bool {
    if ally.emergence > 0.0 { return false; }
    let dx = target.x - from.x;
    let dy = target.y - from.y;
    let ax = ally.pos.x - from.x;
    let ay = ally.pos.y - from.y;
    let along = ax * dx + ay * dy;
    let length2 = dx * dx + dy * dy;
    along > 0.0 && along < length2 && (ax * dy - ay * dx).powi(2) < (ally.radius() + 0.09).powi(2) * length2
}

fn combat_position(
    map: &Map,
    from: Point,
    target: Point,
    core: bool,
    spitter: bool,
    slot: usize,
    occupied: &impl Fn(Point) -> bool,
) -> Option<Point> {
    let start = (from.x as i32, from.y as i32);
    let mut seen = TileSet::empty();
    seen.insert(start.0, start.1);
    let mut queue = VecDeque::from([(start, 0)]);
    let facing = point(target.x - from.x, target.y - from.y);
    let distance_to_target = facing.x.hypot(facing.y).max(0.1);
    let preference = if (slot ^ (slot >> 1)) & 1 == 0 {
        1.0
    } else {
        -1.0
    };
    let mut best = None::<(f32, Point)>;
    while let Some(((x, y), steps)) = queue.pop_front() {
        let candidate = point(x as f32 + 0.5, y as f32 + 0.5);
        let range = distance(candidate, target);
        let lateral = ((candidate.x - from.x) * facing.y - (candidate.y - from.y) * facing.x)
            / distance_to_target;
        let range_ok = if spitter {
            (2.85..5.75).contains(&range)
        } else {
            (1.05..2.85).contains(&range)
        };
        if steps > 0 && range_ok && lateral.abs() >= 0.68 && visible(map, candidate, target, core) && !occupied(candidate) {
            let ideal = if spitter { 4.2 } else { 1.65 };
            let score =
                lateral.abs().min(2.6) * 0.82 - (range - ideal).abs() * 0.8 - steps as f32 * 0.30
                    + lateral.signum() * preference * 0.45;
            if best.is_none_or(|(old, _)| score > old) {
                best = Some((score, candidate));
            }
        }
        if steps == 11 {
            continue;
        }
        for (nx, ny) in [(x + 1, y), (x - 1, y), (x, y + 1), (x, y - 1)] {
            if solid(map, nx, ny, core) || !map.legal_step(candidate,point(nx as f32 + 0.5,ny as f32 + 0.5))
            {
                continue;
            }
            if seen.insert(nx, ny) {
                queue.push_back(((nx, ny), steps + 1));
            }
        }
    }
    best.map(|(_, position)| position)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::simulation::{InputFrame, STEP};
    use crate::{Chapter, Tool};

    fn test_rooms()->Map {
        use crate::world::{Geometry,H,W};
        static FLAT:Geometry=Geometry::flat();
        let mut cells=[[b'#';W];H];
        for row in &mut cells[4..=8] {row[3..=17].fill(b'.');}
        Map::new(cells,&FLAT)
    }

    #[test]
    fn gunfire_around_a_corner_wakes_a_listener_but_cannot_cross_a_sealed_room() {
        let mut map=test_rooms();
        for row in &mut map[4..=7] {row[7]=b'#';}
        for row in &mut map[4..=8] {row[10]=b'#';}
        let mut g=Chapter::FOUNDRY.begin(None);
        for ant in &mut g.ants {ant.hp=0;}
        g.pos=point(6.5,6.5);
        g.angle=std::f32::consts::PI;
        g.ants[0]=Ant::new(point(8.5,6.5), AntKind::Worker);
        g.ants[1]=Ant::new(point(11.5,6.5), AntKind::Worker);
        assert!(!visible(&map,g.pos,g.ants[0].pos,false));
        g.attack(&map);
        assert_eq!(g.ants[0].last_seen,Some(g.pos));
        assert!(!g.ants[1].alerted);
        assert_eq!(g.ants[0].hp,WORKER_HP);
    }

    #[test]
    fn one_shot_alerts_patrols_in_order_across_open_passages_only() {
        let mut map=test_rooms();
        for row in &mut map[4..=7] {row[7]=b'#';}
        for row in &mut map[4..=8] {row[10]=b'#';}
        map[6][10]=b'G';
        let mut game=Chapter::FOUNDRY.begin(None);
        for ant in &mut game.ants {ant.hp=0;}
        game.pos=point(6.5,6.5);
        game.angle=std::f32::consts::PI;
        for (index,x) in [8.5,9.5,11.5].into_iter().enumerate() {
            game.ants[index]=Ant::new(point(x,6.5), AntKind::Spitter);
            game.ants[index].dormant=true;
            game.active_ants[index]=true;
        }
        game.attack(&map);
        game.tick_enemies(&map,STEP);
        assert!(game.ants[0].alerted && game.ants[1].dormant);
        assert_eq!(game.ants[1].last_seen,Some(game.pos));
        assert_eq!(game.ants[2].last_seen,None);
        for _ in 0..(ENCOUNTER_INTERVAL/STEP).ceil() as usize {game.tick_enemies(&map,STEP);}
        assert!(game.ants[1].alerted && game.ants[2].dormant);
        game.core=true;
        game.hear_player(&map,10);
        assert_eq!(game.ants[2].last_seen,Some(game.pos));
    }

    #[test]
    fn moving_targets_can_dodge_a_locked_volley_and_walls_limit_the_lead() {
        let mut map = test_rooms();
        let shooter = point(4.5, 6.5);
        let player = point(10.5, 6.5);
        let aim = spit_aim(&map, shooter, player, point(0., 5.), false);
        assert!(aim.y > 7.0 && aim.y < 7.3);
        assert_eq!(spit_aim(&map, shooter, player, point(5., 0.), false), player);
        map[7][10] = b'#';
        assert_eq!(spit_aim(&map, shooter, player, point(0., 5.), false), player);
    }

    #[test]
    fn screened_spitter_changes_lane_and_yields_after_its_volley() {
        let map = test_rooms();
        let mut g = Chapter::FOUNDRY.begin(None);
        for ant in &mut g.ants { ant.hp = 0; }
        g.pos = point(11.5, 6.5);
        g.ants[0] = Ant::new(point(5.5, 6.5), AntKind::Spitter);
        g.ants[1] = Ant::new(point(8.5, 6.5), AntKind::Guard);
        g.active_ants[..2].fill(true);
        g.tick_enemies(&map, STEP);
        assert!(g.ants[0].spit_target.is_none() && g.ants[0].combat_position.is_some());
        g.ants[1].hp = 0;
        g.ants[0].pos = point(9., 6.5);
        g.ants[0].attack_cd = 1.;
        g.ants[0].recovery = 0.8;
        g.tick_enemies(&map, STEP);
        assert!(g.ants[0].pos.x < 9. && g.ants[0].moving);
    }

    #[test]
    fn waiting_spitter_takes_a_side_lane_then_commits_to_its_tell() {
        let map = test_rooms();
        let mut game = Chapter::FOUNDRY.begin(None);
        for ant in &mut game.ants { ant.hp=0; }
        game.pos=point(10.5,6.5);
        for (i,y) in [5.5,7.5].into_iter().enumerate() {
            game.ants[i]=Ant::new(point(5.5,y),AntKind::Spitter);
            game.active_ants[i]=true;
        }
        game.tick_enemies(&map,STEP);
        assert_eq!(game.ants[0].spit_target,Some(game.pos));
        assert!(game.ants[1].moving && game.ants[1].combat_position.is_some());
        assert_eq!(game.ants[1].spit_target,None);
        let initial=game.pos;
        game.pos.y=7.5;
        game.tick_enemies(&map,STEP);
        assert_eq!(game.ants[0].spit_target,Some(initial));
        game.spit_cd=0.0;
        game.tick_enemies(&map,STEP);
        assert_eq!(game.ants[1].spit_target,Some(game.pos));
        assert!(game.ants[1].combat_position.is_none() && !game.ants[1].moving);
    }

    #[test]
    fn a_close_encounter_supersedes_a_stale_detour() {
        let map = test_rooms();
        let mut game = Chapter::FOUNDRY.begin(None);
        for ant in &mut game.ants { ant.hp=0; }
        game.pos=point(6.5,6.5);
        game.ants[0]=Ant::new(point(7.5,6.5), AntKind::Worker);
        game.active_ants[0]=true;
        game.ants[0].combat_position=Some(point(11.5,5.5));
        game.ants[0].flank_step=Some(point(8.5,6.5));
        game.tick_enemies(&map,STEP);
        let ant=&game.ants[0];
        assert!(ant.windup>0.0 && !ant.moving);
        assert!(ant.combat_position.is_none() && ant.flank_step.is_none());
    }

    #[test]
    fn distant_visible_enemy_notices_the_player_before_firing_range() {
        let map=test_rooms();
        let mut g=Chapter::FOUNDRY.begin(None);
        for ant in &mut g.ants {ant.hp=0;}
        g.pos=point(4.5,6.5);
        g.ants[0]=Ant::new(point(15.5,6.5), AntKind::Spitter);
        g.tick_enemies(&map,STEP);
        assert!(g.ants[0].alerted && g.ants[0].moving);
        assert_eq!(g.ants[0].windup,0.0);
    }

    #[test]
    fn regent_volley_and_lunge_use_the_boss_damage_with_its_authored_patrol_flag() {
        let map=test_rooms();
        let chapter=Chapter::SPILLWAY;
        let mut g=chapter.begin(None);
        let boss=g.ants.iter().position(|ant|ant.is_regent()).unwrap();
        for (i,ant) in g.ants.iter_mut().enumerate() {if i!=boss {ant.hp=0;}}
        let pos=point(6.5,6.5);
        assert_eq!(g.ants[boss].hp,500);
        assert!(g.ants[boss].patrol);
        g.ants[boss].pos=pos;
        g.ants[boss].dormant=false;
        g.ants[boss].heading=0.0;
        g.ants[boss].windup=STEP;
        g.pos=point(11.5,6.5);
        g.ants[boss].spit_target=Some(g.pos);
        g.tick_enemies(&map,STEP);
        assert_eq!(g.acid.len(),3);
        let volley=std::mem::take(&mut g.acid);
        for acid in volley {
            let speed=acid.velocity.x.hypot(acid.velocity.y);
            g.pos=point(acid.pos.x+acid.velocity.x/speed,acid.pos.y+acid.velocity.y/speed);
            g.loadout.hp=100;
            g.loadout.armor=0;
            g.acid=vec![acid];
            for _ in 0..24 {g.tick_combat_effects(&map,STEP,0.0);}
            assert_eq!(g.loadout.hp,100-REGENT_ACID_DAMAGE);
        }
        g.loadout.hp=100;
        g.pos=point(pos.x+0.80,pos.y);
        g.ants[boss].charge=0.12;
        g.tick_enemies(&map,STEP);
        assert_eq!(g.loadout.hp,58);
    }

    #[test]
    fn regent_locks_its_aim_then_remains_exposed_while_recovering() {
        let map=test_rooms();
        let mut game=Chapter::SPILLWAY.begin(None);
        let boss=crate::spillway::LOCKKEEPER;
        for (index,ant) in game.ants.iter_mut().enumerate() {if index!=boss {ant.hp=0;}}
        game.ants[boss].pos=point(6.5,6.5);
        game.ants[boss].dormant=false;
        let target=point(11.5,6.5);
        game.pos=target;
        game.tick_enemies(&map,STEP);
        assert_eq!(game.ants[boss].spit_target,Some(target));
        assert_eq!(game.ants[boss].windup,REGENT_VOLLEY_WINDUP);
        assert!(matches!(game.ant_sound,Some(Sound::RegentWindup)));
        game.pos.y=8.5;
        game.tick_enemies(&map,REGENT_VOLLEY_WINDUP*0.5);
        assert_eq!(game.ants[boss].spit_target,Some(target));
        assert!(game.acid.is_empty());
        game.tick_enemies(&map,REGENT_VOLLEY_WINDUP*0.5);
        assert_eq!(game.acid.len(),3);
        assert!(game.acid[0].velocity.y.abs()<0.01);
        game.tick_enemies(&map,1.10);
        assert!(!game.ants[boss].shell_braced());
    }

    #[test]
    fn detour_around_stationary_ally_is_a_walking_step() {
        let map=test_rooms();
        let start=point(4.5,6.5);
        let ally=point(5.5,6.5);
        let blocked=|a,b|body_blocks(a,b,ally,0.62);
        let target=point(9.5,6.5);
        let next=next_open_step(&map,start,target,false,&blocked).unwrap();
        assert_eq!(distance(next,start),1.0);
        assert_ne!(next.y,start.y);
        let mut ant=Ant::new(start, AntKind::Worker);
        assert!(ant.step_toward(&map,next,STEP,false,&blocked));
        assert!(distance(start,ant.pos)<=WORKER_WALK_SPEED*STEP+0.0001);
    }

    #[test]
    fn gated_enemy_emerges_in_place_and_cannot_act_during_its_warning() {
        let chapter=Chapter::RELAY;
        let mut g=chapter.begin(None);
        let i=chapter.definition().spawns.iter().position(|s|matches!(s.when,Activation::Objective)).unwrap();
        let at=g.ants[i].pos;
        for (j,ant) in g.ants.iter_mut().enumerate() {if i!=j {ant.hp=0;}}
        g.pos=point(at.x+1.1,at.y);
        g.core=true;
        assert!(!g.enemy_active(i));
        g.activate_ants(false);
        assert!(g.enemy_active(i));
        assert_eq!(g.ants[i].emergence,EMERGENCE_TIME);
        let map=g.level(&chapter.layout());
        for _ in 0..90 {g.tick_enemies(&map,STEP);}
        assert_eq!(g.ants[i].pos,at);
        assert!(g.ants[i].emergence>0.0);
        assert!(g.ants[i].windup==0.0 && g.ants[i].charge==0.0);
    }

    #[test]
    fn sprint_past_patrols_wakes_them_in_order_without_creating_bodies() {
        let chapter=Chapter::VAULT;
        let map=chapter.layout();
        let mut game=chapter.begin(None);
        let patrols=chapter.definition().spawns.iter().enumerate()
            .filter_map(|(index,spawn)|matches!(spawn.when,Activation::Nearby).then_some(index))
            .collect::<Vec<_>>();
        assert!(patrols.iter().all(|&index|game.enemy_active(index) && game.ants[index].dormant));
        let entry=point(70.5,124.5);
        game.pos=entry;
        game.angle=0.0;
        let mut last_wake=None;
        let mut woken=0;
        for frame in 0_usize..120 {
            game.step_player(&map,InputFrame{forward:1.0,sprint:true,..InputFrame::default()});
            let awake=patrols.iter().filter(|&&index|!game.ants[index].dormant).count();
            if awake>woken {
                assert_eq!(awake,woken+1);
                assert!(last_wake.is_none_or(|last|frame-last>=(ENCOUNTER_INTERVAL/STEP).ceil() as usize));
                last_wake=Some(frame);
                woken=awake;
            }
        }
        assert!(game.pos.x-entry.x>9.0, "sprint ended at {:?}",game.pos);
        assert!(woken>=2, "sprint only passed {woken} patrols");
    }

    #[test]
    fn a_dormant_patrol_blocks_movement_and_wakes_immediately_when_hit() {
        let chapter=Chapter::VAULT;
        let map=chapter.layout();
        let mut game=chapter.begin(None);
        let index=chapter.definition().spawns.iter()
            .position(|spawn|matches!(spawn.when,Activation::Nearby)).unwrap();
        for (i,ant) in game.ants.iter_mut().enumerate() {
            if i!=index {ant.hp=0;}
        }
        let spot=game.ants[index].pos;
        game.pos=point(spot.x-1.10,spot.y);
        game.angle=0.0;
        game.walk_player(&map,1.10,0.0);
        assert!(game.pos.x<spot.x-0.4 && game.ants[index].dormant);
        game.encounter_delay=ENCOUNTER_INTERVAL;
        game.loadout.grant(Tool::Resonator);
        game.loadout.ammo=1;
        game.loadout.tool=crate::combat::Tool::Resonator;
        let hp=game.ants[index].hp;
        game.attack(&map);
        assert!(game.ants[index].hp<hp && !game.ants[index].dormant);
        assert_eq!(game.ants[index].last_seen,Some(game.pos));
    }

    #[test]
    fn vault_core_releases_its_reinforcements_one_at_a_time() {
        let chapter=Chapter::VAULT;
        let mut game=chapter.begin(None);
        let definition=chapter.definition();
        let first=definition.spawns.len();
        assert_eq!(definition.waves.iter().map(|wave|wave.count).collect::<Vec<_>>(),[4,4,5]);
        let count=|game:&Game|(first..chapter.foes()).filter(|&index|game.enemy_active(index)).count();
        for ant in &mut game.ants[..first] { ant.hp=0; }
        let base=chapter.layout();
        game.pos=definition.waves[0].stand;
        game.tick_enemies(&base,STEP);
        assert_eq!(count(&game),0);
        game.pos=crate::signal_vault::CORE;
        game.objective();
        assert!(game.core);
        assert_eq!(count(&game),0);
        game.map_progress.core_gate=crate::OPEN_TIME;
        let map=game.level(&base);
        game.pos=definition.waves[0].stand;
        game.tick_enemies(&map,STEP);
        assert_eq!(count(&game),1);
        for _ in 0..(BURROW_INTERVAL*60.0).floor() as usize {game.tick_enemies(&map,STEP);}
        assert_eq!(count(&game),1);
        for _ in 0..3 {game.tick_enemies(&map,STEP);}
        assert_eq!(count(&game),2);
        for _ in 0..180 {game.tick_enemies(&map,STEP);}
        assert_eq!(count(&game),2);
    }

    #[test]
    fn buried_ants_reserve_space_and_wait_before_attacking() {
        for chapter in Chapter::all() {
            let Some(index)=chapter.definition().spawns.iter()
                .position(|spawn|matches!(spawn.when,Activation::Buried))
                else {panic!("{} has no buried encounter",chapter.title());};
            let mut game=chapter.begin(None);
            for (other,ant) in game.ants.iter_mut().enumerate() {
                if other!=index {ant.hp=0;}
            }
            let spot=game.ants[index].pos;
            game.pos=point(spot.x-0.1,spot.y);
            game.activate_ants(true);
            assert!(!game.enemy_active(index));
            game.pos=point(spot.x-5.0,spot.y);
            game.activate_ants(true);
            assert!(!game.enemy_active(index));
            game.pos=point(spot.x-4.1,spot.y);
            game.activate_ants(true);
            assert!(game.enemy_active(index));
            assert_eq!(game.ants[index].emergence,EMERGENCE_TIME);
            assert_eq!(game.ants[index].pos,spot);
            let level=game.level(&chapter.layout());
            game.tick_enemies(&level,EMERGENCE_TIME*0.5);
            assert_eq!(game.ants[index].pos,spot);
            assert!(game.ants[index].emergence>0.0);
            game.tick_enemies(&level,EMERGENCE_TIME*0.5);
            assert_eq!(game.ants[index].emergence,0.0);
        }
    }


}

impl Game {
    pub(super) fn hear_player(&mut self,map:&Map,reach:u8) {
        let origin=(self.pos.x.floor() as i32,self.pos.y.floor() as i32);
        let mut audible=TileSet::empty();
        audible.insert(origin.0,origin.1);
        let mut tiles=VecDeque::from([(origin,0)]);
        while let Some(((x,y),steps))=tiles.pop_front() {
            if steps==reach {continue;}
            for (nx,ny) in [(x+1,y),(x-1,y),(x,y+1),(x,y-1)] {
                if !solid(map,nx,ny,self.core) && audible.insert(nx,ny) {
                    tiles.push_back(((nx,ny),steps+1));
                }
            }
        }
        for (ant,&active) in self.ants.iter_mut().zip(&self.active_ants) {
            if !active || ant.hp==0 || ant.emergence>0.0
                || !audible.contains(ant.pos.x.floor() as i32,ant.pos.y.floor() as i32) {continue;}
            ant.last_seen=Some(self.pos);
            if !ant.dormant {
                if !ant.alerted && distance(ant.pos,self.pos)<6.0 {
                    self.alert_sound.get_or_insert(Sound::Ant(AntSound::Alert,ant.voice()));
                }
                ant.alerted=true;
            }
        }
    }

    pub(super) fn tick_enemies(&mut self, map: &Map, dt: f32) {
        self.spit_cd = (self.spit_cd - dt).max(0.0);
        self.tick_encounters(map, dt);
        let tactical = self.chapter.definition().enemy_tactics == EnemyTactics::Tactical;
        let active_ants = &self.active_ants;
        for i in 0..self.ants.len() {
            let (before, tail) = self.ants.split_at_mut(i);
            let (ant, after) = tail.split_first_mut().expect("index is in bounds");
            if ant.hp == 0 {
                let previous = ant.fall;
                ant.fall = (previous + dt).min(0.65);
                if ant.death_slime && previous < 0.44 && ant.fall >= 0.44 {
                    self.blood.extend(death_slime(
                        map,
                        ant.pos,
                        ant.heading,
                        ant.remains_family(),
                        self.core,
                    ));
                }
                continue;
            }
            if !active_ants[i] || ant.dormant {
                continue;
            }
            if ant.emergence > 0.0 {
                ant.emergence = (ant.emergence - dt).max(0.0);
                continue;
            }
            let radius = ant.radius();
            let player = self.pos;
            let allies=||before.iter().zip(&active_ants[..i]).chain(after.iter().zip(&active_ants[i+1..]))
                .filter(|(other,active)|**active && other.hp>0);
            let block = |from, next| {
                body_blocks(from, next, player, radius + PLAYER_RADIUS)
                    || allies().any(|(other,_)|body_blocks(from,next,other.pos,radius+other.radius()))
            };
            let occupied=|destination:Point|allies().any(|(other,_)| {
                let close=|p:Point,r:f32|(p.x-destination.x).powi(2)+(p.y-destination.y).powi(2)<r*r;
                close(other.pos,radius+other.radius())
                    || other.combat_position.is_some_and(|pos|close(pos,0.9))
            });
            ant.moving = false;
            ant.flinch = (ant.flinch - dt).max(0.0);
            ant.hit_visual = (ant.hit_visual - dt).max(0.0);
            ant.recovery = (ant.recovery - dt).max(0.0);
            ant.interrupt_cooldown = (ant.interrupt_cooldown - dt).max(0.0);
            let d = distance(self.pos, ant.pos);
            let sight = d < SIGHT_RANGE && visible(map, ant.pos, self.pos, self.core);
            if sight {
                ant.last_seen = Some(self.pos);
            }
            ant.repath = (ant.repath - dt).max(0.0);
            ant.rethink = (ant.rethink - dt).max(0.0);
            ant.attack_cd = (ant.attack_cd - dt).max(0.0);
            if sight && !ant.alerted {
                ant.alerted = true;
                self.alert_sound
                    .get_or_insert(Sound::Ant(AntSound::Alert, ant.voice()));
            }
            if ant.charge > 0.0 {
                let charging=dt.min(ant.charge);
                ant.charge-=charging;
                let speed = if ant.has_shell() { 7.3 } else { 5.7 };
                let travel = (charging * speed / ATTACK_TIME_FACTOR).min((d - 0.46).max(0.0));
                walk_blocked(
                    map,
                    &mut ant.pos,
                    ant.heading.cos() * travel,
                    ant.heading.sin() * travel,
                    self.core,
                    &block,
                );
                let vx = self.pos.x - ant.pos.x;
                let vy = self.pos.y - ant.pos.y;
                let aligned = vx * ant.heading.cos() + vy * ant.heading.sin();
                if (0.0..0.83).contains(&aligned)
                    && (-vx * ant.heading.sin() + vy * ant.heading.cos()).abs() < 0.45
                    && visible(map, ant.pos, self.pos, self.core)
                {
                    let damage = if ant.is_regent() {
                        42
                    } else if ant.has_shell() {
                        30
                    } else if !ant.is_worker() {
                        GUARD_BITE
                    } else {
                        WORKER_BITE
                    };
                    let damage=if ant.patrol && !ant.is_regent() { (damage/2).max(1) } else { damage };
                    self.loadout.absorb_hit(damage);
                    self.hurt = PLAYER_HURT_TIME;
                    self.portrait_hurt = PORTRAIT_HURT_TIME;
                    self.hurt_side =
                        (vy * self.angle.cos() - vx * self.angle.sin()).clamp(-1.0, 1.0);
                    self.ant_sound
                        .get_or_insert(Sound::Ant(AntSound::Snap, ant.voice()));
                    ant.charge = 0.0;
                }
                if ant.charge <= 0.0 {
                    ant.recovery = (if ant.is_regent() { 1.9 } else if ant.has_shell() { 1.55 } else { 0.83 })
                        * ATTACK_TIME_FACTOR;
                    if tactical {
                        ant.attack_cd = BITE_RECOVERY;
                    }
                }
            } else if ant.windup > 0.0 {
                ant.windup -= dt;
                if ant.windup <= 0.0 {
                    if let Some(target) = ant.spit_target.take() {
                        let acid=Acid::from_mouth(
                            ant.pos,
                            ant.heading,
                            target,
                            map,
                            self.core,
                        );
                        self.acid.push(if ant.is_regent() {acid.with_damage(REGENT_ACID_DAMAGE)} else {acid});
                        if ant.is_regent() {
                            let range=distance(ant.pos,target);
                            for offset in [-0.19_f32,0.19] {
                                let angle=ant.heading+offset;
                                let flank=point(ant.pos.x+range*angle.cos(),ant.pos.y+range*angle.sin());
                                self.acid.push(Acid::from_mouth(ant.pos,ant.heading,flank,map,self.core).with_damage(REGENT_ACID_DAMAGE));
                            }
                        }
                        ant.recovery = if ant.is_regent() { REGENT_VOLLEY_RECOVERY } else { 1.30 * ATTACK_TIME_FACTOR };
                        if tactical {
                            ant.attack_cd = SPIT_RECOVERY;
                        }
                        self.ant_sound
                            .get_or_insert(Sound::Ant(AntSound::Spit, ant.voice()));
                    } else {
                        ant.charge = (if ant.has_shell() { 0.36 } else { 0.20 }) * ATTACK_TIME_FACTOR;
                        self.ant_sound
                            .get_or_insert(Sound::Ant(AntSound::Snap, ant.voice()));
                    }
                }
            } else if tactical && ant.is_spitter() && sight && ant.recovery > 0.0
                && ant.flinch == 0.0 && ant.attack_cd > 0.0 && d < 3.2 {
                // Yield the front line after spitting. Keep facing the player and
                // use the regular walk collision rules, even near stairs and gates.
                let away = point(ant.pos.x - player.x, ant.pos.y - player.y);
                let side = if i % 2 == 0 { 0.65 } else { -0.65 };
                let escape = point(ant.pos.x + away.x - side * away.y, ant.pos.y + away.y + side * away.x);
                ant.step_toward(map, escape, dt * 0.74, self.core, &block);
                ant.heading = (player.y - ant.pos.y).atan2(player.x - ant.pos.x);
            } else if ant.recovery <= 0.0 {
                if ant.is_regent() && sight && (3.3..6.3).contains(&d) && ant.attack_cd==0.0 {
                    ant.leave_flank();
                    ant.heading=(self.pos.y-ant.pos.y).atan2(self.pos.x-ant.pos.x);
                    ant.spit_target=Some(self.pos);
                    ant.windup=REGENT_VOLLEY_WINDUP;
                    self.spit_cd=self.spit_cd.max(REGENT_VOLLEY_WINDUP+0.35);
                    self.ant_sound=Some(Sound::RegentWindup);
                    continue;
                }
                if ant.has_shell() && sight && d < 3.25 && ant.attack_cd == 0.0 {
                    ant.leave_flank();
                    ant.heading = (self.pos.y - ant.pos.y).atan2(self.pos.x - ant.pos.x);
                    ant.windup = if ant.is_regent() { REGENT_LUNGE_WINDUP } else { 0.76 * ATTACK_TIME_FACTOR };
                    self.ant_sound
                        .get_or_insert(Sound::Ant(AntSound::Windup, ant.voice()));
                    continue;
                }
                if tactical {
                    let Some(target) = ant.last_seen else {
                        continue;
                    };
                    let at_spit_range = ant.is_spitter() && sight && (1.8..8.25).contains(&d);
                    // A shared volley timer staggers attacks, not movement. A second
                    // spitter can find another lane while the first one winds up.
                    let clear_aim = (at_spit_range && ant.attack_cd == 0.0 && self.spit_cd == 0.0)
                        .then(|| spit_aim(map, ant.pos, target, self.velocity, self.core))
                        .filter(|&aim| !allies().any(|(ally,_)| blocks_volley(ant.pos, aim, ally)));
                    if let Some(aim) = clear_aim {
                        ant.leave_flank();
                        ant.heading = (aim.y - ant.pos.y).atan2(aim.x - ant.pos.x);
                        ant.spit_target = Some(aim);
                        ant.windup = 0.79 * ATTACK_TIME_FACTOR;
                        self.spit_cd = SPIT_INTERVAL;
                        self.ant_sound = Some(Sound::Ant(AntSound::SpitWindup, ant.voice()));
                        continue;
                    }
                    if sight && d < 2.0 && !at_spit_range {
                        ant.leave_flank();
                    } else if (!sight || ant.combat_position.is_some() || at_spit_range
                        || (!ant.is_spitter() && d > 2.65))
                        && ant.move_to_combat_position(map, target, dt, self.core, i, &block, &occupied)
                    {
                        continue;
                    }
                    if at_spit_range || (sight && d < 2.0 && ant.attack_cd > 0.0) {
                        continue;
                    }
                }
                if sight && ant.is_spitter() && (2.0..6.0).contains(&d) {
                    ant.heading = (self.pos.y - ant.pos.y).atan2(self.pos.x - ant.pos.x);
                    ant.spit_target = Some(self.pos);
                    ant.windup = 0.79 * ATTACK_TIME_FACTOR;
                    self.ant_sound = Some(Sound::Ant(AntSound::SpitWindup, ant.voice()));
                } else if sight && d < 2.0 && !ant.has_shell() {
                    ant.heading = (self.pos.y - ant.pos.y).atan2(self.pos.x - ant.pos.x);
                    ant.windup = (if !ant.is_worker() { 0.62 } else { 0.46 }) * ATTACK_TIME_FACTOR;
                    self.ant_sound
                        .get_or_insert(Sound::Ant(AntSound::Windup, ant.voice()));
                } else if let Some(target) = ant.last_seen {
                    if distance(ant.pos, target) < 0.40 {
                        ant.last_seen = None;
                        ant.flank_step = None;
                        ant.alerted = false;
                    } else if sight && ant.step_toward(map, target, dt, self.core, &block) {
                        ant.flank_step = None;
                    } else {
                        if ant.flank_step.is_none() && ant.repath == 0.0 {
                            ant.flank_step =
                                next_open_step(map,ant.pos,target,self.core,&block);
                            ant.repath = 0.20;
                        }
                        if let Some(next) = ant.flank_step {
                            if !ant.step_toward(map, next, dt, self.core, &block)
                                || distance(ant.pos, next) < 0.035
                            {
                                ant.flank_step = None;
                            }
                        }
                    }
                }
            }
        }
    }
}
