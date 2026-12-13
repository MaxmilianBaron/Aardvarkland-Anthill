use super::*;

pub(crate) fn radio(game: &Game) -> Option<RadioCue> {
    if let Some(at) = game.map_progress.exit_opened_at {
        let line = match game.chapter {
            Chapter::Relay => ("CELINE", "I HAVE THE ORDERS. FOLLOW THE LIFT TO THE VAULT."),
            Chapter::Vault => ("VAULT", "SIGNAL CUT. LOCAL SPILLWAY CONTROL ONLY."),
            Chapter::Spillway => ("CELINE", "THE WATER IS FALLING BELOW THE COUNCIL TREE."),
            Chapter::Roots => ("SABLE", "ELARA LEFT HER SURVEY LINE HERE. FOLLOW IT DOWN."),
            Chapter::Survey => ("ELARA'S NOTEBOOK", "THE RETURN ARCH LEADS TO THE RELAY."),
            _ => ("SABLE", "THE PASSAGE AHEAD IS OPEN."),
        };
        return transmission(game.time - at, &[line]);
    }
    if game.chapter == Chapter::Roots {
        if let Some(at) = game.objective_at {
            if let Some(cue) =
                transmission(game.time - at, &[("SABLE", "THE SEED OPENS THE ROOT CUT. CROSS TO THE COUNCIL TREE.")])
            {
                return Some(cue);
            }
        }
    }
    if game.chapter == Chapter::Spillway {
        let boss = regent(game);
        if boss.alerted && boss.hp > 0 && distance(game.pos, boss.pos) < 10.0 {
            return Some(RadioCue { speaker: "SABLE", message: "FIRE WHILE THE REGENT RECOVERS." });
        }
    }
    if let Some(at) = game.inscription_at {
        let line = chambers::inscription(game.chapter);
        if let Some(cue) = transmission(game.time - at, &[line]) {
            return Some(cue);
        }
    }
    let opening = match game.chapter {
        Chapter::Burrow => ("MILO", "FOLLOW THE WATCH TUNNEL TO THE AMBER WORKSHOP."),
        Chapter::Foundry => ("CELINE", "FOLLOW THE CASTINGS DOWN TO THE QUENCH COURT."),
        Chapter::Roots => ("SABLE", "THE SEED CHAMBER IS BEYOND THE NURSERY."),
        Chapter::Relay => ("MILO", "FOLLOW THE CABLE TO CARRIER HALL. THE OPTICS BENCH IS BEYOND IT."),
        Chapter::Vault => ("SABLE", "FOLLOW THE PIPEWORK. CUT THE SIGNAL AT THE CORE."),
        Chapter::Spillway => ("SABLE", "FOLLOW THE HIGH WATER MARKS. THE LAST TWO WINCHES GUARD THE BASIN."),
        Chapter::Survey => ("ELARA'S FIELD NOTE", "MY RECEIVER IS AT CAMP. FIND THE TONE FROM THREE STATIONS."),
    };
    transmission(game.time, &[opening])
}
