use super::*;

#[cfg_attr(test, test)]
pub(crate) fn check_floorplans() -> Result<(), String> {
    for chapter in Chapter::all() {
        let mission = mission(chapter);
        let mut game = chapter.begin(None);
        let start = game.pos;
        let walkable = mission.map.iter().flatten().filter(|&&tile| matches!(tile, b'.' | b'F' | b'1')).count();
        println!(
            "{}: {} floor tiles, {} named rooms, {} enemies",
            chapter.title(),
            walkable,
            itineraries::itinerary(chapter).rooms.len(),
            chapter.foes()
        );
        if game.owns_tool(Tool::Riveter) || game.owns_tool(Tool::Repeater) {
            return Err(format!("{} grants unearned workshop gear at entry", chapter.title()));
        }
        // A map edit must not bring back a free weapon, even under an old crate name.
        if mission.definition.pickups.iter().any(|p| matches!(p.kind, PickupKind::Riveter(_) | PickupKind::Repeater(_)))
        {
            return Err(format!("{} grants a craft-only weapon on the floor", chapter.title()));
        }
        let first = mission
            .definition
            .pickups
            .iter()
            .min_by(|a, b| distance(start, a.pos).total_cmp(&distance(start, b.pos)))
            .ok_or("Missing initial equipment")?;
        let expected = match chapter {
            Chapter::Burrow => matches!(first.kind, PickupKind::Resonator(_)),
            Chapter::Foundry => matches!(first.kind, PickupKind::VestLiner),
            _ => matches!(first.kind, PickupKind::Cells(_)),
        };
        if !expected
            || distance(start, first.pos) > 16.0
            || !visible(&game.level(&mission.map), start, first.pos, false)
        {
            return Err(format!("{} has no useful first pickup in sight", chapter.title()));
        }
        if chapter == Chapter::Burrow {
            let patrol = mission.definition.spawns.iter().map(|spawn| spawn.pos);
            let heal = mission
                .definition
                .pickups
                .iter()
                .filter(|item| matches!(item.kind, PickupKind::FirstAid(_) | PickupKind::Aid(_)))
                .map(|item| item.pos);
            let level = game.level(&mission.map);
            let steps = |target| route(&level, start, target, false).len();
            let nearest = |n: &usize| *n > 0;
            let p = patrol.map(steps).filter(nearest).min();
            let h = heal.map(steps).filter(nearest).min();
            if !matches!((p, h), (Some(guard), Some(kit)) if guard < kit) {
                return Err("A medkit precedes the first patrol".into());
            }
        }
        if mission.reliefs.len() != ancient_burrow::reliefs(chapter).len()
            || mission.reliefs.iter().any(|panel| !panel.fits_room_wall(&mission.map))
        {
            return Err(format!("{} has a missing or obstructed relief", chapter.title()));
        }
        let entry_x = start.x.floor() as i32;
        let entry_y = start.y.floor() as i32;
        let level = game.level(&mission.map);
        let blocked = |x, y| world::solid(&level, x, y, false);
        let forward_open = (entry_y - 1..=entry_y + 1).all(|y| !blocked(entry_x + 8, y));
        let back_closed = (entry_y - 1..=entry_y + 1).all(|y| blocked(entry_x - 3, y));
        let sides_closed = (entry_x - 2..=entry_x + 7).all(|x| blocked(x, entry_y - 2) && blocked(x, entry_y + 2));
        if !forward_open || !back_closed || !sides_closed {
            return Err(format!("{} entry must have one forward opening", chapter.title()));
        }
        if let Some(((x, y), _)) = mission.drawbridge {
            let from = center((x - 2, y));
            let to = center((x + 2, y));
            let detour = route(&level, from, to, false);
            let raised = level.floor_at(x as i32, y as i32);
            if chapter == Chapter::Relay {
                game.map_progress.relay_crystal_at = Some(game.time);
            } else {
                floodway::verify()?;
                game.pos = floodway::approach(1);
                game.angle = std::f32::consts::FRAC_PI_2;
                if !game.use_control(&level) || game.map_progress.spillway_gate[1] == 0.0 {
                    return Err("The basin switch did not start lowering the crossing".into());
                }
            }
            let mut deck_at = |phase| {
                if chapter == Chapter::Relay {
                    game.map_progress.core_gate = phase;
                } else {
                    game.map_progress.spillway_gate[1] = phase;
                }
                game.level(&mission.map)
            };
            let middle = deck_at(OPEN_TIME * 0.5).floor_at(x as i32, y as i32);
            let down = deck_at(OPEN_TIME);
            let direct = route(&down, from, to, true);
            if !(raised > middle && middle > down.floor_at(x as i32, y as i32))
                || direct.len() != 4
                || (chapter == Chapter::Relay && detour.len() <= direct.len())
            {
                return Err(format!("{} bridge does not create a shorter walkable crossing", chapter.title()));
            }
        }
        game.core = true;
        game.map_progress.core_gate = OPEN_TIME;
        game.map_progress.door = OPEN_TIME;
        // Isolate each door with the rest of the route unlocked. Checking only
        // the panel itself would miss a side entrance behind a corner.
        let mut test = game.clone();
        test.map_progress.sector_gates.fill(OPEN_TIME);
        test.map_progress.spillway_gate.fill(OPEN_TIME);
        test.map_progress.secret_progress.fill((OPEN_TIME, true));
        let open = test.level(&mission.map);
        for (index, secret) in mission.definition.secrets.iter().enumerate() {
            test.map_progress.secret_progress[index] = (0.0, false);
            let sealed = test.level(&mission.map);
            for &target in secret.discovery {
                if !route(&sealed, start, target, true).is_empty() || route(&open, start, target, true).is_empty() {
                    return Err(format!("{} secret {} bypassed or unreachable", chapter.title(), secret.name));
                }
            }
            test.map_progress.secret_progress[index] = (OPEN_TIME, true);
        }
        game.map_progress.secret_progress.fill((OPEN_TIME, true));
        let mut waypoint = start;
        let mut steps = 0;
        for (index, link) in mission.plan.links.iter().enumerate() {
            let level = game.level(&mission.map);
            let next = mission.plan.links.get(index + 1).map_or(mission.plan.exit.stand, |next| next.stand);
            if route(&level, start, link.stand, true).is_empty() || !route(&level, start, next, true).is_empty() {
                eprintln!(
                    "Control {:?} reachable {}, onward {:?}",
                    link.stand,
                    !route(&level, start, link.stand, true).is_empty(),
                    !route(&level, start, next, true).is_empty()
                );
                return Err(format!("{} sector {} is bypassable or unreachable", chapter.title(), index + 1));
            }
            steps += route(&level, waypoint, link.stand, true).len();
            waypoint = link.stand;
            game.map_progress.sector_gates[index] = OPEN_TIME;
        }
        let level = game.level(&mission.map);
        if mission.facades.iter().filter(|f| matches!(f.kind, Feature::Vista)).count() != 1
            || route(&level, start, mission.inscription, true).is_empty()
        {
            return Err(format!("{} needs one reachable lookout", chapter.title()));
        }
        if let Some(bench) = mission.workshop {
            let mut visitor = game.clone();
            visitor.angle = bench.angle();
            let (sin, cos) = visitor.angle.sin_cos();
            for station in workshop::Station::ALL {
                visitor.pos = bench.approach(station);
                let hit = trace(&level, visitor.pos, cos, sin, true, |_, _, _| {});
                if route(&level, start, visitor.pos, true).is_empty()
                    || workshop::facing(&visitor, hit) != Some(station)
                {
                    return Err(format!("{} cannot reach or see the {station:?}", chapter.title()));
                }
            }
            let aisle = center(bench.0.tile(0, 4));
            visitor.pos = point(aisle.x + sin * 0.5, aisle.y - cos * 0.5);
            let hit = trace(&level, visitor.pos, cos, sin, true, |_, _, _| {});
            let middle = bench.0.coordinate(hit, cos, sin);
            if !middle.is_some_and(|u| (u - 0.5).abs() < 0.001)
                || workshop::facing(&visitor, hit) != Some(workshop::Station::Vise)
            {
                return Err(format!("{} workbench centre hits the wrong tool at {middle:?}", chapter.title()));
            }
            for u in -2..=1 {
                if level.legal_step(center(bench.0.tile(u, 2)), center(bench.0.tile(u, 1))) {
                    return Err(format!("{} cabinet can be walked through", chapter.title()));
                }
            }
        }
        for &pos in mission
            .definition
            .spawns
            .iter()
            .map(|spawn| &spawn.pos)
            .chain(mission.definition.pickups.iter().map(|pickup| &pickup.pos))
        {
            if !clear(&level, pos, true) || route(&level, start, pos, true).is_empty() {
                return Err(format!("{} has unreachable content at {:?}", chapter.title(), pos));
            }
        }
        steps += route(&level, waypoint, mission.plan.exit.stand, true).len();
        println!("{}: {} main-route steps through three controls.", chapter.title(), steps);
        if route(&level, start, mission.plan.exit.stand, true).is_empty() {
            return Err(format!("{} cannot reach the terminal after opening its gates", chapter.title()));
        }
    }
    Ok(())
}
