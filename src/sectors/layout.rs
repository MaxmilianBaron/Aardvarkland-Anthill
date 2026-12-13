use super::*;

pub(crate) fn plan(chapter: Chapter) -> &'static Plan {
    if !linear_campaign::reference_fixtures() { return &linear_campaign::mission(chapter).plan; }
    match chapter {
        Chapter::Burrow => &BURROW,
        Chapter::Foundry => &FOUNDRY,
        Chapter::Roots => &ROOTS,
        Chapter::Relay => &RELAY,
        Chapter::Vault => &VAULT,
        Chapter::Spillway => &SPILLWAY,
        Chapter::Survey => &SURVEY,
    }
}

// Secure the service intake, cross the nursery, then bring amber back through the workshop.
const BURROW: Plan = Plan {
    links: [
        Link { destination: "Service Intake", panel: (6, 21), stand: point(6.5, 20.5), gate_groups: &[&[(2, 12), (3, 12), (4, 12), (5, 12), (6, 12), (7, 12), (10, 17), (10, 18), (10, 19)]] },
        Link { destination: "Amber Workshop", panel: (13, 9), stand: point(12.5, 9.5), gate_groups: &[&[(22, 8), (22, 9), (22, 10), (22, 11), (22, 12), (22, 13), (22, 14), (22, 15), (22, 16), (22, 17), (22, 18), (22, 19)]] },
        Link { destination: "Shaft Passage", panel: (30, 5), stand: point(29.5, 5.5), gate_groups: &[burrow::DEFINITION.exit.door.tiles, forward_route::AMBER_SHORTCUT] },
    ],
    exit: Terminal::new(forward_route::wing(Chapter::BURROW).terminal(), (0, 1)),
    room: Room {
        name: "Tool bench", bounds: (32, 3, 35, 8), throat: &[(30, 6), (31, 6)],
        pillar: (33, 7), landmark: (34, 6), style: Style::Service,
    },
};

// Fork at the mould store, open the two casting approaches, then discharge into the cooling channel.
const FOUNDRY: Plan = Plan {
    links: [
        Link { destination: "Casting Courts", panel: (27, 32), stand: point(26.5, 32.5), gate_groups: &[&[(24, 24), (25, 24), (26, 24), (25, 38), (26, 38), (27, 38)]] },
        Link { destination: "Cooling Galleries", panel: (42, 15), stand: point(41.5, 15.5), gate_groups: &[&[(45, 11), (45, 12), (45, 14), (45, 15), (45, 16), (45, 17), (44, 44), (44, 45), (44, 46), (44, 47), (44, 48), (44, 50), (44, 51)]] },
        Link { destination: "Discharge Channel", panel: (68, 22), stand: point(69.5, 22.5), gate_groups: &[&[(67, 40), (67, 41), (60, 42), (61, 42), (62, 42), (63, 42), (58, 46), (58, 47), (58, 48)]] },
    ],
    exit: Terminal::new(forward_route::wing(Chapter::FOUNDRY).terminal(), (0, 1)),
    room: Room {
        name: "Cooling annex", bounds: (65, 9, 73, 14), throat: &[(69, 16), (69, 15)],
        pillar: (70, 12), landmark: (69, 10), style: Style::Service,
    },
};

// Read the split root in the entrance clearing; the resin approach and seed shortcut meet beyond it.
const ROOTS: Plan = Plan {
    links: [
        Link { destination: "Resin Spring", panel: (55, 45), stand: point(54.5, 45.5), gate_groups: &[&[(54, 36), (55, 36), (56, 36), (45, 40), (45, 41), (45, 43), (45, 44), (45, 45), (45, 46), (45, 47)]] },
        Link { destination: "Root Crown", panel: (34, 50), stand: point(33.5, 50.5), gate_groups: &[&[(20, 26), (21, 26), (22, 26)], roots::SHORTCUT_GATES] },
        Link { destination: "Root Seal", panel: (55, 13), stand: point(54.5, 13.5), gate_groups: &[roots::DEFINITION.exit.door.tiles] },
    ],
    exit: Terminal::new(forward_route::wing(Chapter::ROOTS).terminal(), (0, 1)),
    room: Room {
        name: "Sap cistern", bounds: (33, 4, 39, 8), throat: &[(36, 10), (36, 9)],
        pillar: (37, 7), landmark: (36, 5), style: Style::Archive,
    },
};

