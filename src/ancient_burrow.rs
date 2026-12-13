use super::*;

pub(super) const TITLE: &str = "Ancient Burrow";
// The centre tile is a low-ceiling passage through a three-tile facade.
pub(super) const ORIGIN_ROW: usize = 15;
pub(super) const ORIGIN_LEFT: usize = 3;
pub(super) const ORIGIN_ENTRY: Point = point(4.5, 20.45);
pub(super) const ORIGIN_ROOF: f32 = 2.18;
pub(super) const ORIGIN_CLEARANCE: f32 = 1.33;
const BREACH_X: usize = 133;
const BREACH_SPAN: usize = 3;

type Area = (usize, usize, usize, usize);
type Carving = (usize, usize, u8);

const FORUM_RELIEF: u8 = 0x80;
const BALCONY_RELIEF: u8 = 0x81;
const TONGS_RELIEF: u8 = 0x82;
const HAMMER_RELIEF: u8 = 0x83;
const SEED_RELIEF: u8 = 0x84;
const ROOTS_RELIEF: u8 = 0x85;
const BELL_RELIEF: u8 = 0x86;
const CORE_RELIEF: u8 = 0x87;
const SLUICE_RELIEF: u8 = 0x88;
const NOTEBOOK_RELIEF: u8 = 0x89;
const PLUMB_RELIEF: u8 = 0x8a;
const ROSETTE_RELIEF: u8 = 0x8b;

#[derive(Clone, Copy)]
enum Side { North, East, South, West }

impl Side {
    fn normal(self) -> (i32, i32) {
        match self {
            Self::North => (0, -1),
            Self::East => (1, 0),
            Self::South => (0, 1),
            Self::West => (-1, 0),
        }
    }
}

pub(super) struct ReliefPanel {
    tag: u8,
    start: (i32, i32),
    width: i32,
    front: Side,
}

const fn panel(tag: u8, start: (i32, i32), width: i32, front: Side) -> ReliefPanel {
    ReliefPanel { tag, start, width, front }
}

pub(super) fn reliefs(chapter: Chapter) -> &'static [ReliefPanel] {
    use Side::*;
    match chapter {
        Chapter::Burrow => const { &[
            panel(b'i', (17, 37), 2, South), // Stonecutters' Cloister
            panel(b't', (28, 44), 3, South), // Forum entrance
            panel(b'u', (14, 56), 2, North), // Stonecutters' workshop
            panel(FORUM_RELIEF, (25, 58), 3, North),
            panel(BALCONY_RELIEF, (40, 60), 3, North),
        ] },
        Chapter::Foundry => const { &[
            panel(b'y', (47, 77), 3, West),
            panel(b'x', (36, 78), 3, South),
            panel(TONGS_RELIEF, (59, 89), 3, North),
            panel(HAMMER_RELIEF, (87, 95), 3, West),
        ] },
        Chapter::Roots => const { &[
            panel(b'H', (48, 48), 3, North), // Main junction near the Seed Cradle
            panel(b'v', (17, 72), 3, East),
            panel(SEED_RELIEF, (24, 90), 3, East),
            panel(ROOTS_RELIEF, (57, 87), 3, North),
        ] },
        Chapter::Relay => const { &[panel(BELL_RELIEF, (30, 72), 3, South)] },
        Chapter::Vault => const { &[panel(CORE_RELIEF, (204, 61), 3, South)] },
        Chapter::Spillway => const { &[panel(SLUICE_RELIEF, (119, 28), 3, West)] },
        Chapter::Survey => const { &[
            panel(b'z', (33, 72), 2, East),
            panel(NOTEBOOK_RELIEF, (53, 74), 3, East),
            panel(PLUMB_RELIEF, (80, 87), 3, West),
            panel(ROSETTE_RELIEF, (70, 101), 3, North),
        ] },
    }
}

pub(super) fn relief_on_face(chapter: Chapter, hit: Hit, dx: f32, dy: f32) -> Option<(u8, f32)> {
    let panels = if linear_campaign::reference_fixtures() { reliefs(chapter) }
        else { &linear_campaign::mission(chapter).reliefs };
    panels.iter().find_map(|panel| {
        let (nx, ny) = panel.front.normal();
        let vertical_wall = nx != 0;
        if vertical_wall != hit.side || dx * nx as f32 + dy * ny as f32 >= 0.0 {
            return None;
        }
        let (plane, offset, along) = if vertical_wall {
            (hit.x == panel.start.0, hit.y - panel.start.1, hit.along - panel.start.1 as f32)
        } else {
            (hit.y == panel.start.1, hit.x - panel.start.0, hit.along - panel.start.0 as f32)
        };
        if !plane || !(0..panel.width).contains(&offset) {
            return None;
        }
        let u = (along / panel.width as f32).clamp(0.0, 1.0);
        Some((panel.tag, if nx > 0 || ny < 0 { 1.0 - u } else { u }))
    })
}

impl ReliefPanel {
    pub(super) fn along_wall(&self, tiles: &world::Tiles, x: usize, y: usize) -> Option<Self> {
        [Side::North,Side::South,Side::East,Side::West].into_iter()
            .map(|front|panel(self.tag,(x as i32,y as i32),self.width,front))
            .find(|candidate|candidate.fits_room_wall(tiles))
    }

