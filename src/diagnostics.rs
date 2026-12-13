use super::*;

fn map() -> Map {
    Chapter::Burrow.layout()
}

// Keep timing and collision probes independent of cover and decorations.
pub(super) fn test_arena() -> Map {
    static FLAT: world::Geometry = world::Geometry::flat();
    let mut tiles = [[b'#'; world::W]; world::H];
    for row in &mut tiles[1..21] {
        row[1..21].fill(b'.');
    }
    Map::new(tiles, &FLAT)
}
#[cfg_attr(test, test)]
fn check_feedback() -> Result<(), String> {
    let map = test_arena();
    let mut g = Game::new();
    g.pos = point(4.5, 17.5);
    g.motion.view_floor = map.floor(g.pos);
    g.angle = 0.0;
    for ant in &mut g.encounter.ants {
        ant.hp = 0;
    }
    for spawn in [
        Ant::new(point(5.5, 17.5), AntKind::Worker),
        Ant::new(point(5.5, 17.5), AntKind::Guard),
        Ant::new(point(5.5, 17.5), AntKind::Spitter),
        Ant::new(point(5.5, 17.5), AntKind::Warden),
    ] {
        let species = spawn.species();
        g.encounter.ants[0] = spawn;
        g.encounter.ants[0].hp = 30;
        g.encounter.ants[0].recovery = 1.0;
        g.loadout.tool = Tool::Riveter;
        g.loadout.grant(Tool::Riveter);
        g.loadout.rivets = 1;
        g.actions.rivet_reload = 0.0;
        g.encounter.blood.clear();
        g.attack(&map);
        if !g.encounter.ants[0].shattered
            || g.encounter.ants[0].hp != 0
            || !(1..=3).all(|kind| g.encounter.blood.iter().any(|drop| drop.fragment == kind))
        {
            return Err("A close lethal Riveter blast fails to shatter a species".into());
        }
        let count = g.encounter.blood.len();
        for _ in 0..160 {
            g.tick_world(&map, 1.0 / 60.0);
        }
        if g.encounter.blood.len() != count
            || g.encounter.blood.iter().any(|drop| !drop.landed || drop.species != species)
        {
            return Err("Species-specific remains do not persist on the floor".into());
        }
    }
    let stride = 128 * 128 * 4 * 4;
    for (i, species) in ant_models::DEBRIS.chunks_exact(stride).enumerate() {
        if ant_models::DEBRIS[..i * stride].chunks_exact(stride).any(|other| other == species)
            || species.chunks_exact(stride / 4).any(|piece| !piece.iter().skip(3).step_by(4).any(|&a| a >= 110))
        {
            return Err("Debris atlas contains an empty or shared species".into());
        }
    }
    g.loadout.hp = 50;
    g.loadout.armor = 0;
    for (pickup, expected) in [(PickupKind::Aid(25), 0x35a04f), (PickupKind::Armor(25), 0x3c7fce)] {
        if !pickup.collect(&mut g) || g.feedback.pickup_flash != Some((expected, 0.28)) {
            return Err("A health or armor pickup fails to trigger its screen tint".into());
        }
    }
    g.encounter.ants[0] = Ant::new(point(5.5, 17.5), AntKind::Warden);
    g.encounter.ants[0].hp = 9;
    g.encounter.ants[0].recovery = 1.0;
    g.loadout.tool = Tool::Resonator;
    g.hit_ant(0, PULSE_DAMAGE);
    if g.encounter.ants[0].shattered || g.encounter.ants[0].hp > 0 {
        return Err("A standard pistol kill fails to leave a normal corpse".into());
    }
    let slime_before = g.encounter.blood.iter().filter(|drop| drop.fragment == 4).count();
    for _ in 0..45 {
        g.tick_world(&map, 1.0 / 60.0);
    }
    if g.encounter.blood.iter().filter(|drop| drop.fragment == 4).count() != slime_before + 4 {
        return Err("A normal death fails to leave a slime trail".into());
    }
    let mut silhouettes = Vec::new();
    for ant in [
        Ant::new(g.pos, AntKind::Worker),
        Ant::new(g.pos, AntKind::Guard),
        Ant::new(g.pos, AntKind::Spitter),
        Ant::new(g.pos, AntKind::Warden),
    ] {
        let pose = ant_animation::SpritePose::new(&ant, 0, 0.0);
        let silhouette = (0..264)
            .flat_map(|y| (0..288).map(move |x| (x, y)))
            .map(|(x, y)| pose.pixels[pose.sample(x, y) + 3] >= pose.cutoff)
            .collect::<Vec<_>>();
        if silhouettes.contains(&silhouette) {
            return Err("Two ant species have the same silhouette".into());
        }
        silhouettes.push(silhouette);
    }
    let mut frame = vec![0; WIDTH * HEIGHT];
    let mut portraits = Vec::new();
    for (hp, hurt) in
        [(100, 0.0), (100, 0.22), (85, 0.0), (70, 0.0), (55, 0.0), (40, 0.0), (25, 0.0), (9, 0.0), (9, 0.22), (0, 0.0)]
    {
        g.loadout.hp = hp;
        g.feedback.hurt = hurt;
        g.feedback.portrait_hurt = hurt;
        render_status(&mut frame, &g, true, 1, &settings::Settings::default());
        let portrait = frame
            .chunks_exact(WIDTH)
            .skip(STATUS_Y as usize + 2)
            .flat_map(|row| row[470..586].iter().copied())
            .collect::<Vec<_>>();
        if portraits.contains(&portrait) {
            return Err("Two portrait states render identically".into());
        }
        portraits.push(portrait);
    }
    g.feedback.death_age = 0.0;
    render(&map, &g, &mut frame, false, true);
    let at_death = frame[..HUD as usize * WIDTH].to_vec();
    g.feedback.death_age = 0.45;
    render(&map, &g, &mut frame, false, true);
    if at_death == frame[..HUD as usize * WIDTH] {
        return Err("The death camera never descends".into());
    }
    let mut timing = Game::new();
    timing.feedback.hurt = combat::PLAYER_HURT_TIME;
    timing.feedback.portrait_hurt = combat::PORTRAIT_HURT_TIME;
    timing.tick_combat_timers(0.30);
    if timing.feedback.hurt != 0.0 || timing.feedback.portrait_hurt <= 0.0 {
        return Err("The portrait reaction should outlast the screen flash".into());
    }
    timing.tick_combat_timers(0.21);
    if timing.feedback.portrait_hurt != 0.0 {
        return Err("The portrait reaction did not expire".into());
    }
    println!("Four silhouettes, shattering for all species, portrait tiers and the death camera verified.");
    Ok(())
}