// The listening gallery and the cable shaft feed separate entrances into the antenna hall.
const RELAY: Plan = Plan {
    links: [
        Link { destination: "Listening Gallery", panel: (23, 38), stand: point(23.5, 39.5), gate_groups: &[&[(22, 32), (23, 32), (24, 32), (25, 32), (35, 45), (35, 46), (35, 47)]] },
        Link { destination: "Antenna Hall", panel: (18, 17), stand: point(19.5, 17.5), gate_groups: &[&[(32, 20), (32, 21), (32, 22), (32, 23), (43, 35), (44, 35), (45, 35), (46, 35), (53, 44), (53, 45), (53, 46), (53, 47), (53, 49), (53, 50), (53, 51)]] },
        Link { destination: "Relay Outflow", panel: (65, 11), stand: point(65.5, 12.5), gate_groups: &[relay::DEFINITION.exit.door.tiles] },
    ],
    exit: Terminal::new(forward_route::wing(Chapter::RELAY).terminal(), (0, 1)),
    room: Room {
        name: "Coil store", bounds: (61, 43, 66, 50), throat: &[(59, 47), (60, 47)],
        pillar: (63, 48), landmark: (65, 47), style: Style::Service,
    },
};

// The receiving hall distributes traffic to the service ring; pressure piers divide the broad pump gates.
const VAULT: Plan = Plan {
    links: [
        Link { destination: "Service Ring", panel: (82, 95), stand: point(82.5, 96.5), gate_groups: &[&[(99, 94), (99, 95), (61, 96), (99, 96), (61, 97), (99, 97), (61, 98), (99, 99), (61, 100), (99, 100), (61, 101), (99, 101), (61, 102), (99, 102), (61, 103)]] },
        Link { destination: "Pressure Galleries", panel: (27, 48), stand: point(26.5, 48.5), gate_groups: &[&[(21, 43), (22, 43), (23, 43), (24, 43), (25, 43), (28, 43), (29, 43), (30, 43), (32, 43), (35, 43), (36, 43), (37, 43), (38, 43), (39, 43), (42, 43), (43, 43), (44, 43), (45, 43), (48, 43), (49, 43), (50, 43), (65, 58), (65, 59), (65, 60), (65, 61), (65, 62), (65, 63), (65, 64), (65, 65), (65, 66), (65, 67), (65, 68), (65, 69), (102, 94), (102, 95), (102, 96), (102, 97), (102, 98), (102, 99), (102, 100), (102, 101), (102, 102)]] },
        Link { destination: "Vault Outflow", panel: (135, 30), stand: point(134.5, 30.5), gate_groups: &[signal_vault::DEFINITION.exit.door.tiles] },
    ],
    exit: Terminal::new(forward_route::wing(Chapter::VAULT).terminal(), (0, 1)),
    room: Room {
        name: "Condenser bay", bounds: (39, 83, 49, 90), throat: &[(44, 92), (44, 91)],
        pillar: (45, 87), landmark: (44, 84), style: Style::Service,
    },
};

// The basin controls both sluice routes. The west winch then opens the bridge and covered walk.
const SPILLWAY: Plan = Plan {
    links: [
        Link { destination: "Sluice Basin", panel: (53, 58), stand: point(52.5, 58.5), gate_groups: &[&[(37, 45), (37, 46), (72, 47), (37, 51), (37, 52), (37, 54), (67, 54), (37, 55), (67, 55), (37, 57), (37, 58)]] },
        Link { destination: "Spillway Crossings", panel: (27, 49), stand: point(27.5, 48.5), gate_groups: &[spillway::CROSSINGS[1].tiles, spillway::CROSSINGS[0].tiles] },
        Link { destination: "Lower Spillway", panel: (65, 22), stand: point(65.5, 21.5), gate_groups: &[spillway::DEFINITION.exit.door.tiles] },
    ],
    exit: Terminal::new(forward_route::wing(Chapter::SPILLWAY).terminal(), (0, 1)),
    room: Room {
        name: "Winch gallery", bounds: (26, 43, 34, 48), throat: &[(30, 50), (30, 49)],
        pillar: (31, 46), landmark: (30, 44), style: Style::Service,
    },
};

