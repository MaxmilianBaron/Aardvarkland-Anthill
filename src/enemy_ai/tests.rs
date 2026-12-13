use super::tactics::next_open_step;
use super::*;
use crate::simulation::{InputFrame, STEP};
use crate::{Chapter, Tool};

fn test_rooms() -> Map {
    use crate::world::{Geometry, H, W};
    static FLAT: Geometry = Geometry::flat();
    let mut cells = [[b'#'; W]; H];
    for row in &mut cells[4..=8] {
        row[3..=17].fill(b'.');
    }
    Map::new(cells, &FLAT)
}

#[test]
fn gunfire_around_a_corner_wakes_a_listener_but_cannot_cross_a_sealed_room() {
    let mut map = test_rooms();
    for row in &mut map[4..=7] {
        row[7] = b'#';
    }
    for row in &mut map[4..=8] {
        row[10] = b'#';
    }
    let mut g = Chapter::Foundry.begin(None);
    for ant in &mut g.encounter.ants {
        ant.hp = 0;
    }
    g.pos = point(6.5, 6.5);
    g.angle = std::f32::consts::PI;
    g.encounter.ants[0] = Ant::new(point(8.5, 6.5), AntKind::Worker);
    g.encounter.ants[1] = Ant::new(point(11.5, 6.5), AntKind::Worker);
    assert!(!visible(&map, g.pos, g.encounter.ants[0].pos, false));
    g.attack(&map);
    assert_eq!(g.encounter.ants[0].last_seen, Some(g.pos));
    assert!(!g.encounter.ants[1].alerted);
    assert_eq!(g.encounter.ants[0].hp, WORKER_HP);
}

#[test]
fn one_shot_alerts_patrols_in_order_across_open_passages_only() {
    let mut map = test_rooms();
    for row in &mut map[4..=7] {
        row[7] = b'#';
    }
    for row in &mut map[4..=8] {
        row[10] = b'#';
    }
    map[6][10] = b'G';
    let mut game = Chapter::Foundry.begin(None);
    for ant in &mut game.encounter.ants {
        ant.hp = 0;
    }
    game.pos = point(6.5, 6.5);
    game.angle = std::f32::consts::PI;
    for (index, x) in [8.5, 9.5, 11.5].into_iter().enumerate() {
        game.encounter.ants[index] = Ant::new(point(x, 6.5), AntKind::Spitter);
        game.encounter.ants[index].dormant = true;
        game.encounter.ants[index].active = true;
    }
    game.attack(&map);
    game.tick_enemies(&map, STEP);
    assert!(game.encounter.ants[0].alerted && game.encounter.ants[1].dormant);
    assert_eq!(game.encounter.ants[1].last_seen, Some(game.pos));
    assert_eq!(game.encounter.ants[2].last_seen, None);
    for _ in 0..(ENCOUNTER_INTERVAL / STEP).ceil() as usize {
        game.tick_enemies(&map, STEP);
    }
    assert!(game.encounter.ants[1].alerted && game.encounter.ants[2].dormant);
    game.core = true;
    game.hear_player(&map, 10);
    assert_eq!(game.encounter.ants[2].last_seen, Some(game.pos));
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
    let mut g = Chapter::Foundry.begin(None);
    for ant in &mut g.encounter.ants {
        ant.hp = 0;
    }
    g.pos = point(11.5, 6.5);
    g.encounter.ants[0] = Ant::new(point(5.5, 6.5), AntKind::Spitter);
    g.encounter.ants[1] = Ant::new(point(8.5, 6.5), AntKind::Guard);
    for ant in &mut g.encounter.ants[..2] {
        ant.active = true;
    }
    g.tick_enemies(&map, STEP);
    assert!(g.encounter.ants[0].spit_target.is_none() && g.encounter.ants[0].combat_position.is_some());
    g.encounter.ants[1].hp = 0;
    g.encounter.ants[0].pos = point(9., 6.5);
    g.encounter.ants[0].attack_cd = 1.;
    g.encounter.ants[0].recovery = 0.8;
    g.tick_enemies(&map, STEP);
    assert!(g.encounter.ants[0].pos.x < 9. && g.encounter.ants[0].moving);
}