    pub(super) fn fits_room_wall(&self, tiles: &world::Tiles) -> bool {
        let (x, y) = self.start;
        let (nx,ny)=self.front.normal();
        (0..self.width).all(|offset|{
            let wall_x=(x+offset*i32::from(ny!=0)) as usize;
            let wall_y=(y+offset*i32::from(nx!=0)) as usize;
            tiles[wall_y][wall_x]==b'#'
                && tiles[(wall_y as i32+ny) as usize][(wall_x as i32+nx) as usize]==b'.'
        })
    }
}

#[derive(Clone, Copy)]
struct Room {
    outline: Area,
    bevel: usize,
    roof: f32,
}

const fn hall(outline: Area, bevel: usize, roof: f32) -> Room {
    Room {
        outline,
        bevel,
        roof,
    }
}

struct District {
    rooms: &'static [Room],
    passages: &'static [Area],
    masonry: &'static [Area],
    carvings: &'static [Carving],
    landmarks: &'static [Landmark],
    extent: (usize, usize),
}

const fn mark(tile: (i32, i32), label: &'static str) -> Landmark {
    Landmark { tile, label }
}

// Low entry through the stonecutters' cloister into the high, angled Forum of Voices.
const AMBER: District = District {
    rooms: &[
        hall((12, 38, 26, 47), 2, 1.66),
        hall((20, 45, 34, 57), 3, 2.18),
        hall((8, 46, 19, 55), 1, 1.53),
    ],
    passages: &[
        (22, 34, 24, 41),
        (12, 44, 15, 51),
        (16, 50, 24, 52),
        (22, 43, 25, 49),
        (31, 51, 37, 53),
    ],
    masonry: &[(15, 41, 17, 43), (26, 48, 28, 51), (12, 52, 13, 53)],
    carvings: &[
        (23, 38, b'I'),
        (18, 42, b'M'),
        (26, 41, b'M'),
        (16, 43, b'M'),
        (14, 47, b'M'),
        (27, 48, b'M'),
        (29, 53, b'I'),
        (30, 57, b'M'),
    ],
    landmarks: &[
        mark((22, 41), "Stonecutters' Cloister"),
        mark((30, 54), "Forum of Voices"),
        mark((12, 51), "Lower Gallery"),
    ],
    extent: (60, 63),
};

const QUENCH_COURT: Room = hall((99, 89, 118, 107), 3, 1.36);
const QUENCH_STORE: Room = hall((119, 98, 125, 104), 0, 0.21);
const QUENCH_STORE_ENTRY: Area = (118, 100, 119, 101);
const QUENCH_BRANCHES: [Area; 2] = [(94, 96, 105, 98), (91, 103, 105, 105)];
const QUENCH_STAIRS: Staircase = stairs((82,99), (87,94,94,103), -0.20);

// Casting galleries turn around two kiln blocks; a north catwalk overlooks the narrow central lane.
const CASTING: District = District {
    rooms: &[
        hall((31, 66, 54, 84), 2, 2.35),
        hall((50, 64, 69, 82), 3, 1.70),
        hall((53, 82, 74, 103), 5, 2.7),
        hall((30, 86, 47, 97), 1, 1.63),
        QUENCH_COURT,
        QUENCH_STORE,
    ],
    passages: &[
        (49, 62, 52, 69),
        (43, 72, 56, 74),
        (57, 77, 64, 86),
        (37, 81, 40, 89),
        (46, 90, 57, 92),
        (64, 82, 72, 85),
        QUENCH_BRANCHES[0],
        QUENCH_BRANCHES[1],
        QUENCH_STORE_ENTRY,
    ],
    masonry: &[
        (35, 70, 42, 78),
        (47, 75, 49, 81),
        (60, 68, 64, 73),
        (58, 89, 62, 95),
        (68, 86, 70, 92),
        (34, 88, 36, 93),
        (108, 94, 111, 101),
        (113, 103, 114, 104),
        (118, 98, 118, 99),
        (118, 102, 118, 104),
    ],
    carvings: &[
        (43, 74, b'M'),
        (54, 85, b'M'),
        (36, 78, b'M'),
        (62, 71, b'I'),
        (60, 92, b'M'),
        (70, 89, b'I'),
        (35, 91, b'M'),
        (63, 101, b'I'),
        (108, 96, b'I'),
        (111, 98, b'I'),
        (118, 98, b'M'),
        (118, 99, foundry::SUPPLY_SIGN_TILE),
        (118, 102, b'M'),
        (121, 104, b'M'),
        (122, 104, b'M'),
        (123, 104, b'M'),
        (123, 98, b'M'),
        (124, 98, b'M'),
        (125, 101, b'I'),
    ],
    landmarks: &[
        mark((46, 70), "Bronze Casting Court"),
        mark((39, 90), "Mould Archive"),
        mark((66, 94), "Bell Foundry"),
        mark((104, 100), "Lower Quench Court"),
        mark((122, 101), "Quench Supply Store"),
    ],
    extent: (137, 110),
};

// Two courtyard paths circle a solid root mass and reunite at the gardeners' sheltered colonnade.
const ROOT_COURTS: District = District {
    rooms: &[
        hall((10, 66, 26, 82), 3, 2.46),
        hall((25, 70, 47, 87), 4, 1.90),
        hall((15, 83, 40, 98), 3, 2.17),
    ],
    passages: &[
        (21, 62, 23, 71),
        (22, 73, 30, 76),
        (15, 77, 18, 88),
        (32, 81, 36, 89),
        (19, 83, 29, 85),
        (39, 81, 46, 84),
    ],
    masonry: &[
        (13, 70, 17, 76),
        (28, 77, 34, 81),
        (40, 75, 43, 81),
        (20, 88, 24, 94),
        (33, 89, 36, 93),
    ],
    carvings: &[
        (17, 73, b'M'),
        (22, 67, b'I'),
        (30, 75, b'I'),
        (33, 79, b'M'),
        (24, 93, b'M'),
        (34, 90, b'I'),
        (26, 96, b'M'),
    ],
    landmarks: &[
        mark((20, 73), "Rootkeepers' Court"),
        mark((42, 83), "Seed Garden"),
        mark((29, 93), "Gardeners' Colonnade"),
    ],
    extent: (85, 110),
};