fn check_pickup_layout(chapter: Chapter) -> Result<(), String> {
    let map = &chapter.layout();
    let entries = chapter
        .definition()
        .pickups
        .iter()
        .map(|pickup| {
            let (radius, height) = scene::pickup_extent(pickup);
            (pickup.pos, radius, height)
        })
        .collect::<Vec<_>>();
    for (index, &(pos, radius, height)) in entries.iter().enumerate() {
        if radius <= 0.0 || height <= 0.0 {
            return Err(format!("Missing sprite at {pos:?}"));
        }
        let ground = map.floor(pos);
        for y in (pos.y - radius).floor() as i32..=(pos.y + radius).floor() as i32 {
            for x in (pos.x - radius).floor() as i32..=(pos.x + radius).floor() as i32 {
                let nearest = point(pos.x.clamp(x as f32, x as f32 + 1.0), pos.y.clamp(y as f32, y as f32 + 1.0));
                if distance(pos, nearest) >= radius {
                    continue;
                }
                if solid(map, x, y, false)
                    || (map.floor_at(x, y) - ground).abs() > 0.001
                    || ground + height > map.ceiling_at(x, y)
                {
                    return Err(format!("Asset at {:.2},{:.2} intersects terrain at {x},{y}", pos.x, pos.y));
                }
            }
        }
        for &(other, other_radius, other_height) in &entries[..index] {
            let other_ground = map.floor(other);
            if ground < other_ground + other_height
                && other_ground < ground + height
                && distance(pos, other) < radius + other_radius + 0.03
            {
                return Err(format!("Assets at {:.2},{:.2} and {:.2},{:.2} overlap", pos.x, pos.y, other.x, other.y));
            }
        }
    }
    println!("{}: verified {} pickups against terrain and each other", chapter.title(), entries.len());
    Ok(())
}

fn check_layout() -> Result<(), String> {
    for chapter in Chapter::all() {
        check_pickup_layout(chapter).map_err(|why| format!("{}: {why}", chapter.title()))?;
    }
    for boundary in -4..=4 {
        let u = boundary as f32;
        if mirrored_texel(u - 0.0001) != mirrored_texel(u + 0.0001) {
            return Err(format!("Unequal repeating texture edges at {boundary}"));
        }
    }
    Ok(())
}

#[test]
fn current_pickup_profiles_fit_their_own_chapters() {
    check_layout().unwrap();
}

#[cfg_attr(test, test)]
fn check_sectors() -> Result<(), String> {
    use crate::simulation::InputFrame;
    for chapter in Chapter::all() {
        let map = chapter.layout();
        let data = sectors::plan(chapter);
        let mut game = chapter.begin(None);
        let entry = game.pos;
        let zones = sectors::zones(chapter);
        let zone = |p: Point| sectors::at(zones, p.x as i32, p.y as i32);
        if zone(entry) != 0 || zone(data.exit.stand) != 3 {
            return Err(format!("{} has a misplaced entry or exit sector", chapter.title()));
        }
        // Open the story mechanisms in this fixture to check that none bypasses a sector seal.
        game.core = true;
        game.map_progress.core_gate = OPEN_TIME;
        game.map_progress.door = OPEN_TIME;
        game.map_progress.spillway_gate = [OPEN_TIME; 2];
        game.map_progress.survey_gate = OPEN_TIME;
        game.map_progress.survey_markers = 3;
        game.map_progress.secret_progress.fill((OPEN_TIME, true));
        for ant in &mut game.encounter.ants {
            ant.hp = 0;
        }
        let press_at = |game: &mut Game, stand: Point, (x, y): (usize, usize)| {
            game.pos = stand;
            game.angle = (y as f32 + 0.5 - stand.y).atan2(x as f32 + 0.5 - stand.x);
            game.step_player(&map, InputFrame { interact: true, ..InputFrame::default() });
        };
        for (index, link) in data.links.iter().enumerate() {
            let next = data.links.get(index + 1).map_or(data.exit.stand, |next| next.stand);
            let level = game.level(&map);
            if zone(link.stand) != index
                || zone(next) != index + 1
                || route(&level, entry, link.stand, true).is_empty()
                || !route(&level, entry, next, true).is_empty()
            {
                return Err(format!(
                    "{} has an inaccessible or bypassable {} link",
                    chapter.title(),
                    sectors::NAMES[index + 1]
                ));
            }
            press_at(&mut game, link.stand, link.panel);
            if game.map_progress.sector_gates[index] == 0.0 {
                return Err(format!(
                    "{} did not start opening the {} gate on live input",
                    chapter.title(),
                    sectors::NAMES[index + 1]
                ));
            }
            game.tick_world(&game.level(&map), OPEN_TIME / 2.0);
            if !route(&game.level(&map), entry, next, true).is_empty() {
                return Err(format!("{} sector collision opens during the animation", chapter.title()));
            }
            game.tick_world(&game.level(&map), OPEN_TIME);
        }
        let level = game.level(&map);
        if route(&level, entry, data.exit.stand, true).is_empty() {
            return Err(format!("{} cannot reach its exit", chapter.title()));
        }
        let terminal = &data.exit;
        press_at(&mut game, terminal.approach, terminal.panel);
        if game.finished {
            return Err(format!("{} can exit before entering the passage", chapter.title()));
        }
        walk(
            &level,
            &mut game.pos,
            terminal.stand.x - terminal.approach.x,
            terminal.stand.y - terminal.approach.y,
            true,
        );
        if distance(game.pos, terminal.stand) > 0.05 {
            return Err(format!("{} cannot walk into the exit passage", chapter.title()));
        }
        game.objective();
        if game.finished {
            return Err(format!("{} exits on contact", chapter.title()));
        }
        press_at(&mut game, terminal.stand, terminal.panel);
        if !game.finished {
            return Err(format!("{} exit does not respond to use", chapter.title()));
        }
        let mut areas = [0; 4];
        for y in 0..H {
            for x in 0..W {
                if !solid(&level, x as i32, y as i32, true) {
                    areas[sectors::at(zones, x as i32, y as i32)] += 1;
                }
            }
        }
        println!(
            "{}: neutral {}, green {}, yellow {}, red {}; manual exit verified.",
            chapter.title(),
            areas[0],
            areas[1],
            areas[2],
            areas[3]
        );
    }
    Ok(())
}