#[test]
fn waiting_spitter_takes_a_side_lane_then_commits_to_its_tell() {
    let map = test_rooms();
    let mut game = Chapter::Foundry.begin(None);
    for ant in &mut game.encounter.ants {
        ant.hp = 0;
    }
    game.pos = point(10.5, 6.5);
    for (i, y) in [5.5, 7.5].into_iter().enumerate() {
        game.encounter.ants[i] = Ant::new(point(5.5, y), AntKind::Spitter);
        game.encounter.ants[i].active = true;
    }
    game.tick_enemies(&map, STEP);
    assert_eq!(game.encounter.ants[0].spit_target, Some(game.pos));
    assert!(game.encounter.ants[1].moving && game.encounter.ants[1].combat_position.is_some());
    assert_eq!(game.encounter.ants[1].spit_target, None);
    let initial = game.pos;
    game.pos.y = 7.5;
    game.tick_enemies(&map, STEP);
    assert_eq!(game.encounter.ants[0].spit_target, Some(initial));
    game.encounter.spit_cd = 0.0;
    game.tick_enemies(&map, STEP);
    assert_eq!(game.encounter.ants[1].spit_target, Some(game.pos));
    assert!(game.encounter.ants[1].combat_position.is_none() && !game.encounter.ants[1].moving);
}

#[test]
fn a_close_encounter_supersedes_a_stale_detour() {
    let map = test_rooms();
    let mut game = Chapter::Foundry.begin(None);
    for ant in &mut game.encounter.ants {
        ant.hp = 0;
    }
    game.pos = point(6.5, 6.5);
    game.encounter.ants[0] = Ant::new(point(7.5, 6.5), AntKind::Worker);
    game.encounter.ants[0].active = true;
    game.encounter.ants[0].combat_position = Some(point(11.5, 5.5));
    game.encounter.ants[0].flank_step = Some(point(8.5, 6.5));
    game.tick_enemies(&map, STEP);
    let ant = &game.encounter.ants[0];
    assert!(ant.windup > 0.0 && !ant.moving);
    assert!(ant.combat_position.is_none() && ant.flank_step.is_none());
}

#[test]
fn distant_visible_enemy_notices_the_player_before_firing_range() {
    let map = test_rooms();
    let mut g = Chapter::Foundry.begin(None);
    for ant in &mut g.encounter.ants {
        ant.hp = 0;
    }
    g.pos = point(4.5, 6.5);
    g.encounter.ants[0] = Ant::new(point(15.5, 6.5), AntKind::Spitter);
    g.tick_enemies(&map, STEP);
    assert!(g.encounter.ants[0].alerted && g.encounter.ants[0].moving);
    assert_eq!(g.encounter.ants[0].windup, 0.0);
}

#[test]
fn regent_volley_and_lunge_use_the_boss_damage_with_its_authored_patrol_flag() {
    let map = test_rooms();
    let chapter = Chapter::Spillway;
    let mut g = chapter.begin(None);
    let boss = g.encounter.ants.iter().position(|ant| ant.is_regent()).unwrap();
    for (i, ant) in g.encounter.ants.iter_mut().enumerate() {
        if i != boss {
            ant.hp = 0;
        }
    }
    let pos = point(6.5, 6.5);
    assert_eq!(g.encounter.ants[boss].hp, 500);
    assert!(g.encounter.ants[boss].patrol);
    g.encounter.ants[boss].pos = pos;
    g.encounter.ants[boss].dormant = false;
    g.encounter.ants[boss].heading = 0.0;
    g.encounter.ants[boss].windup = STEP;
    g.pos = point(11.5, 6.5);
    g.encounter.ants[boss].spit_target = Some(g.pos);
    g.tick_enemies(&map, STEP);
    assert_eq!(g.encounter.acid.len(), 3);
    let volley = std::mem::take(&mut g.encounter.acid);
    for acid in volley {
        let speed = acid.velocity.x.hypot(acid.velocity.y);
        g.pos = point(acid.pos.x + acid.velocity.x / speed, acid.pos.y + acid.velocity.y / speed);
        g.loadout.hp = 100;
        g.loadout.armor = 0;
        g.encounter.acid = vec![acid];
        for _ in 0..24 {
            g.tick_combat_effects(&map, STEP, 0.0);
        }
        assert_eq!(g.loadout.hp, 100 - REGENT_ACID_DAMAGE);
    }
    g.loadout.hp = 100;
    g.pos = point(pos.x + 0.80, pos.y);
    g.encounter.ants[boss].charge = 0.12;
    g.tick_enemies(&map, STEP);
    assert_eq!(g.loadout.hp, 58);
}

