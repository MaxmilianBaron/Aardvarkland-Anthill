//! Assemble the Ancient Burrow route, encounters and landmarks.
use super::*;

pub(super) fn build(chapter: Chapter) -> Mission {
    use itineraries::SetPiece;
    use PickupKind::*;
    let spec = chapter.spec();
    let design = itineraries::itinerary(chapter);
    let rooms = design.rooms;
    let heights = passages::elevations(chapter);
    let zone = |i| design.boundaries.iter().filter(|&&boundary| i > boundary).count();
    let mut b = Builder {
        tiles: [[b'#'; W]; H],
        geometry: Geometry::boxed_flat(),
        spawns: Vec::new(),
        pickups: Vec::new(),
        waves: Vec::new(),
        secrets: Vec::new(),
        landmarks: Vec::new(),
    };
    let mut arrivals = vec![(0, rooms[0].center.1); rooms.len()];
    let mut crossings = Vec::new();
    let mut seed_gate = None;
    for i in 0..rooms.len() - 1 {
        let gate = design.boundaries.iter().position(|&n| n == i);
        if let Some(crossing) = passages::connect(
            &mut b,
            chapter,
            rooms,
            i,
            (heights[zone(i)], heights[zone(i + 1)]),
            gate,
            &mut arrivals[i + 1],
        ) {
            crossings.push(crossing);
        }
    }
    if let Some(i) = rooms.iter().position(|r| r.set_piece == SetPiece::SeedVault) {
        seed_gate = Some(passages::seed_cut(&mut b, rooms[i], rooms[i + 1], heights[zone(i)]));
    }
    let mut facades = Vec::new();
    let mut workshop = None;
    for (i, &room) in rooms.iter().enumerate() {
        passages::carve_room(&mut b, room, heights[zone(i)]);
        b.landmarks.push(Landmark { tile: (room.center.0 as i32, room.center.1 as i32), label: room.name });
    }
    let (first_x, first_y) = rooms[0].center;
    let lip = first_x - rooms[0].radius.0;
    let start_x = if chapter == Chapter::Burrow { 3 } else { lip - 10 };
    let entry = center((start_x, first_y));
    b.room((start_x - 2, first_y - 1, lip + 2, first_y + 1), 1.62);
    if chapter == Chapter::Burrow {
        burrow::hearth::carve(&mut b.tiles);
        b.geometry.set_ceiling(burrow::hearth::ROOM, burrow::hearth::CEILING);
        b.secrets.push(burrow::hearth::SECRET);
        b.landmarks.push(Landmark { tile: burrow::hearth::LANDMARK, label: burrow::hearth::NAME });
    }
    for (i, &room) in rooms.iter().enumerate() {
        furnishings::furnish(&mut b, room, chapter, heights[zone(i)], &mut facades);
        if room.set_piece.has_bench() {
            let bench = workshop::Bench::install(&mut b, room, heights[zone(i)]);
            facades.push(bench.0);
            workshop = Some(bench);
        }
    }
    let final_room = *rooms.last().unwrap();
    let exit = furnishings::outlet(&mut b, final_room, chapter, heights[3], &mut facades);
    let inscription = center(
        rooms
            .iter()
            .find(|room| matches!(room.set_piece, itineraries::SetPiece::Overlook(..)))
            .expect("A chapter needs a lookout for its field note")
            .center,
    );
    let mut drawbridge = None;
    let wave_count = spec.waves;
    let patrols = spec
        .enemies
        .checked_sub(usize::from(spec.boss) + WAVE_SIZE * wave_count)
        .expect("enemy budget below reserved waves and boss");
    let beats: Vec<_> = rooms.iter().enumerate().map(|(i, _)| chambers::pressure(chapter, zone(i), i)).collect();
    let mass = beats.iter().sum::<usize>();
    let mut spent = 0;
    let mut first_store = None;
    let mut markers = [(0, 0); 3];
    let mut receiver_stands = Vec::new();
    let mut transmitter_panel = None;
    for (i, &room) in rooms.iter().enumerate() {
        let stage = zone(i);
        let (x, y) = room.center;
        let floor = heights[stage];
        let first_in_zone = i == 0 || design.boundaries.contains(&(i - 1));
        if i == 0 {
            match chapter {
                Chapter::Burrow => {
                    // The gate is a safe introduction. Healing starts beyond the watch patrol.
                    b.stock((lip + 2, first_y), Resonator(38));
                }
                Chapter::Foundry => b.stock((start_x + 7, first_y), VestLiner),
                _ => b.stock((start_x + 6, first_y), Cells(45)),
            }
        }
        if room.provisions || first_in_zone {
            let store = furnishings::provision(&mut b, room, floor, chapter, stage, first_in_zone);
            first_store.get_or_insert(store);
        }
        if room.set_piece.has_bench() {
            let bench = workshop.expect("Workshop geometry must precede its recipe");
            if matches!(room.set_piece, SetPiece::AmberWorkbench | SetPiece::RootWorkshop) {
                b.stock(bench.delivery(), WorkshopStock);
            }
        }
        if room.set_piece == SetPiece::Transmitter {
            let (stand, panel) =
                furnishings::instrument_panel(&mut b, room, transmitter::MATERIAL, "Carrier and phase controls");
            receiver_stands.push(stand);
            transmitter_panel = Some(panel);
        }
        if i == design.boundaries[0] + 2 && chapter != Chapter::Burrow {
            furnishings::secret_cache(&mut b, room, floor, chapter);
        }

        let is_boss = matches!(room.set_piece, SetPiece::WardenGallery | SetPiece::RegentBasin);
        if matches!(room.set_piece, SetPiece::CoveredFloodway | SetPiece::WardenGallery) {
            let bx = x + 3;
            drawbridge = Some(((bx, y), 2));
            b.geometry.set_floor((bx - 2, y - 2, bx + 2, y + 2), floor);
        }
        if room.set_piece == SetPiece::RegentBasin {
            b.stock((x - 3, y - 1), Vest(50));
            b.stock((x - 3, y + 1), Cells(48));
        }
        let count = (spent + beats[i]) * patrols / mass - spent * patrols / mass;
        spent += beats[i];
        // Position melee near cover and stagger ranged sentries behind the chamber's centre.
        let (rx, ry) = room.radius;
        for n in 0..count {
            let role = if i == 0 && chapter == Chapter::Burrow { 1 } else { (i + 2 * n) % 5 };
            let side = if n % 2 == 0 { 1 } else { -1 };
            // Use the entry threshold as the near side even on westbound return galleries.
            let (ax, ay) = arrivals[i];
            let across = x.abs_diff(ax) >= y.abs_diff(ay);
            let direction =
                if across { (x as isize - ax as isize).signum() } else { (y as isize - ay as isize).signum() };
            let depth = if across { rx } else { ry } as isize;
            let forward = if matches!(role, 0 | 3) { depth / 2 } else { -depth / 3 };
            let flank = side * (2 + (n % 3) as isize);
            let (dx, dy) = if across { (forward * direction, flank) } else { (flank, forward * direction) };
            let target = (x.wrapping_add_signed(dx), y.wrapping_add_signed(dy));
            let candidates = (x - rx + 1..x + rx).flat_map(|cx| (y - ry + 1..y + ry).map(move |cy| (cx, cy)));
            let at = candidates
                .filter(|&(cx, cy)| {
                    b.tiles[cy][cx] == b'.'
                        && ax.abs_diff(cx) + ay.abs_diff(cy) > 3
                        && (!is_boss || cx.abs_diff(x) + cy.abs_diff(y) > 2)
                        && b.spawns.iter().all(|other| distance(other.pos, center((cx, cy))) > 1.1)
                        && b.pickups.iter().all(|p| distance(p.pos, center((cx, cy))) > 1.1)
                })
                .min_by_key(|&(cx, cy)| cx.abs_diff(target.0) + cy.abs_diff(target.1))
                .expect("Room has room for its patrol");
            let buried = n % 4 == 2
                && i % 3 == 1
                && stage < 3
                && b.spawns
                    .iter()
                    .filter(|s| matches!(s.when, Activation::Buried))
                    .all(|s| distance(s.pos, center(at)) >= 1.8);
            b.encounter(center(at), role, buried);
        }
        if is_boss {
            b.boss(center((x, y)), chapter == Chapter::Spillway);
        }
        if room.set_piece == SetPiece::WardenGallery {
            b.stock((x, y), RelayCrystal);
        }
        if chapter != Chapter::Vault && stage == 3 && b.waves.len() < wave_count {
            b.wave(room.center, Activation::Always);
        }
        if i == design.boundaries[2]
            || room.set_piece == SetPiece::SeedVault
            || room.set_piece == SetPiece::SurveyArchive
        {
            let object = match chapter {
                Chapter::Burrow => Some(MissionItem::AmberCore),
                Chapter::Roots if room.set_piece == SetPiece::SeedVault => Some(MissionItem::RootSeed),
                Chapter::Vault => Some(MissionItem::SignalCore),
                Chapter::Relay => Some(MissionItem::RelayLedger),
                Chapter::Survey if room.set_piece == SetPiece::SurveyArchive => Some(MissionItem::SurveyNotebook),
                _ => None,
            };
            if let Some(item) = object {
                if room.set_piece == SetPiece::SeedVault {
                    let gate = seed_gate.expect("Seed vault has a root passage");
                    b.stock((gate.0 - 3, gate.1), ObjectiveItem(item));
                } else {
                    b.stock((x, y + 1), ObjectiveItem(item));
                }
            }
        }
        if matches!(room.set_piece, SetPiece::CoreChamber | SetPiece::VentCourt) {
            b.wave(room.center, Activation::Objective);
        }
        if room.set_piece == SetPiece::DataStation {
            let (stand, panel) = furnishings::survey_station(&mut b, room, stage);
            markers[stage] = panel;
            receiver_stands.push(stand);
        }
    }
    assert_eq!(b.waves.len(), wave_count, "{} red sector needs enough distinct burrows", chapter.title());
    let (bounds, landmark) = first_store.expect("The entry ward has a supply chamber");
    let plan = sectors::Plan {
        links: crossings.try_into().ok().unwrap(),
        exit: exit.terminal,
        room: sectors::Room { name: "Supply station", bounds, landmark },
    };
    let reliefs = furnishings::mount_reliefs(&b, chapter, rooms);
    let extent = passages::extent(&b);
    // Each cached map shares its immutable heights across every frame and restart.
    static HEIGHTS: [OnceLock<Box<Geometry>>; Chapter::COUNT] = [const { OnceLock::new() }; Chapter::COUNT];
    let geometry = HEIGHTS[chapter.index()].get_or_init(|| b.geometry).as_ref();
    let map = Map::new(b.tiles, geometry);
    let mut occupied: Vec<_> =
        b.spawns.iter().filter(|s| matches!(s.when, Activation::Buried)).map(|s| s.pos).collect();
    for wave in &mut b.waves {
        let mut vents = Vec::new();
        for (dx, dy) in [
            (4, 0),
            (-4, 0),
            (0, 4),
            (0, -4),
            (3, 3),
            (-3, -3),
            (-3, 3),
            (3, -3),
            (2, 4),
            (-2, 4),
            (2, -4),
            (-2, -4),
            (4, 2),
            (-4, 2),
            (4, -2),
            (-4, -2),
        ] {
            let at = point(wave.stand.x + dx as f32, wave.stand.y + dy as f32);
            if clear(&map, at, false)
                && visible(&map, wave.stand, at, false)
                && occupied.iter().all(|&other| distance(other, at) >= 1.8)
            {
                vents.push(at);
                occupied.push(at);
                if vents.len() == wave.count {
                    break;
                }
            }
        }
        assert_eq!(vents.len(), wave.count, "{} burrow {:?}", chapter.title(), wave.stand);
        wave.vents = vents.into_boxed_slice();
    }
    assert_eq!(
        b.spawns.len() + b.waves.len() * WAVE_SIZE,
        spec.enemies,
        "Unexpected encounter count in {}",
        spec.title
    );
    let definition = MapDefinition {
        entry,
        angle: 0.0,
        geometry,
        map_extent: extent,
        spawns: b.spawns.into_boxed_slice(),
        waves: b.waves.into_boxed_slice(),
        pickups: b.pickups.into_boxed_slice(),
        landmarks: b.landmarks.into_boxed_slice(),
        secrets: b.secrets.into_boxed_slice(),
        carry_min_cells: spec.minimum_cells,
        exit: Exit {
            door: Door::sliding(exit.lever, exit.shutter, b'F'),
            lever: true,
            requires: spec.requires,
            required_label: spec.required_label,
            status: spec.status,
            results: spec.results,
        },
    };
    Mission {
        map,
        definition,
        plan,
        transmitter_panel,
        inscription,
        seed_gate,
        markers,
        receiver_stands,
        facades,
        drawbridge,
        workshop,
        reliefs,
    }
}
