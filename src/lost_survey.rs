use super::*;
pub(super) mod surfaces;
pub fn control_hint(game: &Game, tile: (usize, usize)) -> Option<(&'static str, &'static str)> {
    if game.chapter != Chapter::Survey {
        return None;
    }
    let index = linear_campaign::markers().iter().position(|&marker| marker == tile)?;
    let next = usize::from(game.map_progress.survey_markers);
    let status = if index < next {
        "TONE RECORDED"
    } else if index == next {
        "SPACE TO SOUND MARKER"
    } else {
        match next {
            0 => "SOUND THE ECHO MARK FIRST",
            _ => "SOUND THE VENT MARK NEXT",
        }
    };
    let hint = if index < next {
        "BEARING LOGGED"
    } else if index == next {
        "SPACE - UNFOLD RECEIVER"
    } else {
        status
    };
    return Some((linear_campaign::survey::NAMES[index], hint));
}
