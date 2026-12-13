pub(crate) mod surfaces;

use super::*;
use enemy_ai::EnemyTactics;
use Activation::*;
use PickupKind::*;

const EXTENT: (usize,usize) = (81,66);
pub const ENTRY: Point = point(18.5,51.5);
pub const ARCHIVE_GATE: &[(usize,usize)] = &[(62,42),(63,42),(64,42),(65,42)];
pub const RETURN_GATES: &[(usize,usize)] = &[
    (37,52),(38,52),(39,52),(40,52),(52,55),(52,56),(52,57),(52,58),
];
pub const EXIT_CONTROL: (usize,usize) = (37,60);
pub const EXIT_APPROACH: Point = point(37.5,59.5);
pub const EXIT_LANDING: Point = point(41.5,62.5);
const EXIT: &[(usize,usize)] = &[(39,60),(40,60),(41,60),(42,60),(43,60)];
pub const MARKERS: [(usize,usize);3] = [(15,23),(40,12),(64,23)];
pub const APPROACH: [Point;3] = [point(15.5,24.5),point(40.5,13.5),point(64.5,24.5)];
pub const NOTEBOOK: Point = point(63.5,48.5);
pub const PANELS: [(usize,usize);2] = [(11,36),(69,30)];
pub const SECRET_APPROACH: [Point;2] = [point(11.5,35.5),point(68.5,30.5)];
pub const CACHES: [Point;2] = [point(8.5,40.5),point(74.5,31.5)];
const SECRETS: &[Secret] = &[
    Secret {
        name:"ELARA'S FIELD CACHE",door: Door::secret(&[(9,36),(10,36),(11,36),(12,36),(13,36)], b'1'), discovery:&[CACHES[0]],
    },
    Secret {
        name:"ROOTKEEPER'S NICHE",door: Door::secret(&[(69,29),(69,30),(69,31)], b'2'), discovery:&[CACHES[1]],
    },
];

pub const SUPPLIES: &[Pickup] = &[
    Pickup::new(point(10.5,63.5),FirstAid(30),0.53,0.58),
    Pickup::new(point(20.5,51.5),Cells(36),0.53,0.58),
    Pickup::new(point(31.5,42.5),Cells(34),0.53,0.58),
    Pickup::new(point(35.5,37.5),Rivets(10),0.60,0.58),
    Pickup::new(point(15.5,25.5),Cells(34),0.53,0.58),
    Pickup::new(CACHES[0],Rivets(12),0.60,0.58),
    Pickup::new(point(49.5,6.5),FirstAid(40),0.53,0.58),
    Pickup::new(point(38.5,6.5),Cells(36),0.53,0.58),
    Pickup::new(point(62.5,27.5),Cells(36),0.53,0.58),
    Pickup::new(CACHES[1],Vest(60),0.62,0.58),
    Pickup::new(point(58.5,48.5),Cells(22),0.53,0.58),
    Pickup::new(NOTEBOOK,ObjectiveItem(MissionItem::SurveyNotebook),0.73,0.64),
    Pickup::new(point(66.5,52.5),Cells(36),0.53,0.58),
    Pickup::new(point(55.5,53.5),FirstAid(45),0.53,0.58),
];