#[test]
fn regent_locks_its_aim_then_remains_exposed_while_recovering() {
    let map = test_rooms();
    let mut game = Chapter::Spillway.begin(None);
    let boss = game.encounter.ants.iter().position(|ant| ant.is_regent()).unwrap();
    for (index, ant) in game.encounter.ants.iter_mut().enumerate() {
        if index != boss {
            ant.hp = 0;
        }
    }
    game.encounter.ants[boss].pos = point(6.5, 6.5);
    game.encounter.ants[boss].dormant = false;
    let target = point(11.5, 6.5);
    game.pos = target;
    game.tick_enemies(&map, STEP);
    assert_eq!(game.encounter.ants[boss].spit_target, Some(target));
    assert_eq!(game.encounter.ants[boss].windup, REGENT_VOLLEY_WINDUP);
    assert!(matches!(game.sounds.ant_sound, Some(Sound::RegentWindup)));
    game.pos.y = 8.5;
    game.tick_enemies(&map, REGENT_VOLLEY_WINDUP * 0.5);
    assert_eq!(game.encounter.ants[boss].spit_target, Some(target));
    assert!(game.encounter.acid.is_empty());
    game.tick_enemies(&map, REGENT_VOLLEY_WINDUP * 0.5);
    assert_eq!(game.encounter.acid.len(), 3);
    assert!(game.encounter.acid[0].velocity.y.abs() < 0.01);
    game.tick_enemies(&map, 1.10);
    assert!(!game.encounter.ants[boss].shell_braced());
}

#[test]
fn detour_around_stationary_ally_is_a_walking_step() {
    let map = test_rooms();
    let start = point(4.5, 6.5);
    let ally = point(5.5, 6.5);
    let blocked = |a, b| body_blocks(a, b, ally, 0.62);
    let target = point(9.5, 6.5);
    let next = next_open_step(&map, start, target, false, &blocked).unwrap();
    assert_eq!(distance(next, start), 1.0);
    assert_ne!(next.y, start.y);
    let mut ant = Ant::new(start, AntKind::Worker);
    assert!(ant.step_toward(&map, next, STEP, false, &blocked));
    assert!(distance(start, ant.pos) <= WORKER_WALK_SPEED * STEP + 0.0001);
}

#[test]
fn reinforcements_stay_in_place_and_cannot_attack_while_emerging() {
    let chapter = Chapter::Relay;
    let mut g = chapter.begin(None);
    let i = chapter.definition().spawns.len();
    let map = chapter.layout();
    for ant in &mut g.encounter.ants[..i] {
        ant.hp = 0;
    }
    g.pos = chapter.definition().waves[0].stand;
    assert!(!g.enemy_active(i));
    g.tick_enemies(&map, STEP);
    let at = g.encounter.ants[i].pos;
    assert!(g.enemy_active(i) && g.encounter.ants[i].emergence > 0.0);
    for _ in 0..(EMERGENCE_TIME * 0.75 / STEP) as usize {
        g.tick_enemies(&map, STEP);
    }
    assert_eq!(g.encounter.ants[i].pos, at);
    assert!(g.encounter.ants[i].emergence > 0.0);
    assert!(g.encounter.ants[i].windup == 0.0 && g.encounter.ants[i].charge == 0.0 && g.encounter.acid.is_empty());
}

#[test]
fn sprint_past_patrols_wakes_them_in_order_without_creating_bodies() {
    let chapter = Chapter::Vault;
    let map = crate::diagnostics::test_arena();
    let mut game = chapter.begin(None);
    let patrols = chapter
        .definition()
        .spawns
        .iter()
        .enumerate()
        .filter_map(|(i, s)| matches!(s.when, Activation::Nearby).then_some(i))
        .take(3)
        .collect::<Vec<_>>();
    assert_eq!(patrols.len(), 3);
    for (i, ant) in game.encounter.ants.iter_mut().enumerate() {
        if let Some(n) = patrols.iter().position(|&id| id == i) {
            assert!(ant.active && ant.dormant);
            ant.pos = point(8.5 + 4.0 * n as f32, 6.5);
            ant.recovery = 3.0;
        } else {
            ant.hp = 0;
        }
    }
    let entry = point(2.5, 10.5);
    game.pos = entry;
    game.angle = 0.0;
    let mut last_wake = None;
    let mut woken = 0;
    for frame in 0_usize..120 {
        game.step_player(&map, InputFrame { forward: 1.0, sprint: true, ..InputFrame::default() });
        let awake = patrols.iter().filter(|&&index| !game.encounter.ants[index].dormant).count();
        if awake > woken {
            assert_eq!(awake, woken + 1);
            assert!(last_wake.is_none_or(|last| frame - last >= (ENCOUNTER_INTERVAL / STEP).ceil() as usize));
            last_wake = Some(frame);
            woken = awake;
        }
    }
    assert!(game.pos.x - entry.x > 9.0, "sprint ended at {:?}", game.pos);
    assert!(woken >= 2, "sprint only passed {woken} patrols");
}