fn preview_sectors() -> Result<(), String> {
    let output = "previews/Sector-polish";
    std::fs::create_dir_all(output).map_err(|error| error.to_string())?;
    let chapter = Chapter::Survey;
    let map = chapter.layout();
    let plan = sectors::plan(chapter);
    let mut game = chapter.begin(None);
    game.core = true;
    game.map_progress.core_gate = OPEN_TIME;
    game.map_progress.door = OPEN_TIME;
    game.map_progress.survey_markers = 3;
    game.map_progress.survey_gate = OPEN_TIME;
    game.map_progress.sector_gates = [OPEN_TIME; 3];
    for ant in &mut game.encounter.ants {
        ant.hp = 0;
    }
    for y in 0..H {
        for x in 0..W {
            game.survey.insert(x as i32, y as i32);
        }
    }
    let take = |game: &mut Game, pose: Point, (x, y): (usize, usize), name: &str| {
        let map = game.chapter.layout();
        game.pos = pose;
        game.time = 35.0;
        game.angle = (y as f32 + 0.5 - pose.y).atan2(x as f32 + 0.5 - pose.x);
        let level = game.level(&map);
        let offset = point(pose.x - game.angle.cos() * 0.65, pose.y - game.angle.sin() * 0.65);
        if clear(&level, offset, game.core) && level.legal_step(pose, offset) {
            game.pos = offset;
        }
        game.motion.view_floor = level.floor(game.pos);
        let mut pixels = vec![0; WIDTH * HEIGHT];
        render(&level, game, &mut pixels, false, true);
        write_preview(&format!("{output}/{name}.bmp"), pixels).map_err(|error| error.to_string())
    };
    take(&mut game, plan.exit.stand, plan.exit.panel, "Exit")?;
    let mut pixels = vec![0; WIDTH * HEIGHT];
    automap::render(&game.level(&map), &game, &mut pixels, 1);
    write_preview(&format!("{output}/Sectors.bmp"), pixels).map_err(|error| error.to_string())?;
    for (index, link) in plan.links.iter().enumerate() {
        game.map_progress.sector_gates = std::array::from_fn(|i| if i < index { OPEN_TIME } else { 0.0 });
        take(&mut game, link.stand, link.panel, ["Green", "Yellow", "Red"][index])?;
    }
    for (chapter, name) in [(Chapter::Burrow, "Exit-east"), (Chapter::Relay, "Exit-west")] {
        let mut game = chapter.begin(None);
        game.core = true;
        game.map_progress.core_gate = OPEN_TIME;
        game.map_progress.door = OPEN_TIME;
        game.map_progress.sector_gates = [OPEN_TIME; 3];
        let terminal = &sectors::plan(chapter).exit;
        take(&mut game, terminal.stand, terminal.panel, name)?;
    }
    Ok(())
}

fn preview_exits() -> Result<(), String> {
    let output = "previews/Exit-portal";
    std::fs::create_dir_all(output).map_err(|error| error.to_string())?;
    let mut pixels = vec![0; WIDTH * HEIGHT];
    for chapter in Chapter::all() {
        let mut game = chapter.begin(None);
        game.time = 12.0;
        game.core = true;
        game.map_progress.core_gate = OPEN_TIME;
        game.map_progress.door = OPEN_TIME;
        game.map_progress.spillway_gate = [OPEN_TIME; 2];
        game.map_progress.survey_markers = 3;
        game.map_progress.survey_gate = OPEN_TIME;
        game.map_progress.sector_gates = [OPEN_TIME; 3];
        for ant in &mut game.encounter.ants {
            ant.hp = 0;
        }
        let map = game.level(&chapter.layout());
        let terminal = &sectors::plan(chapter).exit;
        let dx = terminal.stand.x - terminal.approach.x;
        let dy = terminal.stand.y - terminal.approach.y;
        game.angle = dy.atan2(dx);
        for (name, offset) in [("approach", -0.45), ("door", 0.57)] {
            game.pos = point(terminal.approach.x + dx * offset, terminal.approach.y + dy * offset);
            game.motion.view_floor = map.floor(game.pos);
            render(&map, &game, &mut pixels, false, true);
            let file = format!("{output}/{}-{name}.bmp", chapter.save_id());
            write_preview(&file, pixels.clone()).map_err(|error| error.to_string())?;
        }
    }
    Ok(())
}

