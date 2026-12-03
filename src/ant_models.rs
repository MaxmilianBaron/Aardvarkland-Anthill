// Skip low-coverage fringe pixels when drawing solid ants and shell fragments.
pub const SOLID_ALPHA:u8=200;

pub const ATLAS:&[u8;288*264*4*20]=include_bytes!("../assets/ant-chitin-dark-v2.bgra");
pub const DEBRIS:&[u8;128*128*4*16]=include_bytes!("../assets/ant-debris-species.bgra");
pub const AMMO:&[u8;192*192*4*2]=include_bytes!("../assets/ammo-boxes-detailed.bgra");
pub const SIDE_ATTACK:&[u8;288*264*4*3]=include_bytes!("../assets/ant-attack-profile.bgra");
pub const SPITTER_TRANSITIONS:&[u8;288*264*4*4]=include_bytes!("../assets/spitter-transitions.bgra");
pub const WARDEN_REACTIONS:&[u8;288*264*4*4]=include_bytes!("../assets/warden-reactions.bgra");
// Front light hit, front heavy hit, profile heavy hit, profile collapse.
pub const HIT_REACTIONS:[&[u8;288*264*4*4];4]=[
    include_bytes!("../assets/ant-0-reactions.bgra"),
    include_bytes!("../assets/ant-1-reactions.bgra"),
    include_bytes!("../assets/ant-2-reactions.bgra"),
    include_bytes!("../assets/ant-3-reactions.bgra"),
];
pub const MELEE_TRANSITIONS:[&[u8;288*264*4*4];3]=[
    include_bytes!("../assets/ant-0-transitions.bgra"),
    include_bytes!("../assets/ant-1-transitions.bgra"),
    include_bytes!("../assets/ant-3-transitions.bgra"),
];
pub const CORPSES:&[u8;288*264*4*4]=include_bytes!("../assets/ant-corpses-wounded.bgra");