#[test]
fn a_dormant_patrol_blocks_movement_and_wakes_immediately_when_hit() {
    let chapter = Chapter::Vault;
    let map = chapter.layout();
    let mut game = chapter.begin(None);
    let index = chapter.definition().spawns.iter().position(|spawn| matches!(spawn.when, Activation::Nearby)).unwrap();
    for (i, ant) in game.encounter.ants.iter_mut().enumerate() {
        if i != index {
            ant.hp = 0;
        }
    }
    let spot = game.encounter.ants[index].pos;
    game.pos = point(spot.x - 1.10, spot.y);
    game.angle = 0.0;
    game.walk_player(&map, 1.10, 0.0);
    assert!(game.pos.x < spot.x - 0.4 && game.encounter.ants[index].dormant);
    game.encounter.encounter_delay = ENCOUNTER_INTERVAL;
    game.loadout.grant(Tool::Resonator);
    game.loadout.ammo = 1;
    game.loadout.tool = crate::combat::Tool::Resonator;
    let hp = game.encounter.ants[index].hp;
    game.attack(&map);
    assert!(game.encounter.ants[index].hp < hp && !game.encounter.ants[index].dormant);
    assert_eq!(game.encounter.ants[index].last_seen, Some(game.pos));
}

#[test]
fn vault_core_releases_its_reinforcements_one_at_a_time() {
    let chapter = Chapter::Vault;
    let mut game = chapter.begin(None);
    let definition = chapter.definition();
    let first = definition.spawns.len();
    assert_eq!(definition.waves.iter().map(|wave| wave.count).collect::<Vec<_>>(), [6, 6, 6]);
    let count = |game: &Game| (first..chapter.foes()).filter(|&index| game.enemy_active(index)).count();
    for ant in &mut game.encounter.ants[..first] {
        ant.hp = 0;
    }
    let base = chapter.layout();
    game.pos = definition.waves[0].stand;
    game.tick_enemies(&base, STEP);
    assert_eq!(count(&game), 0);
    game.pos = game
        .chapter
        .definition()
        .pickups
        .iter()
        .find(|p| matches!(p.kind, crate::PickupKind::ObjectiveItem(_)))
        .unwrap()
        .pos;
    game.objective();
    assert!(game.core);
    assert_eq!(count(&game), 0);
    game.map_progress.core_gate = crate::OPEN_TIME;
    let map = game.level(&base);
    game.pos = definition.waves[0].stand;
    for expected in 1..=2 {
        game.tick_enemies(&map, STEP);
        assert!(game.encounter.pressure_warning.is_some());
        for _ in 0..40 {
            game.tick_enemies(&map, STEP);
        }
        assert_eq!(count(&game), expected - 1);
        for _ in 0..10 {
            game.tick_enemies(&map, STEP);
        }
        assert_eq!(count(&game), expected);
        for _ in 0..(BURROW_INTERVAL / STEP).floor() as usize {
            game.tick_enemies(&map, STEP);
        }
        assert_eq!(count(&game), expected);
    }
    for _ in 0..180 {
        game.tick_enemies(&map, STEP);
    }
    assert_eq!(count(&game), 2);
}

#[test]
fn buried_ants_reserve_space_and_wait_before_attacking() {
    let mut tested = 0;
    for chapter in Chapter::all() {
        let Some(index) = chapter.definition().spawns.iter().position(|spawn| matches!(spawn.when, Activation::Buried))
        else {
            continue;
        };
        tested += 1;
        let mut game = chapter.begin(None);
        for (other, ant) in game.encounter.ants.iter_mut().enumerate() {
            if other != index {
                ant.hp = 0;
            }
        }
        let spot = game.encounter.ants[index].pos;
        game.pos = point(spot.x - 0.1, spot.y);
        game.activate_ants(true);
        assert!(!game.enemy_active(index));
        game.pos = point(spot.x - 5.0, spot.y);
        game.activate_ants(true);
        assert!(!game.enemy_active(index));
        game.pos = point(spot.x - 4.1, spot.y);
        game.activate_ants(true);
        assert!(game.enemy_active(index));
        assert_eq!(game.encounter.ants[index].emergence, EMERGENCE_TIME);
        assert_eq!(game.encounter.ants[index].pos, spot);
        let level = game.level(&chapter.layout());
        game.tick_enemies(&level, EMERGENCE_TIME * 0.5);
        assert_eq!(game.encounter.ants[index].pos, spot);
        assert!(game.encounter.ants[index].emergence > 0.0);
        game.tick_enemies(&level, EMERGENCE_TIME * 0.5);
        assert_eq!(game.encounter.ants[index].emergence, 0.0);
    }
    assert!(tested > 0);
}