fn preview_episode_controls() -> Result<(), String> {
    let output = "previews/Episode-polish";
    std::fs::create_dir_all(output).map_err(|error| error.to_string())?;
    let draw = |game: &mut Game, name: &str| {
        let level = game.level(&game.chapter.layout());
        game.motion.view_floor = level.floor(game.pos);
        let mut frame = vec![0; WIDTH * HEIGHT];
        render(&level, game, &mut frame, false, true);
        write_preview(&format!("{output}/{name}.bmp"), frame).map_err(|error| error.to_string())
    };
    for chapter in Chapter::all() {
        let mut g = chapter.begin(None);
        let link = &sectors::plan(chapter).links[0];
        g.pos = link.stand;
        g.angle = (link.panel.1 as f32 + 0.5 - g.pos.y).atan2(link.panel.0 as f32 + 0.5 - g.pos.x);
        draw(&mut g, chapter.save_id())?;
    }
    Ok(())
}
fn preview_combat_audio() -> Result<(), String> {
    let output = "previews/Sector-polish";
    std::fs::create_dir_all(output).map_err(|error| error.to_string())?;
    let events = [
        (0.65, Sound::Lash),
        (1.60, Sound::Pulse),
        (2.45, Sound::Pulse),
        (3.40, Sound::RivetShot),
        (3.75, Sound::RivetRack),
        (4.72, Sound::RepeatShot),
        (4.88, Sound::RepeatShot),
        (5.04, Sound::RepeatShot),
        (5.20, Sound::RepeatShot),
    ];
    let mut events = events.to_vec();
    events.extend([
        (4.80, Sound::Burrow),
        (5.00, Sound::Ant(AntSound::SpitWindup, AntVoice::Spitter)),
        (5.40, Sound::RegentWindup),
    ]);
    for (index, voice) in AntVoice::ALL.into_iter().enumerate() {
        let start = 6.0 + index as f32 * 2.0;
        events.extend([
            (start, Sound::Ant(AntSound::Alert, voice)),
            (start + 0.65, Sound::Ant(AntSound::Hurt, voice)),
            (start + 1.12, Sound::Ant(AntSound::Death, voice)),
        ]);
    }
    events.sort_by(|a, b| a.0.total_cmp(&b.0));
    let timeline = events.into_iter().map(|(time, sound)| ((time * audio::RATE as f32) as usize, sound));
    let mut mix = audio::render_timeline(17 * audio::RATE, music::Track::Burrow, timeline);
    let span = audio::RATE / 3;
    let end = mix.len();
    for (i, sample) in mix[end - span..].iter_mut().enumerate() {
        *sample = (f32::from(*sample) * (1.0 - i as f32 / span as f32)) as i16;
    }
    std::fs::write(format!("{output}/Combat-sounds.wav"), audio::wave(&mix)).map_err(|error| error.to_string())
}