// An acoustics amphitheatre and a cramped bypass suit different approaches to the lower pumps.
const RESONANCE: District = District {
    rooms: &[
        hall((18, 64, 43, 81), 4, 2.52),
        hall((5, 71, 21, 91), 2, 1.70),
        hall((23, 83, 47, 101), 2, 2.13),
    ],
    passages: &[
        (26, 60, 29, 70),
        (16, 73, 24, 76),
        (30, 77, 33, 87),
        (17, 86, 29, 89),
        (7, 85, 11, 94),
        (7, 94, 25, 96),
        (43, 90, 49, 92),
    ],
    masonry: &[
        (26, 70, 33, 72),
        (22, 74, 24, 77),
        (36, 74, 38, 76),
        (8, 76, 11, 84),
        (30, 89, 34, 94),
        (40, 86, 43, 89),
    ],
    carvings: &[
        (29, 70, b'M'),
        (29, 72, b'M'),
        (37, 76, b'I'),
        (10, 79, b'm'),
        (18, 87, b'I'),
        (32, 90, b'M'),
        (42, 87, b'I'),
    ],
    landmarks: &[
        mark((30, 76), "Listening Amphitheatre"),
        mark((13, 85), "Surveyor's Walk"),
        mark((37, 95), "Bellows Exchange"),
    ],
    extent: (85, 110),
};

// An observatory connects a north chart gallery, round survey court and deep accumulator wells.
const PRESSURE: District = District {
    rooms: &[
        hall((166, 53, 191, 82), 6, 2.63),
        hall((191, 52, 222, 80), 2, 2.46),
        hall((163, 80, 193, 109), 5, 1.92),
        hall((191, 81, 223, 105), 4, 2.72),
        hall((162, 107, 191, 129), 3, 1.75),
        hall((189, 105, 222, 132), 4, 2.50),
    ],
    passages: &[
        (154, 113, 168, 116),
        (174, 102, 178, 114),
        (174, 74, 179, 86),
        (185, 62, 202, 67),
        (187, 88, 199, 92),
        (207, 74, 212, 87),
        (205, 100, 211, 113),
        (181, 117, 199, 121),
        (193, 96, 197, 115),
        (218, 96, 226, 99),
    ],
    masonry: &[
        (173, 61, 178, 69),
        (184, 68, 186, 74),
        (199, 58, 211, 61),
        (201, 72, 213, 74),
        (168, 87, 176, 92),
        (183, 90, 185, 101),
        (169, 99, 176, 102),
        (198, 89, 204, 95),
        (211, 88, 216, 96),
        (171, 117, 176, 124),
        (182, 112, 185, 116),
        (194, 123, 202, 126),
        (209, 113, 216, 119),
    ],
    carvings: &[
        (178, 64, b'I'),
        (184, 71, b'M'),
        (205, 61, b'M'),
        (205, 72, b'M'),
        (169, 89, b'm'),
        (184, 97, b'I'),
        (200, 92, b'M'),
        (215, 92, b'I'),
        (174, 118, b'm'),
        (184, 114, b'I'),
        (198, 124, b'M'),
        (211, 113, b'I'),
    ],
    landmarks: &[
        mark((180, 77), "Surveyors' Observatory"),
        mark((206, 66), "River Chart Gallery"),
        mark((181, 88), "Pressure Court"),
        mark((210, 98), "Sunken Accumulators"),
        mark((208, 126), "East Outflow"),
    ],
    extent: (256, 135),
};

// Two shore galleries wrap around the silt machinery. Below them waits a breach into the living colony.
const DEEP_OUTFLOW: District = District {
    rooms: &[
        hall((103, 17, 128, 40), 2, 2.30),
        hall((119, 34, 146, 60), 6, 2.48),
        hall((99, 42, 122, 63), 3, 1.83),
    ],
    passages: &[
        (96, 19, 109, 21),
        (111, 35, 115, 48),
        (123, 36, 132, 39),
        (143, 47, 149, 49),
        (116, 49, 127, 53),
        (120, 55, 125, 57),
    ],
    masonry: &[
        (109, 24, 114, 30),
        (119, 26, 124, 32),
        (102, 47, 108, 52),
        (111, 54, 116, 59),
        (127, 43, 132, 50),
        (136, 42, 139, 49),
    ],
    carvings: &[
        (110, 28, b'm'),
        (120, 29, b'I'),
        (123, 36, b'M'),
        (105, 50, b'M'),
        (113, 56, b'I'),
        (129, 45, b'm'),
        (139, 46, b'I'),
        (BREACH_X, 58, b's'),
        (BREACH_X + 1, 58, b's'),
        (BREACH_X + 2, 58, b's'),
    ],
    landmarks: &[
        mark((118, 22), "Stone Weir"),
        mark((107, 56), "Silt Walk"),
        mark((134, 53), "Colony Breach"),
    ],
    extent: (178, 81),
};