// The first echo mark belongs to the green survey loop; re-enter the upper workshop for the vent mark.
const SURVEY: Plan = Plan {
    links: [
        Link { destination: "Survey Loop", panel: (25, 44), stand: point(25.5, 45.5), gate_groups: &[&[(26, 45), (26, 46), (26, 47), (26, 48)]] },
        Link { destination: "Marker Galleries", panel: (31, 41), stand: point(31.5, 42.5), gate_groups: &[&[(19, 22), (20, 22), (21, 22), (22, 22), (46, 36), (47, 36), (48, 36), (49, 36), (50, 36), (51, 36), (52, 36)]] },
        Link { destination: "Return Arch", panel: (61, 43), stand: point(61.5, 44.5), gate_groups: &[&[(37, 52), (38, 52), (39, 52), (40, 52), (52, 55), (52, 56), (52, 57), (52, 58)]] },
    ],
    exit: Terminal::new(forward_route::wing(Chapter::SURVEY).terminal(), (0, 1)),
    room: Room {
        name: "Survey workshop", bounds: (35, 5, 41, 9), throat: &[(38, 11), (38, 10)],
        pillar: (39, 8), landmark: (38, 6), style: Style::Archive,
    },
};


#[cfg(test)]
mod tests {
    use super::*;

    type Cell = (usize, usize);
    type Bounds = (usize, usize, usize, usize);

    struct Flank {
        chapter: Chapter,
        footprint: &'static [Bounds],
        entry: Cell,
        return_to: Cell,
        pinch: Bounds,
    }

    // Keep the real alternative available even if a later edit blocks a staircase or closes a gate.
    #[test]
    fn each_service_loop_has_two_independent_walkable_paths() {
        use Chapter::*;
        let flanks = [
            Flank { chapter: Burrow, footprint: &[(33,8,34,13), (27,12,34,13)],
                entry: (33,8), return_to: (27,13), pinch: (33,10,34,10) },
            Flank { chapter: Foundry, footprint: &[(44,27,47,27), (44,27,45,37), (44,36,50,37)],
                entry: (47,27), return_to: (50,37), pinch: (44,33,45,33) },
            Flank { chapter: Roots, footprint: &[(14,35,17,36), (13,35,14,42), (13,42,22,43)],
                entry: (17,35), return_to: (22,43), pinch: (13,40,14,40) },
            Flank { chapter: Relay, footprint: &[(49,29,53,30), (52,29,53,36), (53,35,59,36)],
                entry: (49,29), return_to: (57,36), pinch: (52,33,53,33) },
            Flank { chapter: Vault, footprint: &[(48,84,55,86), (53,84,55,95), (53,94,59,96)],
                entry: (48,85), return_to: (58,96), pinch: (53,90,55,90) },
            Flank { chapter: Spillway, footprint: &[(33,45,39,46), (38,45,39,52), (37,51,41,52)],
                entry: (33,46), return_to: (41,52), pinch: (38,49,39,49) },
            Flank { chapter: Survey, footprint: &[(29,7,35,8), (29,7,30,14), (29,13,34,14)],
                entry: (35,7), return_to: (33,14), pinch: (29,11,30,11) },
        ];
        let center = |(x, y): Cell| point(x as f32 + 0.5, y as f32 + 0.5);
        for flank in flanks {
            let mut main_path = flank.chapter.layout();
            let mut service_path = main_path;
            for (y, row) in service_path.iter_mut().enumerate() {
                for (x, tile) in row.iter_mut().enumerate() {
                    if !flank.footprint.iter().any(|&(l,t,r,b)| (l..=r).contains(&x) && (t..=b).contains(&y)) {
                        *tile = b'#';
                    }
                }
            }
            let from = center(flank.entry);
            let to = center(flank.return_to);
            let path = route(&service_path, from, to, true);
            let mut actor = from;
            for step in path {
                let displacement = (step.x - actor.x, step.y - actor.y);
                walk(&service_path, &mut actor, displacement.0, displacement.1, true);
            }
            assert!(distance(actor,to) < 0.02, "{} service passage is blocked", flank.chapter.title());
            let (l,t,r,b) = flank.pinch;
            for y in t..=b {
                service_path[y][l..=r].fill(b'#');
                main_path[y][l..=r].fill(b'#');
            }
            assert!(route(&service_path,from,to,true).is_empty(), "{} misses its choke point", flank.chapter.title());
            assert!(!route(&main_path,from,to,true).is_empty(), "{} has no alternate path", flank.chapter.title());
        }
    }
}