fn check_combat(map: &Map) -> bool {
    let mut g = Game::new();
    for ant in &mut g.encounter.ants[1..] {
        ant.hp = 0;
    }
    g.encounter.ants[0] = Ant::new(point(12.5, 10.2), AntKind::Worker);
    g.encounter.ants[0].active = true;
    g.pos = point(12.5, 8.65);
    g.angle = -FRAC_PI_2;
    g.attack(map);
    if g.encounter.ants[0].hp != WORKER_HP {
        return false;
    }
    g.actions.tongue = 0.0;
    g.angle = FRAC_PI_2;
    g.attack(map);
    if g.encounter.ants[0].hp != WORKER_HP - TONGUE_DAMAGE {
        return false;
    }
    g.actions.tongue = 0.0;
    g.attack(map);
    if g.encounter.ants[0].hp != WORKER_HP - 2 * TONGUE_DAMAGE {
        return false;
    }
    g.actions.tongue = 0.0;
    g.attack(map);
    if g.encounter.ants[0].hp != WORKER_HP - 3 * TONGUE_DAMAGE {
        return false;
    }
    g.actions.tongue = 0.0;
    g.attack(map);
    if g.encounter.ants[0].hp != 0 {
        return false;
    }
    for _ in 0..44 {
        g.tick_world(map, 0.02);
    }
    if g.encounter.ants[0].fall < 0.60 {
        return false;
    }
    g.encounter.ants[0] = Ant::new(point(12.5, 10.2), AntKind::Worker);
    g.pos = point(13.5, 9.5);
    g.encounter.ants[0].pos = point(16.0, 9.5);
    g.angle = 0.0;
    g.actions.tongue = 0.0;
    g.attack(map);
    if g.encounter.ants[0].hp != WORKER_HP {
        return false;
    }
    g.pos = point(12.5, 9.5);
    g.encounter.ants[0].pos = point(12.5, 10.2);
    g.encounter.ants[0].recovery = 0.0;
    g.tick_world(map, 0.01);
    if g.encounter.ants[0].windup <= 0.0 {
        return false;
    }
    for _ in 0..34 {
        g.tick_world(map, 0.02);
    }
    if g.loadout.hp != PLAYER_HP - WORKER_BITE {
        return false;
    }
    let mut pressure = Game::new();
    for ant in &mut pressure.encounter.ants[1..] {
        ant.hp = 0;
    }
    pressure.pos = point(12.5, 9.5);
    pressure.angle = FRAC_PI_2;
    pressure.encounter.ants[0] = Ant::new(point(12.5, 10.2), AntKind::Worker);
    pressure.loadout.grant(Tool::Resonator);
    pressure.loadout.ammo = 3;
    pressure.loadout.tool = Tool::Resonator;
    pressure.tick_world(map, 0.01);
    pressure.attack(map);
    let before_ready = combat::PULSE_COOLDOWN - 0.01;
    for _ in 0..(before_ready / 0.01).round() as usize {
        pressure.tick_world(map, 0.01);
    }
    pressure.attack(map);
    if pressure.loadout.ammo != 2 || pressure.encounter.ants[0].hp != WORKER_HP - PULSE_DAMAGE {
        return false;
    }
    pressure.tick_world(map, 0.02);
    pressure.attack(map);
    for _ in 0..18 {
        pressure.tick_world(map, 0.02);
    }
    if pressure.encounter.ants[0].hp != WORKER_HP - 2 * PULSE_DAMAGE || pressure.loadout.hp != PLAYER_HP - WORKER_BITE {
        return false;
    }
    let mut dodge = Game::new();
    for ant in &mut dodge.encounter.ants[1..] {
        ant.hp = 0;
    }
    dodge.pos = point(12.0, 12.0);
    dodge.encounter.ants[0] = Ant::new(point(12.0, 13.4), AntKind::Worker);
    dodge.tick_world(map, 0.01);
    dodge.pos = point(11.0, 12.0);
    for _ in 0..34 {
        dodge.tick_world(map, 0.02);
    }
    if dodge.loadout.hp != PLAYER_HP || dodge.encounter.ants[0].recovery <= 0.0 {
        return false;
    }

    let pickups = &g.chapter.definition().pickups;
    let Some((pistol, start_ammo)) =
        pickups.iter().find_map(|p| if let PickupKind::Resonator(n) = p.kind { Some((p.pos, n)) } else { None })
    else {
        return false;
    };
    g.pos = pistol;
    g.objective();
    if !g.owns_tool(Tool::Resonator)
        || g.loadout.tool != Tool::Tongue
        || g.loadout.ammo != u16::from(start_ammo)
        || g.actions.swap <= 0.0
    {
        return false;
    }
    g.tick_equip(SWAP_TIME + 0.01);
    if g.loadout.tool != Tool::Resonator {
        return false;
    }
    g.take_sounds();
    g.pos = point(12.5, 7.9);
    g.encounter.ants[0] = Ant::new(point(12.5, 10.2), AntKind::Worker);
    g.angle = FRAC_PI_2;
    g.attack(map);
    if g.loadout.ammo != u16::from(start_ammo - 1)
        || g.encounter.ants[0].hp != WORKER_HP - PULSE_DAMAGE
        || g.sounds.impact_sound != Some(Sound::Ant(AntSound::Hurt, AntVoice::Worker))
        || g.sounds.alert_sound != Some(Sound::Ant(AntSound::Alert, AntVoice::Worker))
    {
        return false;
    }
    g.actions.pulse = 0.0;
    g.actions.pulse_cd = 0.0;
    g.attack(map);
    if g.loadout.ammo != u16::from(start_ammo - 2) || g.encounter.ants[0].hp != WORKER_HP - 2 * PULSE_DAMAGE {
        return false;
    }
    g.actions.pulse = 0.0;
    g.actions.pulse_cd = 0.0;
    g.attack(map);
    if g.loadout.ammo != u16::from(start_ammo - 3)
        || g.encounter.ants[0].hp != 0
        || g.sounds.impact_sound != Some(Sound::Ant(AntSound::Death, AntVoice::Worker))
    {
        return false;
    }

    let Some((cell, cell_ammo)) =
        pickups.iter().find_map(|p| if let PickupKind::Cells(n) = p.kind { Some((p.pos, n)) } else { None })
    else {
        return false;
    };
    g.pos = cell;
    g.objective();
    g.objective();
    if g.loadout.ammo != (u16::from(start_ammo) - 3 + 2 * u16::from(cell_ammo)).min(g.loadout.cells_capacity()) {
        return false;
    }
    g.pos = point(12.5, 9.5);
    g.encounter.ants[0] = Ant::new(point(12.5, 10.2), AntKind::Guard);
    for shot in 1..=GUARD_HP.div_ceil(PULSE_DAMAGE) {
        let expected = GUARD_HP.saturating_sub(shot * PULSE_DAMAGE);
        g.actions.pulse = 0.0;
        g.actions.pulse_cd = 0.0;
        g.attack(map);
        if g.encounter.ants[0].hp != expected {
            return false;
        }
    }
    g.encounter.ants[0] = Ant::new(point(12.5, 10.2), AntKind::Guard);
    g.loadout.hp = PLAYER_HP;
    for _ in 0..44 {
        g.tick_world(map, 0.02);
    }
    g.loadout.hp == PLAYER_HP - GUARD_BITE
}
fn check_riveter_grip_poses(buffer: &mut [u32]) -> Result<(), String> {
    let mut g = Game::new();
    g.loadout.tool = Tool::Riveter;
    let mut bounds = [(HUD, 0); 6];
    let mut signature = [0u32; 6];
    for (i, sample) in [0.045, 0.25, 0.39, 0.47, 0.56, 1.0].into_iter().enumerate() {
        buffer.fill(0);
        g.actions.rivet_reload = RIVETER_COOLDOWN_TIME - RIVETER_RELOAD_TIME * sample;
        viewmodel::draw(buffer, &g, 1, 0.0);
        let last = buffer[(HUD as usize - 1) * WIDTH..HUD as usize * WIDTH].iter().filter(|pixel| **pixel != 0).count();
        if last < 44 {
            return Err(format!("Riveter loses its cuffs in pose {}", i + 1));
        }
        for y in 32..HUD {
            let row = &buffer[y as usize * WIDTH..(y as usize + 1) * WIDTH];
            if let (Some(first), Some(last)) =
                (row.iter().position(|pixel| *pixel != 0), row.iter().rposition(|pixel| *pixel != 0))
            {
                bounds[i] = (y, ((first + last) / 2) as i32);
                break;
            }
        }
        signature[i] = buffer.iter().fold(0u32, |hash, value| hash.rotate_left(5) ^ value);
    }
    let raised = &bounds[2..5];
    if raised.iter().any(|&(y, x)| (y - raised[0].0).abs() > 4 || (x - WIDTH as i32 / 2).abs() > 6)
        || signature[2] == signature[3]
        || signature[3] == signature[4]
        || signature[1] != signature[5]
        || !(2..=4).contains(&(bounds[5].0 - raised[0].0))
    {
        return Err(format!("Riveter pump must keep the centered housing steady: {bounds:?}"));
    }
    println!("Verified centered lift, distinct pump positions and continuous cuff coverage");
    Ok(())
}