// An irregular tablet library with tight side pockets and an open terrace for the return lift.
const TABLETS: District = District {
    rooms: &[
        hall((24, 67, 43, 81), 2, 1.78),
        hall((43, 67, 62, 85), 2, 2.30),
        hall((31, 81, 56, 98), 1, 2.55),
    ],
    passages: &[
        (43, 62, 45, 71),
        (38, 70, 48, 73),
        (35, 76, 38, 89),
        (49, 80, 53, 90),
        (27, 77, 34, 79),
        (56, 83, 64, 85),
    ],
    masonry: &[
        (28, 70, 33, 74),
        (38, 75, 40, 78),
        (48, 72, 53, 77),
        (56, 77, 58, 81),
        (42, 86, 46, 91),
        (39, 94, 41, 96),
    ],
    carvings: &[
        (33, 72, b'M'),
        (39, 77, b'I'),
        (47, 73, b'M'),
        (56, 79, b'I'),
        (42, 89, b'M'),
        (45, 89, b'I'),
        (40, 95, b'M'),
    ],
    landmarks: &[
        mark((34, 75), "Excavated Stacks"),
        mark((55, 76), "Elara's Tablet Library"),
        mark((47, 94), "Sounding Terrace"),
    ],
    extent: (92, 102),
};

const fn district(chapter: Chapter) -> &'static District {
    match chapter {
        Chapter::Burrow => &AMBER,
        Chapter::Foundry => &CASTING,
        Chapter::Roots => &ROOT_COURTS,
        Chapter::Relay => &RESONANCE,
        Chapter::Vault => &PRESSURE,
        Chapter::Spillway => &DEEP_OUTFLOW,
        Chapter::Survey => &TABLETS,
    }
}

struct Annex {
    room: Room,
    entries: [Area; 2],
    stairs: Staircase,
    cover: &'static [Area],
    fixtures: &'static [Carving],
    landmark: Landmark,
}

struct Staircase {
    first_step: (usize, usize),
    landing: Area,
    step_rise: f32,
}

impl Staircase {
    const WIDTH: usize = 3;
    const TREADS: usize = 5;

    const fn landing_floor(&self) -> f32 {
        self.step_rise * (Self::TREADS + 1) as f32
    }

    const fn geometry(&self, mut base: Geometry) -> Geometry {
        let (x, y) = self.first_step;
        let mut i = 0;
        while i < Self::TREADS {
            let column = x + i;
            base = base.floor_region((column, y, column, y + Self::WIDTH - 1), self.step_rise * (i + 1) as f32);
            i += 1;
        }
        base.floor_region(self.landing, self.landing_floor())
    }
}

const fn stairs(first_step: (usize, usize), landing: Area, step_rise: f32) -> Staircase {
    Staircase { first_step, landing, step_rise }
}

static ANNEXES: [Annex; Chapter::COUNT] = [
    Annex {
        room: hall((36,43,48,59),3,2.65),
        entries: [(31,47,38,49),(32,53,39,55)],
        stairs: stairs((38,46), (43,45,47,49), 0.20),
        cover:&[(40,52,46,52),(41,55,42,55),(45,55,46,55)],
        fixtures:&[(44,52,b'I'),(42,55,b'M'),(45,55,b'M')],
        landmark:mark((43,48),"Founders' Balcony"),
    },
    Annex {
        room:hall((77,82,96,106),4,2.36),
        entries:[(70,87,82,89),(69,97,82,99)],
        stairs: QUENCH_STAIRS,
        cover:&[(82,85,87,86),(86,90,93,91),(87,94,89,98),(92,98,93,101)],
        fixtures:&[(85,86,b'I'),(87,96,b'M'),(93,100,b'I')],
        landmark:mark((88,100),"Quenching Basin"),
    },
    Annex {
        room:hall((49,69,72,93),5,2.82),
        entries:[(40,74,54,76),(42,83,54,85)],
        stairs: stairs((57,82), (62,81,71,88), 0.20),
        cover:&[(54,77,57,79),(56,87,60,89),(66,80,68,84)],
        fixtures:&[(56,79,b'I'),(57,89,b'M'),(67,83,b'I')],
        landmark:mark((65,86),"Root Canopy"),
    },
    Annex {
        room:hall((49,79,73,101),4,2.20),
        entries:[(44,86,54,88),(43,93,54,95)],
        stairs: stairs((55,93), (60,86,71,97), -0.20),
        cover:&[(54,88,56,91),(62,88,65,88),(62,90,64,92),(62,96,65,96)],
        fixtures:&[(54,89,b'I'),(63,90,b'M'),(63,96,b'I')],
        landmark:mark((64,94),"Resonance Pit"),
    },
    Annex {
        room:hall((226,81,253,123),5,2.73),
        entries:[(218,92,233,94),(217,112,233,115)],
        stairs: stairs((234,92), (239,91,251,109), 0.20),
        cover:&[(231,95,238,98),(232,104,235,111),(240,100,244,103),(245,111,247,114)],
        fixtures:&[(233,95,b'I'),(232,108,b'M'),(242,101,b'I'),(246,113,b'M')],
        landmark:mark((247,101),"Pressure Overlook"),
    },
    Annex {
        room:hall((149,30,175,60),5,2.30),
        entries:[(142,39,154,42),(142,52,155,54)],
        stairs: stairs((156,52), (161,40,171,55), -0.20),
        cover:&[(154,44,158,47),(161,40,164,43),(164,48,168,50),(170,35,172,37),(170,51,172,56)],
        fixtures:&[(155,46,b'I'),(163,42,b'M'),(166,49,b'I'),(171,54,b'I')],
        landmark:mark((163,46),"Silt Basin"),
    },
    Annex {
        room:hall((63,76,79,100),4,2.62),
        entries:[(58,78,68,80),(53,89,68,91)],
        stairs: stairs((64,90), (69,90,77,96), 0.20),
        cover:&[(68,84,68,89),(71,84,71,89),(75,84,75,88),(73,92,75,92),(65,93,67,95)],
        fixtures:&[(68,87,b'M'),(75,88,b'I'),(67,94,b'M')],
        landmark:mark((74,94),"Tablet Mezzanine"),
    },
];

