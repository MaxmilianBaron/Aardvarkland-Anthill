use super::{known, ui_label, ui_rect, Chapter, Game, LabelBox, HEADER_HEIGHT, HEIGHT, WIDTH};
use crate::{
    linear_campaign::{
        self,
        pumps::Bank,
        transmitter::Band,
        vest_foundry::Job,
        workshop::{Recipe, Station},
    },
    render::instruments::Icon,
};

pub(super) struct Pin {
    pub tile: (i32, i32),
    icon: Icon,
    name: &'static str,
    done: bool,
}

pub(super) fn discovered(g: &Game) -> Vec<Pin> {
    let mut pins = Vec::new();
    if linear_campaign::reference_fixtures() {
        return pins;
    }
    let mission = linear_campaign::mission(g.chapter);
    let p = &g.map_progress;
    let mut add = |(x, y): (usize, usize), icon, name, done| {
        let tile = (x as i32, y as i32);
        if known(g, tile.0, tile.1) {
            pins.push(Pin {
                tile,
                icon,
                name,
                done,
            });
        }
    };
    if let Some(bench) = mission.workshop {
        add(
            bench.cabinet().tile(0, 1),
            Icon::bench(g.chapter),
            Recipe::for_chapter(g.chapter)
                .expect("Workshop recipe")
                .room,
            p.workshop.completed(Station::Press),
        );
    }
    match g.chapter {
        Chapter::Foundry => {
            let (x, y) = linear_campaign::vest_foundry::panel();
            add(
                (x + 1, y),
                Icon::Furnace,
                "Vest mould",
                matches!(p.vest_job, Job::Worn { .. }),
            );
        }
        Chapter::Relay => {
            for &stand in &mission.receiver_stands {
                add(
                    stand,
                    Icon::Radio,
                    "Transmitter",
                    p.tuner.band == Band::Locked,
                );
            }
        }
        Chapter::Survey => {
            for (i, &tile) in mission.receiver_stands.iter().enumerate() {
                add(
                    tile,
                    Icon::Compass,
                    linear_campaign::survey::NAMES[i],
                    i < usize::from(p.survey_markers),
                );
            }
        }
        Chapter::Vault => {
            for (bank, name, done) in [
                (Bank::Intake, "Intake", p.pumps.primed),
                (Bank::Meter, "Metering", p.pumps.online),
            ] {
                let (x, y) = bank.face();
                add((x, y - 1), Icon::Valve, name, done);
            }
        }
        Chapter::Spillway => {
            for (i, name) in ["Walkway", "Bridge"].into_iter().enumerate() {
                let pos = linear_campaign::floodway::approach(i);
                add(
                    (pos.x as usize, pos.y as usize),
                    Icon::Valve,
                    name,
                    p.spillway_gate[i] > 0.,
                );
            }
        }
        _ => {}
    }
    pins
}

impl Pin {
    pub fn draw(
        &self,
        frame: &mut [u32],
        factor: usize,
        (cx, cy): (i32, i32),
        local: bool,
        arrow: LabelBox,
        used: &[LabelBox],
    ) -> Option<LabelBox> {
        let ink = if self.done { 0x71e3be } else { 0xffc370 };
        let size = if local { 34 } else { 18 };
        let line = if self.done { "DONE" } else { "PENDING" };
        let width = if local {
            size + 16 + self.name.len().max(line.len()) as i32 * 6
        } else {
            size
        };
        for offset in [0, -size - 4, size + 4] {
            let x = cx - width / 2;
            let y = cy + offset - size / 2;
            let bounds = LabelBox {
                left: x - 2,
                top: y - 2,
                right: x + width + 2,
                bottom: y + size + 2,
            };
            if bounds.left < 4
                || bounds.top < HEADER_HEIGHT + 4
                || bounds.right > WIDTH as i32 - 4
                || bounds.bottom > HEIGHT as i32 - 4
                || bounds.overlaps(arrow)
                || used.iter().any(|b| bounds.overlaps(*b))
            {
                continue;
            }
            ui_rect(frame, factor, x, y, width, size, ink);
            ui_rect(frame, factor, x + 1, y + 1, width - 2, size - 2, 0x101b20);
            self.icon
                .draw(frame, factor, x + size / 2, y + size / 2, size - 4);
            if local {
                ui_label(frame, factor, x + size + 6, y + 7, self.name, 1, 0xf5ebcf);
                ui_label(frame, factor, x + size + 6, y + 20, line, 1, ink);
            }
            return Some(bounds);
        }
        None
    }
}