#[cfg_attr(test, test)]
fn check_viewmodels() -> Result<(), String> {
    weapon_animation::check()?;
    let mut g = Game::new();
    let mut buffer = vec![0; WIDTH * HEIGHT];
    check_riveter_grip_poses(&mut buffer)?;
    for tool in [Tool::Resonator, Tool::Riveter, Tool::Repeater] {
        g.loadout.tool = tool;
        g.motion.gait = 1.0;
        for frame in 0..=63 {
            let time = frame as f32 * simulation::STEP;
            g.actions.pulse = (PULSE_TIME - time).max(0.0);
            g.actions.rivet_reload = (RIVETER_COOLDOWN_TIME - time).max(0.0);
            g.actions.repeat_cd = (combat::REPEATER_COOLDOWN - time).max(0.0);
            buffer.fill(0);
            viewmodel::draw(&mut buffer, &g, 1, time * 14.0);
            let edge = HUD as usize * WIDTH;
            let coverage = buffer[edge - WIDTH..edge].iter().filter(|&&c| c != 0).count();
            if coverage < 32 || buffer[edge..].iter().any(|&p| p != 0) {
                return Err(format!("{} loses its lower edge on frame {frame}", tool.definition().name));
            }
        }
    }
    println!("Verified all three viewmodels through recoil, stride and recovery.");
    Ok(())
}

fn preview(map: &Map, cozy: bool, equipped: bool, file: &str, position: Point, angle: f32) -> std::io::Result<()> {
    let mut g = Game::new();
    if equipped {
        g.loadout.grant(Tool::Resonator);
        g.loadout.tool = Tool::Resonator;
    }
    g.pos = position;
    g.motion.view_floor = map.floor(position);
    g.angle = angle;
    g.encounter.ants[0].heading = -1.05;
    let mut frame = vec![0; WIDTH * HEIGHT];
    render(map, &g, &mut frame, false, cozy);
    write_preview(file, frame)
}
pub(super) fn write_preview(file: &str, frame: Vec<u32>) -> std::io::Result<()> {
    use std::io::Write;
    let mut out = std::io::BufWriter::new(std::fs::File::create(file)?);
    let bytes = (WIDTH * HEIGHT * 4) as u32;
    out.write_all(b"BM")?;
    for n in [54 + bytes, 0, 54, 40, WIDTH as u32, (-(HEIGHT as i32)) as u32, 0x0020_0001, 0, bytes, 0, 0, 0, 0] {
        out.write_all(&n.to_le_bytes())?;
    }
    for pixel in frame {
        out.write_all(&pixel.to_le_bytes())?;
    }
    out.flush()
}
fn check_actor_spacing(frames: &[Game]) -> Result<(), String> {
    frames.iter().try_for_each(check_actor_spacing_frame)
}

fn check_actor_spacing_frame(g: &Game) -> Result<(), String> {
    for (index, ant) in g.encounter.ants.iter().enumerate().filter(|(i, ant)| ant.hp > 0 && g.enemy_active(*i)) {
        if distance(g.pos, ant.pos) + 0.001 < PLAYER_RADIUS + ant.radius() {
            return Err(format!("Player and enemy {index} overlap at {:.2} s", g.time));
        }
        if g.encounter.ants[..index].iter().enumerate().any(|(other_index, other)| {
            other.hp > 0
                && g.enemy_active(other_index)
                && distance(ant.pos, other.pos) + 0.001 < ant.radius() + other.radius()
        }) {
            return Err(format!("Enemy {index} overlaps another at {:.2} s", g.time));
        }
    }
    Ok(())
}