const fn annex(chapter:Chapter)->&'static Annex {
    &ANNEXES[match chapter {
        Chapter::Burrow=>0,
        Chapter::Foundry=>1,
        Chapter::Roots=>2,
        Chapter::Relay=>3,
        Chapter::Vault=>4,
        Chapter::Spillway=>5,
        Chapter::Survey=>6,
    }]
}

pub(super) fn annex_contains(chapter:Chapter,x:i32,y:i32)->bool {
    let contains = |(left,top,right,bottom): Area| {
        (left as i32..=right as i32).contains(&x) && (top as i32..=bottom as i32).contains(&y)
    };
    contains(annex(chapter).room.outline) || (chapter == Chapter::FOUNDRY && contains(QUENCH_COURT.outline))
}

pub(super) fn annex_landmark(chapter:Chapter)->&'static Landmark { &annex(chapter).landmark }

pub(super) fn extent(chapter: Chapter) -> (usize, usize) {
    let (columns, rows) = district(chapter).extent;
    let (width, height) = forward_route::wing(chapter).extent();
    (columns.max(width), rows.max(height))
}
pub(super) fn landmarks(chapter: Chapter) -> &'static [Landmark] {
    district(chapter).landmarks
}

struct Store {
    room: Room,
    passage: Area,
    sign: Landmark,
}

const fn store(chapter: Chapter) -> Store {
    let (outline, passage, name) = match chapter {
        Chapter::Burrow => ((52, 48, 57, 55), (48, 51, 52, 53), "Forum watch stores"),
        Chapter::Foundry => ((129, 97, 134, 105), (125, 102, 129, 103), "Quench maintenance store"),
        Chapter::Roots => ((26, 100, 34, 107), (28, 97, 30, 100), "Rootkeepers' stores"),
        Chapter::Relay => ((77, 92, 82, 99), (71, 93, 77, 95), "Acoustic service depot"),
        Chapter::Vault => ((242, 122, 251, 129), (246, 120, 248, 122), "Pressure relief stores"),
        Chapter::Spillway => ((131, 20, 139, 27), (128, 23, 131, 25), "Dredgers' stores"),
        Chapter::Survey => ((83, 88, 91, 97), (77, 91, 83, 93), "Survey equipment room"),
    };
    Store { room: hall(outline, 1, 1.76), passage, sign: mark(
        (((outline.0+outline.2)/2) as i32, ((outline.1+outline.3)/2) as i32), name) }
}

pub(super) fn store_landmark(chapter: Chapter) -> Landmark { store(chapter).sign }

pub(super) const fn store_pickups(chapter: Chapter) -> [Pickup; 2] {
    use PickupKind::*;
    let supply_room = store(chapter);
    let x = supply_room.room.outline.2 as f32 - 0.5;
    let (_, y) = supply_room.sign.tile;
    let ammo = match chapter {
        Chapter::Foundry | Chapter::Survey => Rivets(8),
        _ => Cells(24),
    };
    [
        Pickup::new(point(x, y as f32 - 0.5), ammo, 0.55, 0.58),
        Pickup::new(point(x, y as f32 + 1.5), FirstAid(25), 0.53, 0.58),
    ]
}

fn fill(tiles: &mut world::Tiles, (x0, y0, x1, y1): Area, bevel: usize, tag: u8) {
    for (offset, row) in tiles[y0..=y1].iter_mut().enumerate() {
        let inset = bevel.saturating_sub(offset.min(y1 - y0 - offset));
        row[x0 + inset..=x1 - inset].fill(tag);
    }
}

pub(super) fn fit(chapter: Chapter, tiles: &mut world::Tiles) {
    let district = district(chapter);
    for room in district.rooms {
        fill(tiles, room.outline, room.bevel, b'.');
    }
    for &passage in district.passages {
        fill(tiles, passage, 0, b'.');
    }
    for &block in district.masonry {
        fill(tiles, block, 0, b'#');
    }
    for &(x, y, tag) in district.carvings {
        tiles[y][x] = tag;
    }
    let annex=annex(chapter);
    fill(tiles,annex.room.outline,annex.room.bevel,b'.');
    for passage in annex.entries { fill(tiles,passage,0,b'.'); }
    for &block in annex.cover { fill(tiles,block,0,b'M'); }
    for &(x,y,tag) in annex.fixtures { tiles[y][x]=tag; }
    let supply_room = store(chapter);
    fill(tiles, supply_room.room.outline, supply_room.room.bevel, b'.');
    fill(tiles, supply_room.passage, 0, b'.');
    let (left, _, right, _) = supply_room.room.outline;
    let (_, middle) = supply_room.sign.tile;
    tiles[middle as usize][right + 1] = b'I';
    tiles[middle as usize - 1][right + 1] = foundry::SUPPLY_SIGN_TILE;
    if chapter == Chapter::VAULT {
        tiles[middle as usize][left - 1] = b'I';
    }
    if chapter == Chapter::BURROW {
        tiles[ORIGIN_ROW][ORIGIN_LEFT - 1..=ORIGIN_LEFT + 3].copy_from_slice(b"I#.#I");
        tiles[21][2] = b'M';
    } else if chapter == Chapter::ROOTS {
        // Retain the masonry pier beside the sector lever.
        let (x,y)=roots::COUNCIL_TREE;
        tiles[y][x] = b'M';
    }
}