const SPAWNS: &[Spawn] = &[
    // Cartographer's camp
    Spawn::spitter(point(16.5, 49.5), Nearby),
    Spawn::guard(point(6.5, 60.5), Nearby),
    Spawn::spitter(point(20.5, 48.5), Nearby),
    Spawn::worker(point(21.5, 49.5), Buried),
    // Survey table
    Spawn::worker(point(27.5, 41.5), Nearby),
    Spawn::guard(point(32.5, 38.5), Nearby),
    Spawn::spitter(point(33.5, 45.5), Nearby),
    Spawn::worker(point(37.5, 40.5), Nearby),
    Spawn::spitter(point(39.5, 45.5), Buried),
    Spawn::spitter(point(29.5, 38.5), Nearby),
    Spawn::worker(point(41.5, 41.5), Nearby),
    // Echo mark
    Spawn::worker(point(14.5, 27.5), Nearby),
    Spawn::guard(point(18.5, 32.5), Buried),
    Spawn::spitter(point(20.5, 24.5), Nearby),
    Spawn::spitter(point(12.5, 26.5), Nearby),
    Spawn::spitter(point(21.5, 31.5), Nearby),
    // Vent mark
    Spawn::worker(point(35.5, 13.5), Nearby),
    Spawn::guard(point(36.5, 6.5), Nearby),
    Spawn::spitter(point(40.5, 17.5), Nearby),
    Spawn::worker(point(51.5, 8.5), Nearby),
    Spawn::spitter(point(44.5, 16.5), Buried),
    // Drip mark
    Spawn::spitter(point(57.5, 24.5), Nearby),
    Spawn::guard(point(59.5, 30.5), Nearby),
    Spawn::spitter(point(64.5, 25.5), Nearby),
    Spawn::worker(point(65.5, 30.5), Buried),
    Spawn::spitter(point(61.5, 32.5), Nearby),
    // Notebook archive
    Spawn::worker(point(56.5, 46.5), Nearby),
    Spawn::guard(point(60.5, 47.5), Nearby),
    Spawn::warden(point(63.5, 45.5), Nearby),
    Spawn::worker(point(67.5, 48.5), Nearby),
    Spawn::spitter(point(60.5, 52.5), Nearby),
    // Return arch
    Spawn::worker(point(36.5, 57.5), Objective),
    Spawn::guard(point(45.5, 55.5), Objective),
    Spawn::spitter(point(45.5, 59.5), Objective),
    Spawn::worker(point(34.5, 74.5), ExitOpen),
    Spawn::spitter(point(53.5, 82.5), ExitOpen),
    // Defenders of the new upper and lower routes.
    Spawn::spitter(point(68.5, 78.5), Nearby),
    Spawn::spitter(point(72.5, 78.5), Nearby),
    Spawn::spitter(point(75.5, 79.5), Nearby),
    Spawn::guard(point(66.5, 82.5), Nearby),
    Spawn::spitter(point(70.5, 82.5), Nearby),
    Spawn::spitter(point(74.5, 83.5), Nearby),
    Spawn::spitter(point(78.5, 81.5), Nearby),
    Spawn::worker(point(66.5, 86.5), Nearby),
    Spawn::spitter(point(72.5, 86.5), Nearby),
    Spawn::spitter(point(77.5, 87.5), Nearby),
    Spawn::spitter(point(64.5, 89.5), Nearby),
    Spawn::worker(point(67.5, 91.5), Nearby),
    Spawn::spitter(point(71.5, 91.5), Nearby),
    Spawn::spitter(point(77.5, 92.5), Nearby),
    Spawn::spitter(point(70.5, 94.5), Nearby),
    Spawn::worker(point(74.5, 94.5), Nearby),
    Spawn::spitter(point(77.5, 95.5), Nearby),
    Spawn::spitter(point(68.5, 97.5), Nearby),
    Spawn::spitter(point(72.5, 98.5), Nearby),
];

const WAVES: &[Wave] = &[
    Wave { stand: point(18.5, 51.5), vents: &[point(14.5, 51.5), point(22.5, 51.5), point(18.5, 47.5)], count: 5, requires: Always },
    Wave { stand: point(34.5, 39.5), vents: &[point(30.5, 39.5), point(38.5, 39.5), point(34.5, 43.5)], count: 7, requires: Always },
    Wave { stand: point(16.5, 28.5), vents: &[point(12.5, 28.5), point(20.5, 28.5), point(16.5, 24.5)], count: 6, requires: Always },
    Wave { stand: point(37.5, 16.5), vents: &[point(33.5, 16.5), point(41.5, 16.5), point(37.5, 12.5)], count: 5, requires: Always },
    Wave { stand: point(60.5, 28.5), vents: &[point(56.5, 28.5), point(64.5, 28.5), point(60.5, 24.5)], count: 6, requires: Always },
    Wave { stand: point(61.5, 49.5), vents: &[point(57.5, 49.5), point(65.5, 49.5), point(61.5, 45.5)], count: 6, requires: Always },
    Wave { stand: point(41.5, 57.5), vents: &[point(37.5, 57.5), point(45.5, 57.5), point(40.5, 53.5)], count: 5, requires: Objective },
];

static GEOMETRY:Geometry=ancient_burrow::geometry(Chapter::SURVEY,Geometry::flat()
    .ceiling_region((44,5,54,14),2.33)
    .floor_region((4,59,10,63),-0.16)
    .floor_region((8,62,12,64),-0.16)
    .floor_region((8,64,12,64),-0.31)
    .ceiling_region((4,52,10,64),2.05)
    .floor_region((29,8,30,13),0.15)
    .ceiling_region((28,7,31,14),1.83)
    .floor_region((31,12,43,20),0.15)
    .floor_region((54,44,68,53),0.18)
    .ceiling_region((12,47,23,55),1.38)
    .ceiling_region((27,37,42,47),1.85)
    .ceiling_region((11,23,22,32),1.72)
    .ceiling_region((31,12,43,20),2.20)
    .ceiling_region((53,22,67,34),2.02)
    .ceiling_region((55,44,68,53),2.38)
    .ceiling_region((36,55,46,62),1.77));