#[cfg_attr(test, test)]
fn check_bodies() -> Result<(), String> {
    let map = test_arena();
    let mut g = Game::new();
    for ant in &mut g.encounter.ants {
        ant.hp = 0;
    }
    g.pos = point(4.5, 17.5);
    g.angle = 0.0;
    g.encounter.ants[0] = Ant::new(point(5.5, 17.5), AntKind::Guard);
    g.walk_player(&map, 2.4, 0.0);
    if g.pos.x >= 5.5 || distance(g.pos, g.encounter.ants[0].pos) < PLAYER_RADIUS + g.encounter.ants[0].radius() {
        return Err("Player movement tunnels through a living ant".into());
    }
    g.encounter.ants[0].hp = 0;
    g.walk_player(&map, 2.4, 0.0);
    if g.pos.x <= 5.5 {
        return Err("A defeated ant blocks the passage".into());
    }
    g.encounter.ants[0] = Ant::new(point(5.1, 17.5), AntKind::Guard);
    g.encounter.ants[1] = Ant::new(point(6.0, 17.5), AntKind::Guard);
    g.encounter.ants[0].heading = 0.0;
    g.encounter.ants[0].charge = 0.4;
    for _ in 0..45 {
        g.tick_world(&map, 1.0 / 120.0);
        check_actor_spacing(std::slice::from_ref(&g))?;
    }
    if g.encounter.ants[0].pos.x < 5.2 || g.encounter.ants[0].pos.x >= g.encounter.ants[1].pos.x {
        return Err("Ant charge fails to stop behind another live ant".into());
    }
    Ok(())
}
pub(super) fn run() -> Result<(), String> {
    let mut args = std::env::args().skip(1);
    let option = args.next();
    let map = map();
    match option.as_deref() {
        Some("--check-foundry") => {
            check_viewmodels()?;
            linear_campaign::vest_foundry::check()?;
            return Ok(());
        }
        Some("--check-foundry-forge") => return linear_campaign::vest_foundry::check(),
        Some("--check-vault") | Some("--check-vault-pumps") => return linear_campaign::pumps::check(),
        Some("--check-spillway") => return linear_campaign::floodway::verify(),
        Some("--check-relay") | Some("--check-relay-transmitter") => return linear_campaign::transmitter::check(),
        Some("--check-survey-instruments") => return linear_campaign::survey::check(),
        Some("--check-roots-workshop") => return linear_campaign::workshop::check_roots(),
        Some("--check-amber-workshop") => return linear_campaign::workshop::check(),
        Some("--check" | "--check-cover" | "--check-secrets") => {
            check_viewmodels()?;
            check_layout()?;
            return linear_campaign::check_floorplans();
        }
        Some("--check-run") => {
            linear_campaign::check_floorplans()?;
            linear_campaign::workshop::check()?;
            linear_campaign::vest_foundry::check()?;
            linear_campaign::workshop::check_roots()?;
            linear_campaign::survey::check()?;
            linear_campaign::transmitter::check()?;
            linear_campaign::pumps::check()?;
            return linear_campaign::floodway::verify();
        }
        Some("--check-roots") => return linear_campaign::workshop::check_roots(),
        Some("--check-nursery" | "--check-combat") => {
            if !check_combat(&test_arena()) {
                return Err("Combat timing, hit, damage or pickup check failed".into());
            }
            check_bodies()?;
            check_feedback()?;
        }
        Some("--check-lost-survey") => return linear_campaign::survey::check(),
        Some("--check-save") => {
            if std::env::var_os("AARDVARKLAND_SAVE_DIR").is_none() {
                return Err("Set AARDVARKLAND_SAVE_DIR to an isolated test directory".into());
            }
            checkpoint::check()?;
            let path = checkpoint::Checkpoint::path().map_err(|e| e.to_string())?;
            for episode in linear_campaign::EPISODES {
                let mut current = episode.start().begin(None);
                for chapter in episode.chapters().skip(1) {
                    current.finished = true;
                    if current.next_chapter() != Some(chapter) {
                        return Err("Invalid chapter order".into());
                    }
                    let next = chapter.begin(Some(&current));
                    let entry = checkpoint::Checkpoint::after_exit(&current, Some(&next));
                    entry.write(&path).map_err(|e| e.to_string())?;
                    checkpoint::verify_new_process(entry)?;
                    current = next;
                }
                current.finished = true;
                if current.next_chapter().is_some() {
                    return Err("Unexpected chapter after the finale".into());
                }
                let complete = checkpoint::Checkpoint::after_exit(&current, None);
                complete.write(&path).map_err(|e| e.to_string())?;
                checkpoint::verify_new_process(complete)?;
            }
        }
        Some("--preview-sounds") => menu::preview_sounds()?,
        Some("--preview-keybinds") => menu::preview_keybinds()?,
        Some("--preview-menu") => menu::preview(checkpoint::Checkpoint::path().as_deref().ok())?,
        Some("--probe-checkpoint") => {
            let path = checkpoint::Checkpoint::path().map_err(|error| error.to_string())?;
            let saved = checkpoint::Checkpoint::load(&path).map_err(|e| e.to_string())?.ok_or("No checkpoint")?;
            println!("{:?}", saved.resume().as_ref().map(checkpoint::Checkpoint::from_entry).unwrap_or(saved));
        }
        Some("--check-feedback") => check_feedback()?,
        Some("--preview-update-screen") => menu::preview_update()?,
        Some("--preview-portraits") => {
            let map = Chapter::Relay.layout();
            let mut g = Chapter::Relay.begin(None);
            for (index, (hp, hurt)) in [
                (100, 0.0),
                (85, 0.0),
                (70, 0.0),
                (55, 0.0),
                (40, 0.0),
                (25, 0.0),
                (9, 0.0),
                (0, 0.0),
                (86, 0.19),
                (9, 0.19),
            ]
            .into_iter()
            .enumerate()
            {
                g.loadout.hp = hp;
                g.feedback.hurt = hurt;
                g.feedback.portrait_hurt = hurt;
                g.feedback.hurt_side = if hp == 86 { -1.0 } else { 1.0 };
                g.feedback.death_age = 0.6;
                let mut frame = vec![0; WIDTH * HEIGHT];
                render(&map, &g, &mut frame, false, true);
                write_preview(&format!("portrait-{index}.bmp"), frame).map_err(|error| error.to_string())?;
            }
        }
        Some("--check-audio") => {
            audio::check_device().map_err(|error| error.to_string())?;
            println!("The default audio device accepted a test buffer.");
        }
        Some("--check-viewmodels") => check_viewmodels()?,
        Some("--check-window") => {
            let g = Game::new();
            let mut frame = vec![0; WIDTH * HEIGHT];
            render(&map, &g, &mut frame, false, true);
            desktop::check_window(&frame)?;
            println!("A hidden game window presented the 1056 × 594 frame without grabbing input.");
        }
        Some("--check-sectors") => check_sectors()?,
        Some("--preview-sectors") => preview_sectors()?,
        Some("--preview-exits") => preview_exits()?,
        Some("--preview-episode-controls") => preview_episode_controls()?,
        Some("--preview-combat-audio") => preview_combat_audio()?,
        Some("--check-assets") => check_layout()?,

        Some(
            "--preview" | "--preview-dark" | "--preview-light" | "--preview-cozy" | "--preview-map"
            | "--preview-nursery" | "--preview-armor" | "--preview-enemy" | "--preview-vault",
        ) => {
            let entry = Chapter::Burrow.definition();
            let name = option.as_deref().unwrap();
            let file = format!("AmberRun-{}.bmp", name.trim_start_matches("--"));
            preview(
                &map,
                !matches!(name, "--preview" | "--preview-light"),
                name != "--preview",
                &file,
                entry.entry,
                entry.angle,
            )
            .map_err(|e| e.to_string())?;
        }
        Some("--preview-workshop") => {
            let (pos, angle) = {
                let bench = linear_campaign::mission(Chapter::Burrow).workshop.expect("Amber workshop");
                let (x, y) = bench.panel(linear_campaign::workshop::Station::Vise);
                (point(x as f32 - 3.7, y as f32 + 1.0), 0.0)
            };
            preview(&map, true, false, "AmberRun-Workshop.bmp", pos, angle).map_err(|e| e.to_string())?;
        }
        Some("--preview-music") => {
            std::fs::write("AmberRun-Burrow-Breakbeat.wav", audio::wave(music::samples(music::Track::Burrow)))
                .map_err(|error| error.to_string())?
        }
        Some("--preview-route-landmarks") => {
            for chapter in Chapter::all() {
                let mission = linear_campaign::mission(chapter);
                let mut views = Vec::new();
                for f in &mission.facades {
                    let (dx, dy) = (f.face.0 as f32, f.face.1 as f32);
                    let depth = match f.kind {
                        linear_campaign::Feature::Vista => 7.5,
                        linear_campaign::Feature::Workshop => 5.3,
                        _ => 4.5,
                    };
                    let offset = if f.width % 2 == 0 { 0.5 } else { 0.0 };
                    views.push((
                        point(
                            f.wall.0 as f32 + 0.5 - dx * depth + dy * offset,
                            f.wall.1 as f32 + 0.5 - dy * depth - dx * offset,
                        ),
                        dy.atan2(dx),
                    ));
                }
                if let Some(bank) = mission.definition.landmarks.iter().find(|l| l.label == "Pump bank") {
                    views
                        .push((point(bank.tile.0 as f32 + 0.5, bank.tile.1 as f32 - 1.5), std::f32::consts::FRAC_PI_2));
                }
                for (index, (pos, angle)) in views.into_iter().enumerate() {
                    let map = chapter.layout();
                    let mut game = chapter.begin(None);
                    game.pos = pos;
                    game.angle = angle;
                    game.time = 120.0;
                    for ant in &mut game.encounter.ants {
                        ant.active = false;
                    }
                    game.map_progress.door = OPEN_TIME;
                    game.map_progress.sector_gates = [OPEN_TIME; 3];
                    let level = game.level(&map);
                    game.motion.view_floor = level.floor(pos);
                    let mut frame = vec![0; WIDTH * HEIGHT];
                    render(&level, &game, &mut frame, false, true);
                    let file = format!("previews/landmark-{}-{index}.bmp", chapter.save_id());
                    write_preview(&file, frame).map_err(|error| error.to_string())?;
                }
            }
        }
        Some("--preview-map-review") => {
            for chapter in Chapter::all() {
                let map = chapter.layout();
                let game = chapter.begin(None);
                let mut frame = vec![0; WIDTH * HEIGHT];
                render(&map, &game, &mut frame, false, true);
                let file = format!("previews/review-{}.bmp", chapter.save_id());
                write_preview(&file, frame).map_err(|error| error.to_string())?;
            }
        }
        Some("--survey") => play(Some(Chapter::Survey))?,
        Some("--check-bodies") => check_bodies()?,
        Some("--preview-weapon-poses") => {
            let mut g = Chapter::Burrow.begin(None);
            let level = g.level(&map);
            g.time = 60.0;
            g.loadout.rivets = 30;
            g.loadout.ammo = 90;
            for tool in [Tool::Resonator, Tool::Riveter, Tool::Repeater] {
                g.loadout.grant(tool);
            }
            for (tool, samples) in [
                (Tool::Resonator, &[0.0, 0.23, 0.50, 1.0][..]),
                (Tool::Riveter, &[0.0, 0.045, 0.25, 0.39, 0.47, 0.56, 1.0][..]),
                (Tool::Repeater, &[0.0, 0.18, 0.55, 1.0][..]),
            ] {
                g.loadout.tool = tool;
                let name = tool.definition().name;
                for (i, &sample) in samples.iter().enumerate() {
                    match tool {
                        Tool::Riveter => g.actions.rivet_reload = RIVETER_COOLDOWN_TIME - RIVETER_RELOAD_TIME * sample,
                        Tool::Resonator => g.actions.pulse = PULSE_TIME * (1.0 - sample),
                        Tool::Repeater => g.actions.repeat_cd = combat::REPEATER_COOLDOWN * (1.0 - sample),
                        Tool::Tongue => unreachable!(),
                    }
                    let mut frame = vec![0; WIDTH * HEIGHT];
                    render(&level, &g, &mut frame, false, true);
                    write_preview(&format!("{name}-Pose-{}.bmp", i + 1), frame).map_err(|e| e.to_string())?;
                }
            }
        }

        Some("--preview-foundry" | "--preview-entry-armor") => {
            let mut g = Chapter::Foundry.begin(None);
            let m = g.chapter.layout();
            let mut frame = vec![0; WIDTH * HEIGHT];
            g.pos = linear_campaign::vest_foundry::rack();
            g.pos.x -= 2.0;
            g.angle = 0.0;
            g.motion.view_floor = m.floor(g.pos);
            render(&m, &g, &mut frame, false, true);
            write_preview("Foundry.bmp", frame).map_err(|e| e.to_string())?;
        }
        Some("--foundry") => play(Some(Chapter::Foundry))?,
        Some("--roots") => play(Some(Chapter::Roots))?,
        Some("--relay") => play(Some(Chapter::Relay))?,
        Some("--vault") => play(Some(Chapter::Vault))?,
        Some("--spillway") => play(Some(Chapter::Spillway))?,
        Some(s) if s.starts_with("--check") => return Err(format!("Unknown check {s}")),
        _ => play(None)?,
    }
    Ok(())
}

#[cfg(test)]
mod tool_wheel_tests {
    use super::*;

    #[test]
    fn wheel_wraps_both_directions_and_skips_locked_gear() {
        let mut game = Game::new();
        assert!(game.cycled_tool(1).is_none());
        game.loadout.grant(Tool::Riveter);
        assert!(game.cycled_tool(1) == Some(Tool::Riveter));
        game.loadout.tool = Tool::Riveter;
        game.loadout.grant(Tool::Resonator);
        assert!(game.cycled_tool(-1) == Some(Tool::Resonator));
        game.loadout.tool = Tool::Resonator;
        assert!(game.cycled_tool(2) == Some(Tool::Tongue));
    }
}

#[test]
fn isolated_combat_timing() {
    assert!(check_combat(&test_arena()));
}
