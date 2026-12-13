use super::Chapter;

pub(super) fn inscription(chapter: Chapter) -> (&'static str, &'static str) {
    match chapter {
        Chapter::Burrow => (
            "LAMPMAKER'S LOG",
            "ELARA BORROWED A LAMP. SHE LEFT THE AMBER BURNING.",
        ),
        Chapter::Foundry => (
            "CASTER'S MARK",
            "SIX CASTINGS COOLING. THE SEVENTH WENT DOWN THE SHAFT.",
        ),
        Chapter::Roots => ("ELARA'S CUT", "THIS ROOT GREW OVER MY MARK IN A SINGLE NIGHT."),
        Chapter::Survey => (
            "ELARA'S FIELD NOTE",
            "I AIMED AT THE RELAY. ITS LIGHT BLINKED TWICE BACK.",
        ),
        Chapter::Relay => ("RELAY LOG", "THE LAST REPLY CAME BEFORE WE SENT THE SIGNAL."),
        Chapter::Vault => ("PUMP LOG", "VALVES CLOSED. THE WHEEL IS TURNING BACKWARDS."),
        Chapter::Spillway => ("HIGH WATER MARK", "CLAW MARKS ABOVE THE HIGHEST FLOOD LINE."),
    }
}

// Each row sets the combat cadence of one mission, from quiet to defended.
pub(super) fn pressure(chapter: Chapter, stage: usize, room: usize) -> usize {
    let beats: &[usize] = match chapter {
        Chapter::Burrow => {
            use super::itineraries::{itinerary, SetPiece};
            let rooms = itinerary(chapter).rooms;
            if room == 0 || rooms[room].set_piece == SetPiece::AmberWorkbench {
                return 0;
            }
            if rooms[room - 1].set_piece == SetPiece::AmberWorkbench {
                return 7;
            }
            &[1, 2, 1, 3]
        }
        Chapter::Foundry
            if super::itineraries::itinerary(chapter).rooms[room].set_piece
                == super::itineraries::SetPiece::CastingFurnace =>
        {
            return 0
        }
        Chapter::Foundry => &[1, 3, 2, 4],
        Chapter::Roots
            if super::itineraries::itinerary(chapter).rooms[room].set_piece
                == super::itineraries::SetPiece::RootWorkshop =>
        {
            return 0
        }
        Chapter::Roots => &[2, 1, 3, 1, 4],
        Chapter::Survey
            if matches!(
                super::itineraries::itinerary(chapter).rooms[room].set_piece,
                super::itineraries::SetPiece::SurveyWorkshop | super::itineraries::SetPiece::DataStation
            ) =>
        {
            return 0
        }
        Chapter::Survey if stage == 0 && room == 0 => return 0,
        Chapter::Survey => &[1, 1, 2, 4],
        Chapter::Relay
            if matches!(
                super::itineraries::itinerary(chapter).rooms[room].set_piece,
                super::itineraries::SetPiece::Transmitter | super::itineraries::SetPiece::RelayWorkshop
            ) =>
        {
            return 0
        }
        Chapter::Relay => &[2, 3, 1, 3],
        Chapter::Vault
            if matches!(
                super::itineraries::itinerary(chapter).rooms[room].set_piece,
                super::itineraries::SetPiece::PumpBank | super::itineraries::SetPiece::VaultWorkshop
            ) =>
        {
            return 0
        }
        Chapter::Vault => &[1, 3, 2, 2, 3],
        Chapter::Spillway => &[2, 1, 3, 4],
    };
    beats[(room + stage) % beats.len()]
}