pub(super) const fn geometry(chapter: Chapter, mut base: Geometry) -> Geometry {
    // Shallow steps separate the ceremony floor from its walkways without blocking retreat.
    let terraces: &[(Area, f32)] = match chapter {
        Chapter::Burrow => &[((24, 51, 32, 55), 0.16), ((25, 52, 31, 54), 0.32)],
        Chapter::Foundry => &[
            ((54, 89, 72, 97), -0.18), ((56, 91, 70, 95), -0.36),
            (QUENCH_COURT.outline, QUENCH_STAIRS.landing_floor()),
            (QUENCH_BRANCHES[0], QUENCH_STAIRS.landing_floor()),
            (QUENCH_BRANCHES[1], QUENCH_STAIRS.landing_floor()),
            (QUENCH_STORE.outline, QUENCH_STAIRS.landing_floor()),
        ],
        Chapter::Roots => &[((35, 74, 45, 84), 0.17), ((37, 76, 44, 82), 0.34)],
        Chapter::Relay => &[((22, 68, 39, 80), -0.16), ((25, 70, 37, 77), -0.32)],
        Chapter::Vault => &[((193, 54, 220, 77), 0.17), ((196, 57, 217, 74), 0.34)],
        Chapter::Spillway => &[((123, 38, 142, 54), -0.16), ((125, 40, 141, 52), -0.32)],
        Chapter::Survey => &[((39, 84, 53, 97), 0.17), ((41, 86, 51, 95), 0.34)],
    };
    let mut i = 0;
    while i < terraces.len() {
        let (area, height) = terraces[i];
        base = base.floor_region(area, height);
        i += 1;
    }
    let rooms = district(chapter).rooms;
    i = 0;
    while i < rooms.len() {
        base = base.ceiling_region(rooms[i].outline, rooms[i].roof);
        i += 1;
    }
    let annex = annex(chapter);
    let supply_room = store(chapter);
    let mut base = annex.stairs.geometry(base).ceiling_region(annex.room.outline, annex.room.roof);
    let elevated = matches!(chapter, Chapter::Foundry | Chapter::Relay | Chapter::Survey);
    let floor = if elevated { annex.stairs.landing_floor() } else { 0.0 };
    if elevated {
        base = base.floor_region(supply_room.passage, floor).floor_region(supply_room.room.outline, floor);
    }
    let roof = floor + supply_room.room.roof;
    forward_route::geometry(chapter, base.ceiling_region(supply_room.passage, roof)
        .ceiling_region(supply_room.room.outline, roof))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn authored_stairs_connect_both_levels_in_every_annex() {
        for chapter in Chapter::all() {
            let annex = annex(chapter);
            let (x, y) = annex.stairs.first_step;
            let map = chapter.layout();
            let center_y = y as f32 + Staircase::WIDTH as f32 / 2.0;
            let start = point(x as f32 - 0.5, center_y);
            let landing = point((x + Staircase::TREADS) as f32 + 0.5, center_y);
            assert!(clear(&map, start, true), "{} stair approach", chapter.title());
            assert!(clear(&map, landing, true), "{} stair landing", chapter.title());
            assert!((map.floor(start) - map.floor(landing)).abs() >= 1.2, "{} floor separation", chapter.title());
            for dx in 0..Staircase::TREADS {
                for dy in 0..Staircase::WIDTH {
                    let (tx, ty) = ((x + dx) as i32, (y + dy) as i32);
                    assert!(!solid(&map, tx, ty, true), "{} stair tread {tx}, {ty}", chapter.title());
                    assert!(map.ceiling_at(tx, ty) - map.floor_at(tx, ty) >= 1.12,
                        "{} stair headroom {tx}, {ty}", chapter.title());
                }
            }
            for (from, to) in [(start, landing), (landing, start)] {
                let path = route(&map, from, to, true);
                assert_eq!(path.len(), Staircase::TREADS + 1, "{} direct stairs route", chapter.title());
                assert_eq!(path.last(), Some(&to));
                let mut player = chapter.begin(None);
                player.pos = from;
                player.active_ants.fill(false);
                player.walk_player(&map, to.x - from.x, 0.0);
                assert!(distance(player.pos, to) < 0.01, "{} walking stairs", chapter.title());
            }
        }
    }

    #[test]
    fn reliefs_fill_unique_uncut_wall_sections() {
        let mut uses = [0; 256];
        for chapter in Chapter::all() {
            let map = chapter.layout();
            let mut occupied = std::collections::BTreeSet::new();
            for panel in reliefs(chapter) {
                let name = inscription(panel.tag).expect("relief inscription").0;
                uses[usize::from(panel.tag)] += 1;
                let (nx, ny) = panel.front.normal();
                let (tx, ty) = (ny.abs(), nx.abs());
                let (x, y) = panel.start;
                let (floor, roof) = (map.floor_at(x + nx, y + ny), map.ceiling_at(x + nx, y + ny));
                for offset in -1..=panel.width {
                    let (x, y) = (x + tx * offset, y + ty * offset);
                    assert!(matches!(tile(&map, x, y), b'#' | b'M' | b'Z'), "{name} has a break in the wall");
                    assert!(!solid(&map, x + nx, y + ny, true), "{name} has no gallery clearance");
                    assert!((map.floor_at(x + nx, y + ny) - floor).abs() < 0.04, "{name} crosses a step");
                    assert!((map.ceiling_at(x + nx, y + ny) - roof).abs() < 0.04, "{name} crosses a change in roof height");
                    if (0..panel.width).contains(&offset) {
                        assert!(occupied.insert((x, y)), "{name} overlaps another relief");
                    }
                }
            }
        }
        for tag in u8::MIN..=u8::MAX {
            if let Some((name, _)) = inscription(tag) {
                assert_eq!(uses[usize::from(tag)], 1, "{name}");
            }
        }
    }

    #[test]
    fn lower_quench_court_has_two_independent_same_floor_routes() {
        let map = Chapter::FOUNDRY.layout();
        let basin = point(90.5, 100.5);
        for (closed, connected) in [(&QUENCH_BRANCHES[..1], true), (&QUENCH_BRANCHES[1..], true),
            (&QUENCH_BRANCHES[..], false)] {
            let mut level = map;
            for &(_, top, _, bottom) in closed {
                for row in &mut level[top..=bottom] { row[98] = b'#'; }
            }
            for supply in foundry::QUENCH_COURT_SUPPLIES {
                assert_eq!(map.floor(supply), map.floor(basin));
                assert_eq!(!route(&level, basin, supply, true).is_empty(), connected);
            }
        }
    }

    #[test]
    fn quench_supplies_are_reachable_in_their_own_room() {
        let map = Chapter::FOUNDRY.layout();
        let approach = point(117.5, 100.5);
        let mut closed = map;
        let (x, y0, _, y1) = QUENCH_STORE_ENTRY;
        for row in &mut closed[y0..=y1] { row[x] = b'#'; }
        for supply in foundry::QUENCH_COURT_SUPPLIES {
            assert!(!route(&map, approach, supply, true).is_empty());
            assert!(route(&closed, approach, supply, true).is_empty());
        }
    }
}

