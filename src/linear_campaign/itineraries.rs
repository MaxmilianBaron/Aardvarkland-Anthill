use super::{Cell, Chapter};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Form {
    Nave,
    Chapel,
    Well,
    Cloister,
    Grotto,
    Court,
    Bridge,
    Kiln,
    Tower,
    Terrace,
    Catwalk,
    Flue,
    Grove,
    Ribs,
    Weir,
    Fan,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum SetPiece {
    None,
    OriginArch,
    CastingFurnace,
    PumpBank,
    VaultWorkshop,
    CoreChamber,
    VentCourt,
    WardenGallery,
    RegentBasin,
    SentryPost,
    CoveredFloodway,
    AmberWorkbench,
    RootWorkshop,
    SurveyWorkshop,
    Transmitter,
    RelayWorkshop,
    SeedVault,
    CoolingChannel,
    DataStation,
    SurveyArchive,
    Overlook(isize, isize),
}

impl SetPiece {
    pub(super) fn has_bench(self) -> bool {
        matches!(
            self,
            Self::AmberWorkbench
                | Self::RootWorkshop
                | Self::SurveyWorkshop
                | Self::RelayWorkshop
                | Self::VaultWorkshop
        )
    }
}

pub(crate) const ROOT_TRAIL_START: Cell = (138, 93);
pub(crate) const ROOT_TRAIL_END: Cell = (155, 116);
pub(crate) const PUMP_CENTERS: [Cell; 2] = [(19, 140), (101, 57)];

pub(crate) const QUENCH_SUMP: Cell = (145, 153);
pub(crate) const RELAY_GALLERY: Cell = (151, 59);
pub(crate) const SOUNDING_CHAMBER: Cell = (37, 91);
pub(crate) const FLOODWAY: Cell = (133, 158);
pub(crate) const REGENT_BASIN: Cell = (189, 147);

#[derive(Clone, Copy)]
pub(super) struct Room {
    pub name: &'static str,
    pub center: Cell,
    pub radius: Cell,
    pub form: Form,
    pub set_piece: SetPiece,
    pub provisions: bool,
}

const fn room(name: &'static str, center: Cell, radius: Cell, form: Form) -> Room {
    Room { name, center, radius, form, set_piece: SetPiece::None, provisions: false }
}

impl Room {
    const fn store(mut self) -> Self {
        self.provisions = true;
        self
    }
    const fn with(mut self, set_piece: SetPiece) -> Self {
        self.set_piece = set_piece;
        self
    }
}

pub(super) struct Itinerary {
    pub rooms: &'static [Room],
    /// Indices of the last room before each sector shutter.
    pub boundaries: [usize; 3],
}

pub(super) fn itinerary(chapter: Chapter) -> Itinerary {
    use Form::*;
    match chapter {
        Chapter::Burrow => Itinerary {
            boundaries: [3, 10, 15],
            rooms: const {
                &[
                    room("Gate of Origin", (24, 19), (9, 6), Nave).with(SetPiece::OriginArch),
                    room("Watchman's lantern", (54, 19), (9, 5), Terrace),
                    room("Cistern stair", (65, 43), (8, 7), Terrace).store(),
                    room("Silt catch", (44, 58), (8, 5), Weir).store(),
                    room("Amber nursery", (29, 81), (9, 8), Grove),
                    room("Wick dryers", (46, 100), (7, 5), Cloister).store(),
                    room("Lampmakers' square", (79, 88), (10, 9), Terrace).with(SetPiece::Overlook(1, 0)),
                    room("Amber workshop", (91, 55), (12, 7), Chapel).with(SetPiece::AmberWorkbench),
                    room("Cart-loading bay", (110, 32), (8, 6), Nave).store(),
                    room("Hanging causeway", (141, 16), (9, 5), Catwalk),
                    room("Toll weighhouse", (178, 27), (7, 6), Tower).store(),
                    room("Kiln watch", (212, 16), (8, 6), Chapel),
                    room("Copper flue", (225, 43), (6, 6), Flue).store(),
                    room("Oil merchants' landing", (207, 66), (10, 6), Terrace).store(),
                    room("Chain hoist", (174, 58), (6, 6), Well).store(),
                    room("Amber core vault", (148, 80), (8, 7), Chapel),
                    room("Hall of voices", (169, 105), (10, 7), Ribs),
                    room("Pilgrims' bridge", (204, 100), (9, 5), Catwalk).store(),
                    room("Flood memorial", (218, 126), (9, 6), Chapel),
                    room("Lower customs stair", (184, 142), (7, 6), Terrace).store(),
                    room("Descent gallery", (218, 156), (10, 6), Fan),
                ]
            },
        },
        Chapter::Foundry => Itinerary {
            boundaries: [6, 15, 24],
            rooms: const {
                &[
                    room("Mould intake", (26, 19), (10, 5), Nave),
                    room("Pattern scales", (62, 17), (8, 5), Bridge),
                    room("Ore hoist", (79, 34), (7, 7), Terrace).store(),
                    room("Lining loft", (106, 17), (9, 6), Terrace).store(),
                    room("Casting furnace", (135, 30), (10, 8), Kiln).with(SetPiece::CastingFurnace),
                    room("Cinder flue", (156, 13), (7, 5), Flue),
                    room("Charge bridge", (191, 25), (9, 5), Catwalk).store(),
                    room("Bellows house", (220, 14), (8, 6), Flue),
                    room("Hot blast stack", (238, 40), (6, 7), Flue),
                    room("Pouring floor", (216, 67), (9, 7), Court).with(SetPiece::Overlook(0, 1)),
                    room("Ladle transfer", (185, 58), (8, 5), Catwalk),
                    room("Crucible crane", (152, 69), (8, 7), Cloister).store(),
                    room("Slag weighhouse", (126, 55), (9, 6), Flue).store(),
                    room("Dross weir", (98, 71), (7, 6), Weir),
                    room("Tipping gallery", (62, 60), (9, 5), Catwalk).store(),
                    room("Ash hoist", (36, 78), (7, 7), Tower),
                    room("Ash siphon", (16, 94), (7, 6), Grotto),
                    room("Feeder cistern", (43, 107), (8, 6), Well).store(),
                    room("Wheel chamber", (70, 94), (7, 6), Court),
                    room("Cooling sheds", (102, 116), (9, 6), Nave).with(SetPiece::CoolingChannel),
                    room("Casting racks", (130, 99), (9, 6), Ribs).store(),
                    room("Annealing gallery", (164, 114), (9, 6), Flue),
                    room("Expansion joint", (193, 99), (8, 5), Bridge),
                    room("Inspection bay", (224, 110), (8, 7), Chapel).store(),
                    room("Test drop", (240, 133), (6, 7), Well),
                    room("Gauge house", (209, 149), (8, 5), Nave).store(),
                    room("Waterwheel stair", (180, 132), (7, 6), Fan),
                    room("Quench sump", QUENCH_SUMP, (9, 7), Well),
                    room("Return culvert", (113, 135), (8, 5), Grotto),
                    room("Workers' bath", (82, 149), (8, 6), Terrace).store(),
                    room("Stamp office", (51, 137), (8, 6), Chapel).store(),
                    room("Casting archive", (25, 140), (7, 6), Cloister).store(),
                    room("Dispatch gate", (28, 166), (8, 5), Nave),
                ]
            },
        },
        Chapter::Roots => Itinerary {
            boundaries: [6, 14, 21],
            rooms: const {
                &[
                    room("Root ward", (27, 25), (10, 6), Chapel),
                    room("Dew collectors", (57, 36), (8, 6), Well).store(),
                    room("Moss spring", (83, 18), (8, 7), Grove).store(),
                    room("Barkwrights' workshop", (109, 38), (11, 7), Grotto).with(SetPiece::RootWorkshop),
                    room("Split root", (140, 19), (9, 8), Grove),
                    room("Spore drying gallery", (169, 32), (9, 5), Grove).store(),
                    room("Orchard watch", (198, 20), (7, 7), Tower).store(),
                    room("Hanging nursery", (225, 33), (9, 6), Court).with(SetPiece::Overlook(1, 0)),
                    room("Sapfall", (232, 61), (7, 8), Well),
                    room("Wicker crossing", (199, 74), (9, 5), Catwalk).store(),
                    room("Hollow taproot", (163, 58), (8, 7), Grove),
                    room("Listening cloister", (127, 76), (9, 7), Cloister).store(),
                    room("Graft house", (94, 61), (8, 6), Grove),
                    room("Seed collectors' lodge", (65, 76), (9, 6), Chapel).store(),
                    room("Keeper's crossing", (36, 61), (9, 5), Fan),
                    room("Underroot pool", (20, 91), (8, 7), Well),
                    room("Veiled spring", (48, 109), (8, 6), Grotto),
                    room("Germination beds", (81, 94), (9, 7), Grove).store(),
                    room("Pilgrims' footbridge", (111, 111), (8, 5), Bridge).store(),
                    room("Hollow of the first tree", ROOT_TRAIL_START, (8, 7), Chapel).store(),
                    room("Heartseed chamber", ROOT_TRAIL_END, (8, 7), Grotto).with(SetPiece::SeedVault),
                    room("Council tree landing", (188, 116), (8, 7), Terrace),
                    room("Root aqueduct", (221, 120), (9, 5), Catwalk),
                    room("Canopy well", (232, 146), (7, 7), Well),
                    room("Pollen lanterns", (200, 160), (9, 7), Cloister).store(),
                    room("Root readers' alcove", (166, 146), (8, 6), Grove),
                    room("Fossil orchard", (130, 161), (9, 7), Grove),
                    room("Survey tether", (96, 146), (8, 5), Bridge).store(),
                    room("Bearing stones", (65, 154), (8, 6), Fan).store(),
                    room("Elara's descent", (38, 169), (8, 5), Chapel),
                ]
            },
        },
        Chapter::Survey => Itinerary {
            boundaries: [5, 12, 19],
            rooms: const {
                &[
                    room("Rope landing", (27, 24), (9, 6), Bridge),
                    room("Elara's datum camp", (58, 18), (9, 7), Chapel).with(SetPiece::DataStation),
                    room("Dry stream gauge", (85, 32), (7, 6), Well).store(),
                    room("Fossil seam", (114, 18), (9, 7), Grove),
                    room("Chainmen's court", (147, 33), (9, 6), Court).store(),
                    room("Windlass head", (180, 17), (7, 7), Terrace),
                    room("Incline gallery", (213, 33), (9, 6), Terrace),
                    room("Anemometer loft", (232, 60), (7, 8), Tower).store(),
                    room("Hanging plumb line", (199, 75), (8, 6), Bridge).with(SetPiece::DataStation),
                    room("Wind chimney", (163, 57), (7, 8), Well),
                    room("Mica reflector", (132, 74), (9, 6), Fan).store(),
                    room("Blind traverse", (99, 58), (8, 6), Grotto),
                    room("Return echo bridge", (66, 75), (9, 5), Catwalk),
                    room("Sounding chamber", SOUNDING_CHAMBER, (11, 8), Grotto),
                    room("Tripod gallery", (18, 110), (8, 6), Ribs).store(),
                    room("Inverted cascade", (51, 123), (7, 8), Well),
                    room("Broken hydrophone", (82, 101), (9, 6), Nave).with(SetPiece::DataStation),
                    room("Instrument workshop", (113, 120), (11, 7), Well).with(SetPiece::SurveyWorkshop),
                    room("Acoustic test drift", (147, 103), (9, 5), Ribs).store(),
                    room("Bellstone sample vault", (180, 123), (9, 7), Fan).store(),
                    room("Buried observatory", (215, 106), (8, 8), Fan).with(SetPiece::Overlook(0, -1)),
                    room("Collapsed meridian", (233, 142), (8, 6), Fan),
                    room("Reel keepers' walk", (198, 155), (9, 5), Catwalk).store(),
                    room("Clay impression beds", (166, 142), (9, 6), Grove),
                    room("Notebook archive", (131, 160), (9, 6), Chapel).with(SetPiece::SurveyArchive).store(),
                    room("Relay cablehead", (107, 148), (10, 6), Nave),
                ]
            },
        },
        Chapter::Relay => Itinerary {
            boundaries: [6, 14, 22],
            rooms: const {
                &[
                    room("Cable landing", (27, 146), (10, 7), Nave),
                    room("Insulator store", (58, 152), (7, 6), Chapel).store(),
                    room("Grounding well", (82, 141), (7, 6), Well),
                    room("Clamp gallery", (108, 150), (7, 6), Ribs).store(),
                    room("Cable saddles", (139, 145), (7, 6), Ribs),
                    room("Tension drum", (173, 152), (7, 6), Well).store(),
                    room("Line watch", (202, 144), (7, 6), Tower).store(),
                    room("East feeder", (230, 153), (10, 7), Terrace),
                    room("Induction stair", (232, 123), (7, 6), Terrace).store(),
                    room("Carrier hall", (212, 104), (10, 7), Nave).with(SetPiece::Transmitter),
                    room("Valve testing aisle", (183, 111), (7, 6), Ribs).store(),
                    room("Lensmakers' workshop", (153, 97), (10, 7), Cloister).with(SetPiece::RelayWorkshop),
                    room("Impulse line", (125, 109), (7, 6), Bridge),
                    room("Echo colonnade", (90, 99), (7, 6), Ribs).store(),
                    room("Repeating station", (58, 112), (7, 6), Court).with(SetPiece::Overlook(0, 1)),
                    room("West cableway", (29, 99), (7, 6), Catwalk),
                    room("Counterweight well", (18, 70), (7, 6), Well),
                    room("Suspension vault", (43, 60), (10, 7), Ribs).store(),
                    room("Listening gallery", (69, 72), (7, 6), Chapel).store(),
                    room("Sounding stair", (97, 58), (7, 6), Tower),
                    room("Crystal approach", (124, 68), (7, 6), Cloister).store(),
                    room("Warden gallery", RELAY_GALLERY, (13, 9), Court).with(SetPiece::WardenGallery),
                    room("Relay ledger archive", (183, 66), (7, 6), Chapel).store(),
                    room("Horn assembly", (211, 53), (10, 7), Ribs),
                    room("North bell", (238, 65), (7, 6), Tower).store(),
                    room("Resonance shaft", (232, 33), (7, 6), Well),
                    room("Copper sounding pipes", (204, 21), (7, 6), Ribs),
                    room("Silent span", (168, 32), (7, 6), Catwalk).store(),
                    room("Waveguide", (132, 22), (7, 6), Ribs),
                    room("Signal balcony", (98, 28), (7, 6), Fan).store(),
                    room("Outbound exchange", (75, 15), (10, 7), Nave),
                ]
            },
        },
        Chapter::Vault => Itinerary {
            boundaries: [9, 23, 35],
            rooms: const {
                &[
                    room("Intake watch", (24, 8), (8, 6), Nave),
                    room("Stone trash rack", (45, 36), (7, 5), Cloister).store(),
                    room("Bar-screen walk", (23, 57), (7, 5), Bridge).store(),
                    room("Silt traps", (42, 78), (8, 6), Weir),
                    room("Sediment well", (25, 99), (8, 6), Well),
                    room("Flush gallery", (42, 120), (7, 5), Grotto).store(),
                    room("Intake pump", PUMP_CENTERS[0], (11, 8), Kiln).with(SetPiece::PumpBank),
                    room("Foot-valve stair", (40, 159), (7, 5), Tower).store(),
                    room("Priming line", (81, 159), (8, 6), Weir).store(),
                    room("Reed strainer", (63, 140), (8, 6), Well),
                    room("Filter drums", (78, 120), (7, 5), Flue),
                    room("Filter backwash", (60, 99), (7, 5), Weir),
                    room("Pressure bell", (82, 78), (7, 5), Tower).store(),
                    room("East air riser", (61, 57), (8, 6), Nave),
                    room("Bleed valves", (79, 36), (7, 5), Cloister).store(),
                    room("Header watch", (63, 17), (7, 5), Bridge).with(SetPiece::Overlook(0, -1)),
                    room("Gauge stair", (103, 17), (7, 5), Terrace).store(),
                    room("Test manifold", (120, 36), (7, 5), Tower),
                    room("Metering pump", PUMP_CENTERS[1], (11, 8), Kiln).with(SetPiece::PumpBank),
                    room("Packing store", (125, 78), (7, 5), Terrace).store(),
                    room("Riveters' workshop", (104, 99), (11, 8), Catwalk).with(SetPiece::VaultWorkshop),
                    room("Pipe proving hall", (121, 120), (8, 6), Ribs).store(),
                    room("Ring gauge", (100, 140), (8, 6), Well),
                    room("Hammer arrestor", (122, 159), (7, 5), Grotto).store(),
                    room("Accumulator crown", (163, 159), (7, 5), Flue),
                    room("Gas pocket", (144, 140), (7, 5), Bridge),
                    room("Piston cage", (160, 120), (8, 6), Ribs).store(),
                    room("Expansion lift", (142, 99), (8, 6), Well),
                    room("Gauge bridge", (165, 78), (7, 5), Catwalk).store(),
                    room("Slip joint", (143, 57), (7, 5), Chapel),
                    room("Cable duct", (160, 36), (7, 5), Flue),
                    room("Shield vestibule", (141, 17), (8, 6), Nave).store(),
                    room("Access riser", (182, 17), (8, 6), Well),
                    room("Battery walk", (200, 36), (7, 5), Catwalk),
                    room("Wet-cell store", (181, 57), (7, 5), Chapel).store(),
                    room("Signal core", (201, 78), (11, 8), Court).with(SetPiece::CoreChamber),
                    room("Float gallery", (179, 99), (8, 6), Fan),
                    room("Cable sump", (202, 120), (7, 5), Cloister).store(),
                    room("Overflow court", (184, 140), (11, 8), Court).with(SetPiece::VentCourt),
                    room("Emergency sluice", (203, 159), (8, 6), Court).store(),
                    room("Low-water stair", (237, 159), (7, 5), Tower),
                    room("Outfall filters", (218, 140), (8, 6), Weir),
                    room("Drain inspector", (236, 120), (7, 5), Cloister).store(),
                    room("Scour basin", (215, 99), (11, 8), Court).with(SetPiece::VentCourt),
                    room("Dry return", (237, 78), (8, 6), Court).store(),
                    room("Tailwater flume", (218, 57), (8, 6), Well),
                    room("Spillway lookout", (240, 36), (7, 5), Grotto).store(),
                    room("Outlet lock", (220, 17), (8, 6), Nave),
                ]
            },
        },
        Chapter::Spillway => Itinerary {
            boundaries: [7, 17, 29],
            rooms: const {
                &[
                    room("Headwater landing", (26, 18), (8, 6), Nave),
                    room("Flood sentry post", (58, 26), (7, 5), Tower).with(SetPiece::SentryPost).store(),
                    room("Bell founders' court", (88, 14), (9, 6), Court),
                    room("Bell rope loft", (120, 25), (8, 6), Cloister).store(),
                    room("High water chapel", (151, 14), (8, 6), Fan),
                    room("Tide register", (183, 25), (7, 5), Nave).store(),
                    room("Gauge readers' gallery", (215, 17), (8, 6), Bridge).store(),
                    room("East staff gauge", (240, 32), (7, 6), Well),
                    room("Float chamber", (217, 54), (8, 6), Well),
                    room("Gauge calibration bench", (186, 48), (8, 6), Chapel).store(),
                    room("Stilling pipes", (155, 57), (7, 6), Flue),
                    room("Rain collectors", (124, 52), (8, 6), Grotto),
                    room("Staff bridge", (92, 59), (7, 5), Catwalk).store(),
                    room("Lower gauge stair", (59, 48), (7, 6), Tower),
                    room("Masons' bench", (29, 59), (9, 6), Court).store(),
                    room("West hoist", (15, 85), (7, 6), Tower),
                    room("Drum brake", (46, 95), (8, 6), Well).store(),
                    room("Chain pit", (77, 84), (7, 6), Well),
                    room("Counterweight walk", (109, 95), (9, 5), Catwalk).store(),
                    room("Keeper's grate", (142, 84), (8, 6), Terrace).store(),
                    room("Silt rake bay", (173, 95), (9, 6), Court),
                    room("Scour gate", (205, 84), (7, 6), Ribs),
                    room("Cable head", (236, 95), (7, 6), Tower).store(),
                    room("Emergency weir", (221, 124), (9, 6), Weir).store(),
                    room("Spill crest", (189, 116), (8, 5), Bridge).with(SetPiece::Overlook(0, -1)),
                    room("Breakwater teeth", (157, 128), (7, 6), Weir),
                    room("Overflow flume", (126, 117), (8, 5), Weir),
                    room("Fossil eddy", (94, 128), (8, 6), Grotto).store(),
                    room("Deeper water mark", (63, 117), (8, 6), Chapel),
                    room("Underfall passage", (31, 129), (8, 5), Catwalk).store(),
                    room("Still pool", (16, 155), (8, 6), Well),
                    room("Tailrace watch", (47, 164), (8, 6), Fan).store(),
                    room("Apron drains", (77, 152), (8, 5), Weir),
                    room("Boathook store", (102, 164), (7, 6), Cloister).store(),
                    room("Twin sluice house", FLOODWAY, (13, 9), Bridge).with(SetPiece::CoveredFloodway),
                    room("Flood wardens' landing", (161, 158), (8, 6), Terrace).store(),
                    room("Regent basin", REGENT_BASIN, (15, 10), Court).with(SetPiece::RegentBasin),
                    room("Broken dam", (217, 164), (9, 6), Weir),
                    room("Colony breach", (230, 141), (8, 6), Chapel),
                ]
            },
        },
    }
}