pub const DEFINITION:MapDefinition=MapDefinition {
    map_extent:EXTENT,geometry:&GEOMETRY,save_id:"elaras-survey",title:"ELARA'S LOST SURVEY",
    landmarks:&[
        Landmark { tile: (49, 6), label: "Echo sounding chamber" },
        Landmark { tile: (10, 63), label: "Elara's dig camp" },
        Landmark { tile: (30, 11), label: "Resonance gallery" },
        Landmark {tile:(18,51),label:"Elara's camp"},
        Landmark {tile:(34,42),label:"Survey table"},
        Landmark {tile:(17,28),label:"I Echo mark"},
        Landmark {tile:(37,16),label:"II Vent mark"},
        Landmark {tile:(61,28),label:"III Drip mark"},
        Landmark {tile:(61,49),label:"Notebook archive"},
        Landmark {tile:(41,59),label:"Return arch"},
    ],
    score:music::Track::Survey,par:240,tiles:TileSource::Text { source:include_str!("lost_survey.tiles"),fill:b'Z' },
    entry:ENTRY,angle:-0.68,loadout,
    carry_min_cells:0,radio:Some(radio),enemy_tactics:EnemyTactics::Tactical,
    spawns: &forward_route::spawns::<{ SPAWNS.len() + forward_route::wing(Chapter::Survey).count() }>(Chapter::Survey, SPAWNS),waves:WAVES,pickups: &forward_route::pickups::<{ SUPPLIES.len() + 2 + forward_route::wing(Chapter::Survey).supply_count() }>(Chapter::Survey, SUPPLIES),
    exit:Exit {door: Door::sliding(EXIT_CONTROL, EXIT, b'F'), lever:true,requires:Objective,

        required_label:"ELARA'S NOTEBOOK REQUIRED",status:"RETURN PATH",results:"SURVEY RECOVERED"},
    update:None,secret_total:SECRETS.len(),secrets:SECRETS,burrow_mechanisms:false,
    shade:surfaces::light,
};

fn loadout(game:&mut Game) {
    game.loadout.grant(Tool::Resonator);
    game.loadout.tool=Tool::Resonator;
    game.loadout.ammo=26;
    game.loadout.grant(Tool::Riveter);
    game.loadout.rivets=8;
}

const MARKER_NAMES: [&str;3] = ["I ECHO MARK", "II VENT MARK", "III DRIP MARK"];
pub fn control_hint(game:&Game,tile:(usize,usize))->Option<(&'static str,&'static str)> {
    if game.chapter==Chapter::ROOTS && roots::is_survey_exit(tile)
        && game.map_progress.secret_progress[roots::LOST_SURVEY_SECRET].1 {
        return Some(("SECRET EXIT",if game.core {"SPACE TO REVIEW"} else {"ROOT SEED REQUIRED"}));
    }
    if game.chapter!=Chapter::SURVEY {return None;}
    let index=linear_campaign::markers().iter().position(|&marker|marker==tile)?;
    let next=usize::from(game.map_progress.survey_markers);
    let status=if index<next {"TONE RECORDED"} else if index==next {"SPACE TO SOUND MARKER"} else {
        match next {0=>"SOUND THE ECHO MARK FIRST",_=>"SOUND THE VENT MARK NEXT"}
    };
    if !linear_campaign::reference_fixtures() {
        let hint = if index < next { "BEARING LOGGED" } else if index == next { "SPACE - UNFOLD RECEIVER" } else { status };
        return Some((linear_campaign::survey::NAMES[index], hint));
    }
    Some((MARKER_NAMES[index],status))
}

fn radio(g:&Game)->Option<RadioCue> {
    if let Some(t)=g.objective_at {
        return transmission(g.time-t,&[("ELARA'S NOTEBOOK","I HEARD THE COUNCIL TREE THROUGH A SINGLE ROOT."),
            ("ELARA'S NOTEBOOK","THE RETURN ARCH FOLLOWS THAT ROOT TO THE RELAY.")]);
    }
    if let Some(t)=g.map_progress.archive_opened_at {
        return transmission(g.time-t,&[("SURVEY ARCHIVE","THREE TONES MATCH. ELARA'S NOTEBOOK IS INSIDE.")]);
    }
    transmission(g.time,&[("ELARA'S FIELD NOTE","I CAME TO THE DEEP TUNNELS TO HEAR FOR MYSELF."),
        ("ELARA'S FIELD NOTE","FROM THE TABLE: ECHO, VENT, THEN DRIP.")])
}