const WALL_EDGE: usize = 192;
type WallAtlas = [u8; WALL_EDGE * WALL_EDGE * 8 * 4];
const WALLS: &WallAtlas = include_bytes!("../assets/ancient-burrow-walls.bgra");
const MONUMENTS: &WallAtlas = include_bytes!("../assets/libertarian-monuments.bgra");
const LOCAL_RELIEFS: &[u8; WALL_EDGE * WALL_EDGE * 12 * 4] =
    include_bytes!("../assets/ancient-burrow-local-reliefs.bgra");

pub(super) fn aardvark_relief(u: f32, v: f32) -> u32 {
    atlas_color(MONUMENTS, 3, u, v)
}

pub(super) fn inscription(tag: u8) -> Option<(&'static str, &'static str)> {
    Some(match tag {
        b'i' => ("The First Burrow", "The first diggers laid the foundations of Libertaria here."),
        b't' => ("Freedom", "The builders left the arch open to all."),
        b'u' => ("Creativity", "They found a new shape in an uncut stone."),
        b'v' => ("Self-Reliance", "Plant before the season turns."),
        b'x' => ("Enterprise", "The market grew one exchange at a time."),
        b'y' => ("Ingenuity", "Milo drew heat from moonlight."),
        b'z' => ("Art", "A chisel gave the forum a face."),
        b'H' => (
            "The Council Tree",
            "Elara heard the ancestors in its roots.",
        ),
        FORUM_RELIEF => ("The Forum of Voices", "The lowest seat had the same right to speak."),
        BALCONY_RELIEF => ("Founders' Balcony", "The carved rail looks over the old gathering hall."),
        TONGS_RELIEF => ("The Foundry Tongs", "The smiths carried hot iron to the quench."),
        HAMMER_RELIEF => ("The Quench-Court Hammer", "One strike told the apprentices when to begin."),
        SEED_RELIEF => ("The First Seed", "The rootkeepers saved a seed from every harvest."),
        ROOTS_RELIEF => ("The Root Canopy", "The old roots hold the vault above the walk."),
        BELL_RELIEF => ("The Echo Bell", "One strike carried between the relay terraces."),
        CORE_RELIEF => ("The Amber Core", "The vault kept the old signal alive."),
        SLUICE_RELIEF => ("The Spillway Gate", "The keepers opened it when the river rose."),
        NOTEBOOK_RELIEF => ("The Field Notebook", "Elara recorded every passage she found."),
        PLUMB_RELIEF => ("The Surveyor's Plumb Line", "A weighted line gave Elara a true vertical."),
        ROSETTE_RELIEF => ("The Mason's Rosette", "A small mark left by the tablet carvers."),
        _ => return None,
    })
}

pub(super) fn wall(tag: u8, u: f32, v: f32) -> u32 {
    let (atlas, panel): (&[u8], usize) = match tag {
        FORUM_RELIEF..=ROSETTE_RELIEF => (LOCAL_RELIEFS, usize::from(tag - FORUM_RELIEF)),
        b't'..=b'v' | b'x'..=b'z' => (MONUMENTS, usize::from(tag - b't')),
        b'H' => (MONUMENTS, 7),
        b'h' => (WALLS, 0),
        b'i' => (WALLS, 1),
        b'm' => (WALLS, 2),
        b'l' => (WALLS, 3),
        b'o' => (WALLS, 4),
        b'p' => (WALLS, 5),
        b'q' => (WALLS, 6),
        _ => unreachable!("unknown Ancient Burrow carving"),
    };
    atlas_color(atlas, panel, u, v)
}

fn atlas_color(atlas: &[u8], panel: usize, u: f32, v: f32) -> u32 {
    atlas_sample(atlas, panel, u, v, WALL_EDGE)
}

#[inline]
fn atlas_sample(atlas: &[u8], panel: usize, u: f32, v: f32, edge: usize) -> u32 {
    let pixel = |coord: f32| ((coord * edge as f32) as usize).min(edge - 1);
    let x = panel % 4 * edge + pixel(u);
    let y = panel / 4 * edge + pixel(v);
    let at = (y * 4 * edge + x) * 4;
    rgb(atlas[at + 2].into(), atlas[at + 1].into(), atlas[at].into())
}

pub(super) fn masonry(chapter: Chapter, along: f32, z: f32, dressed: bool, depth: f32) -> u32 {
    static MIPS: std::sync::OnceLock<crate::mipmap::Pyramid> = std::sync::OnceLock::new();
    const STONE: &WallAtlas = include_bytes!("../assets/libertaria-masonry.bgra");
    let tile = if dressed { 7 } else { chapter as usize };
    let u = repeat(along * 0.62);
    let v = repeat(1.0 - z * 0.62);
    // Keep individual stones sharp up close. Fade to filtered detail over
    // a short distance band so the grout does not sparkle during motion.
    if depth <= 6.0 { return atlas_color(STONE, tile, u, v); }
    let mips = MIPS.get_or_init(|| crate::mipmap::Pyramid::new(STONE, WALL_EDGE*4, 3, None));
    let (shift, start) = if depth < 12.0 { (1, 6.0) } else if depth < 24.0 { (2, 12.0) } else { (3, 24.0) };
    let sample = |lod| atlas_sample(mips.level(lod), tile, u, v, WALL_EDGE >> lod);
    let far = sample(shift);
    if depth >= start*1.25 { return far; }
    let near = if shift == 1 { atlas_color(STONE, tile, u, v) } else { sample(shift-1) };
    sectors::surfaces::mix(near, far, ((depth-start)*1024.0/start) as u32)
}

pub(super) fn paving(chapter: Chapter, x: f32, y: f32, roof: bool, depth: f32) -> u32 {
    use std::sync::OnceLock;
    static MIPS: OnceLock<crate::mipmap::Pyramid> = OnceLock::new();
    const PAVING: &WallAtlas = include_bytes!("../assets/libertaria-paving.bgra");
    let tile = if roof { 7 } else { chapter as usize };
    let scale = if roof { 0.57 } else { 0.68 };
    // At grazing angles a pixel covers several courses of stone along the ray.
    let u = repeat(x * scale);
    let v = repeat(y * scale);
    if depth < 2.4 { return atlas_color(PAVING, tile, u, v); }
    let shift = if depth < 3.9 { 1 } else if depth < 6.4 { 2 } else if depth < 10.5 { 3 } else { 4 };
    let mips = MIPS.get_or_init(|| crate::mipmap::Pyramid::new(PAVING, WALL_EDGE*4, 4, None));
    atlas_sample(mips.level(shift), tile, u, v, WALL_EDGE >> shift)
}

fn repeat(coordinate: f32) -> f32 {
    let period = coordinate - (coordinate * 0.5).floor() * 2.0;
    period.min(2.0 - period)
}

pub(super) fn breach(along: f32, v: f32) -> u32 {
    breach_normalized((along - BREACH_X as f32) / BREACH_SPAN as f32, v)
}

pub(super) fn breach_normalized(u: f32, v: f32) -> u32 {
    const WIDTH: usize = WALL_EDGE * BREACH_SPAN;
    const HEIGHT: usize = 480;
    const IMAGE: &[u8; WIDTH * HEIGHT * 4] = include_bytes!("../assets/colony-breach.bgra");
    let x = ((u * WIDTH as f32) as usize).min(WIDTH - 1);
    let y = ((v * HEIGHT as f32) as usize).min(HEIGHT - 1);
    let at = (y * WIDTH + x) * 4;
    rgb(IMAGE[at + 2].into(), IMAGE[at + 1].into(), IMAGE[at].into())
}

pub(super) fn origin_front(chapter: Chapter, hit: Hit) -> bool {
    chapter == Chapter::BURROW
        && !hit.side
        && hit.y == ORIGIN_ROW as i32
        && (ORIGIN_LEFT as i32..ORIGIN_LEFT as i32 + 3).contains(&hit.x)
}

pub(super) fn origin_gate(along: f32, height: f32) -> u32 {
    const WIDTH: usize = 3 * WALL_EDGE;
    const HEIGHT: usize = 416;
    const IMAGE: &[u8; WIDTH * HEIGHT * 4] = include_bytes!("../assets/gate-of-origin.bgra");
    let x = (((along - ORIGIN_LEFT as f32) * WALL_EDGE as f32) as usize).min(WIDTH - 1);
    let y = (((1.0 - height / ORIGIN_ROOF) * HEIGHT as f32) as usize).min(HEIGHT - 1);
    let at = (y * WIDTH + x) * 4;
    rgb(IMAGE[at + 2].into(), IMAGE[at + 1].into(), IMAGE[at].into())
}
