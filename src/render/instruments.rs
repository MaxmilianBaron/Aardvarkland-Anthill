use crate::{
    hud::{ui_center, ui_label, ui_rect, HUD},
    linear_campaign::{
        self,
        pumps::Circuit,
        survey,
        transmitter::Band,
        vest_foundry::Job,
        workshop::{self, Recipe, Station, Task},
    },
    maps::{Chapter, PickupKind},
    settings::{self, Action, Settings},
    Game, WIDTH,
};

const INK: u32 = 0x101619;
const PAPER: u32 = 0xf5ebcf;
const BRASS: u32 = 0xffc370;
const STEEL: u32 = 0x9baead;
const JADE: u32 = 0x71e3be;
const LILAC: u32 = 0xd6b9ff;
const LINE: u32 = 0x445454;
const WELL: u32 = 0x111d21;
const BRONZE: u32 = 0xa57041;

#[derive(Clone, Copy)]
pub(crate) enum Icon {
    Vise,
    Press,
    Kit,
    Furnace,
    Compass,
    Radio,
    Valve,
    Coil,
    Lens,
}

impl Icon {
    pub fn bench(chapter: Chapter) -> Self {
        match chapter {
            Chapter::Survey => Self::Compass,
            Chapter::Roots => Self::Coil,
            Chapter::Relay => Self::Lens,
            Chapter::Vault => Self::Valve,
            _ => Self::Vise,
        }
    }

    fn colors(self) -> (u32, u32) {
        match self {
            Self::Coil => (0x19362d, 0x7cd3a4),
            Self::Compass => (0x302440, LILAC),
            Self::Lens | Self::Radio => (0x192f4c, 0x92cdff),
            Self::Valve => (0x153539, 0x6ed1d6),
            Self::Furnace => (0x42241b, 0xff9861),
            _ => (0x35291f, BRASS),
        }
    }

    pub fn draw(self, frame: &mut [u32], factor: usize, cx: i32, cy: i32, size: i32) {
        const SHEET: &[u8; 96 * 96 * 4 * 9] = include_bytes!("../../assets/workshop-icons.bgra");
        blit(
            frame,
            factor,
            cx,
            cy,
            size,
            &SHEET[self as usize * 96 * 96 * 4..],
            96,
        );
    }
}

fn blit(frame: &mut [u32], factor: usize, cx: i32, cy: i32, size: i32, pixels: &[u8], edge: usize) {
    let start_x = (cx - size / 2) as usize * factor;
    let start_y = (cy - size / 2) as usize * factor;
    let w = size as usize * factor;
    for y in 0..w {
        let row = (y + start_y) * WIDTH * factor + start_x;
        let source = y * edge / w * edge;
        for x in 0..w {
            let i = (source + x * edge / w) * 4;
            let alpha = u32::from(pixels[i + 3]);
            if alpha == 0 {
                continue;
            }
            let dst = &mut frame[row + x];
            let mix = |n: usize| {
                ((pixels[i + n] as u32 * alpha + ((*dst >> (8 * n)) & 255) * (255 - alpha) + 127)
                    / 255)
                    << (8 * n)
            };
            *dst = mix(0) | mix(1) | mix(2);
        }
    }
}

struct Panel<'a> {
    frame: &'a mut [u32],
    factor: usize,
    settings: &'a Settings,
}

impl Panel<'_> {
    fn fill(&mut self, x: i32, y: i32, w: i32, h: i32, c: u32) {
        ui_rect(self.frame, self.factor, x, y, w, h, c);
    }
    fn plate(&mut self, x: i32, y: i32, w: i32, h: i32, edge: u32, c: u32) {
        self.fill(x, y, w, h, edge);
        self.fill(x + 2, y + 2, w - 4, h - 4, c);
    }
    fn caption(&mut self, x: i32, y: i32, s: &str, c: u32) {
        ui_label(self.frame, self.factor, x, y, s, 2, c);
    }
    fn center(&mut self, x: i32, y: i32, s: &str, c: u32) {
        ui_center(self.frame, self.factor, x, y, s, 2, c);
    }
    fn key(&self, action: Action) -> String {
        settings::key_name(self.settings.key(action)).to_ascii_uppercase()
    }
    fn pair(&self) -> String {
        format!("{}/{}", self.key(Action::Left), self.key(Action::Right))
    }
    fn meter(&mut self, x: i32, y: i32, width: i32, h: i32, t: f32, color: u32) {
        self.fill(x, y, width, h, 0x354549);
        self.fill(x, y, (t.clamp(0.0, 1.0) * width as f32) as i32, h, color);
    }
    fn sprite(&mut self, cx: i32, cy: i32, size: i32, pixels: &[u8], edge: usize) {
        blit(self.frame, self.factor, cx, cy, size, pixels, edge);
    }
    fn icon(&mut self, icon: Icon, cx: i32, cy: i32, size: i32) {
        icon.draw(self.frame, self.factor, cx, cy, size);
    }
    fn header(&mut self, icon: Icon, category: &str, title: &str) {
        for p in &mut self.frame[..WIDTH * HUD as usize * self.factor * self.factor] {
            *p = (*p >> 1) & 0x7f7f7f;
        }
        self.plate(126, 46, 804, 414, 0x0c0b09, 0x553826);
        self.plate(130, 50, 796, 406, BRONZE, INK);
        let (tint, accent) = icon.colors();
        self.fill(138, 58, 780, 84, tint);
        self.fill(138, 141, 780, 2, accent);
        for x in [142, 908] {
            for y in [62, 438] {
                self.fill(x, y, 6, 6, BRONZE);
                self.fill(x, y, 4, 2, BRASS);
            }
        }
        self.icon(icon, 192, 100, 72);
        self.caption(250, 74, category, accent);
        ui_label(self.frame, self.factor, 249, 101, title, 3, PAPER);
    }
    fn footer(&mut self, action: &str, back: bool) {
        self.fill(154, 391, 748, 2, LINE);
        let exit = if back {
            format!("{} - LEAVE", self.key(Action::Backward))
        } else {
            String::new()
        };
        if back && (action.len() + exit.len()) * 12 <= 691 {
            self.caption(168, 413, action, BRASS);
            self.caption(888 - exit.len() as i32 * 12, 413, &exit, STEEL);
        } else {
            self.center(528, 413, action, BRASS);
        }
    }
    fn station_detail(&mut self, chapter: Chapter, i: usize, y: i32) {
        let u = if i == 0 { 0.25 } else { 0.75 };
        // Same pixels as the tool face in the hall. Preserve the sheet's 2:1 aspect.
        let f = self.factor;
        let size = 72 * f;
        for row in 0..size {
            let v = (row as f32 + 0.5) * workshop::TOP / size as f32;
            let at = ((y as usize + 6) * f + row) * WIDTH * f + 175 * f;
            for (x, pixel) in self.frame[at..at + size].iter_mut().enumerate() {
                let offset = ((x as f32 + 0.5) / size as f32 - 0.5) * workshop::TOP * 0.5;
                *pixel = workshop::texture(chapter, u + offset, v);
            }
        }
    }

    fn bench_task(&mut self, task: Task, now: f32) {
        let key = self.key(Action::Interact);
        match task {
            Task::Stamp {
                pairs, retry_at, ..
            } => {
                self.header(
                    Icon::Press,
                    "AMBER WORKSHOP   /   PRESS",
                    "STAMP THE RIVET STRIP",
                );
                let Some((x, target, radius)) = task.gauge(now) else {
                    return;
                };
                self.caption(168, 169, &format!("STROKE {} OF 3", pairs + 1), STEEL);
                self.caption(657, 169, &format!("{} OF 6 STAMPED", pairs * 2), BRASS);
                self.plate(166, 207, 724, 49, LINE, WELL);
                self.fill(
                    170 + ((target - radius) * 716.) as i32,
                    211,
                    (radius * 1432.) as i32,
                    41,
                    0x36785e,
                );
                for i in 0..=32 {
                    self.fill(
                        170 + i * 715 / 32,
                        213,
                        2,
                        if i % 4 == 0 { 13 } else { 6 },
                        STEEL,
                    );
                }
                self.fill(
                    167 + (x * 716.) as i32,
                    201,
                    6,
                    61,
                    if now < retry_at { 0xff876a } else { PAPER },
                );
                let on = (x - target).abs() <= radius;
                self.center(
                    528,
                    278,
                    if now < retry_at {
                        "MISSED   /   TRY THE NEXT PASS"
                    } else if on {
                        "PRESS NOW"
                    } else {
                        "CATCH THE MARKER IN THE GREEN BAND"
                    },
                    if on && now >= retry_at { JADE } else { PAPER },
                );
                for n in 0..6 {
                    let x = 278 + 80 * n + 12 * (n / 2);
                    let edge = match (n / 2).cmp(&i32::from(pairs)) {
                        std::cmp::Ordering::Less => JADE,
                        std::cmp::Ordering::Equal => BRASS,
                        _ => LINE,
                    };
                    self.plate(x, 317, 76, 48, edge, WELL);
                    if n / 2 < i32::from(pairs) {
                        self.fill(x + 8, 325, 60, 32, 0x397d68);
                    }
                    self.center(x + 38, 334, &(n + 1).to_string(), edge);
                }
                self.footer(&format!("{key} - STAMP TWO"), true);
            }
            Task::Wind { contacts, pair } => {
                self.header(
                    Icon::Coil,
                    "BARKWRIGHTS   /   WINDER",
                    "POWER ALL SIX CONTACTS",
                );
                self.center(528, 172, "FLIP A PAIR TO REVERSE BOTH CONTACTS", PAPER);
                for n in 0..6 {
                    let x = 184 + 116 * n;
                    let lit = (contacts & (1 << n)) != 0;
                    let edge = if lit { JADE } else { LINE };
                    self.plate(x, 220, 108, 91, edge, if lit { 0x20463a } else { WELL });
                    self.fill(x + 25, 238, 58, 12, edge);
                    self.center(
                        x + 54,
                        272,
                        if lit { "ON" } else { "OFF" },
                        if lit { JADE } else { STEEL },
                    );
                }
                let x = 235 + 116 * i32::from(pair);
                for dx in [0, 116] {
                    self.fill(x + dx, 314, 6, 17, BRASS);
                }
                self.fill(x, 330, 122, 4, BRASS);
                self.center(x + 61, 350, "PAIR", BRASS);
                self.footer(&format!("{} - MOVE   {key} - FLIP", self.pair()), true);
            }
        }
    }

    fn order(&mut self, g: &Game, s: Station, r: Recipe) {
        let p = g.map_progress.workshop;
        let done = p.completed(Station::Press);
        if let Some(task) = p.task {
            self.bench_task(task, g.time);
            return;
        }
        let icon = if g.chapter == Chapter::Burrow && !p.stocked() {
            Icon::Kit
        } else {
            Icon::bench(g.chapter)
        };
        let stage = if done { "COMPLETE" } else { "WORK ORDER" };
        self.header(
            icon,
            &format!("{}   /   {stage}", r.room.to_ascii_uppercase()),
            r.title,
        );
        let stock = if p.stocked() { "SUPPLIED" } else { "MISSING" };
        self.caption(
            162,
            162,
            &format!("{}   /   {}", stock, r.stock),
            if p.stocked() { JADE } else { BRASS },
        );
        for (i, tool) in Station::ALL.into_iter().enumerate() {
            let name = format!("0{}  {}", i + 1, r.stations[i]);
            let y = 194 + 94 * i as i32;
            let selected = s == tool && !done;
            let complete = p.completed(tool);
            let edge = if selected {
                BRASS
            } else if complete {
                0x397d68
            } else {
                LINE
            };
            self.plate(
                160,
                y,
                373,
                84,
                edge,
                if selected { 0x382d24 } else { WELL },
            );
            self.station_detail(g.chapter, i, y);
            self.caption(
                264,
                y + 18,
                &name,
                if complete { JADE } else { edge.max(STEEL) },
            );
            self.caption(
                264,
                y + 49,
                r.steps[i],
                if selected { PAPER } else { STEEL },
            );
            if complete {
                self.caption(459, y + 18, "DONE", JADE);
            }
            if selected {
                if let Some(t) = p.fraction(g.time) {
                    self.meter(164, y + 74, 365, 6, t, BRASS);
                }
            }
        }
        self.plate(549, 194, 347, 178, LINE, WELL);
        self.center(723, 207, if done { "DELIVERED" } else { "RESULT" }, STEEL);
        let sprite = r.item.sprite();
        // The world sprites are bottom-aligned. Center only the visible rows in the result window.
        let visible = |row: &[u8]| row.chunks_exact(4).any(|p| p[3] > 160);
        let mut rows = sprite.pixels.chunks_exact(sprite.edge * 4);
        let first = rows.position(visible).unwrap_or(0);
        let last = rows.rposition(visible).map_or(first, |i| first + 1 + i);
        let size = (96 * sprite.edge / (last - first + 1)).min(224) as i32;
        let y = 279 + size / 2 - size * (first + last) as i32 / (2 * sprite.edge) as i32;
        self.sprite(723, y, size, sprite.pixels, sprite.edge);
        self.center(723, 340, r.benefit, JADE);
        let key = self.key(Action::Interact);
        let text = if done {
            format!("{key} - CLOSE")
        } else if p.working() {
            "WORK IN PROGRESS".into()
        } else if let Some(reason) = g.workshop_blocker(s) {
            if p.stocked() && p.completed(s) {
                format!("{} - SELECT {}", self.pair(), r.stations[1])
            } else if p.stocked() && s == Station::Press && !p.completed(Station::Vise) {
                format!("{} - SELECT {} FIRST", self.pair(), r.stations[0])
            } else {
                reason.to_owned()
            }
        } else {
            format!(
                "{} - SELECT    {key} - {}",
                self.pair(),
                if s == Station::Vise {
                    "START"
                } else {
                    r.stations[1]
                }
            )
        };
        self.footer(&text, !done);
    }

    fn hydraulics(&mut self, c: Circuit) {
        self.header(
            Icon::Valve,
            "PUMP HOUSE   /   METERING",
            "LEAVE 4 L IN THE MAIN TANK",
        );
        let (m, d) = c.preview();
        for (x, name, lit, cap, next) in
            [(165, "MAIN", c.main, 5, m), (449, "DRAIN", c.drain, 3, d)]
        {
            self.caption(x, 166, &format!("{name}  {lit}/{cap} L"), PAPER);
            self.plate(x, 194, 242, 104, LINE, WELL);
            for unit in 0..cap {
                let w = 230 / i32::from(cap);
                let px = x + 6 + w * i32::from(unit);
                let c = match (unit < lit, unit < next) {
                    (true, true) => 0x299eaa,
                    (false, true) => 0x285858,
                    (true, false) => 0xa4563e,
                    (false, false) => 0x243032,
                };
                self.fill(px, 202, w - 3, 88, c);
                if unit < next {
                    self.fill(px, 202, w - 3, 4, JADE);
                }
            }
            if cap == 5 {
                self.fill(x + 188, 188, 4, 116, BRASS);
            }
        }
        self.caption(716, 166, "AFTER MOVE", STEEL);
        self.caption(
            716,
            205,
            &format!("MAIN    {m} L"),
            if m == 4 { JADE } else { PAPER },
        );
        self.caption(716, 232, &format!("DRAIN   {d} L"), PAPER);
        self.caption(
            716,
            274,
            &format!("FILLS LEFT  {}", Circuit::FILLS - c.fills_used),
            BRASS,
        );
        for (i, name) in Circuit::LABELS.iter().enumerate() {
            let x = 164 + 147 * i as i32;
            let sel = i == c.valve;
            self.plate(
                x,
                322,
                140,
                46,
                if sel { BRASS } else { LINE },
                if sel { 0x452e1e } else { WELL },
            );
            self.center(x + 70, 337, name, if sel { BRASS } else { STEEL });
        }
        let cue = if c.valve == 4 && c.fills_used > 0 {
            "RESET TANKS"
        } else if c.valve == 0 && c.fills_used == Circuit::FILLS {
            "NO FILLS LEFT"
        } else if (m, d) == (c.main, c.drain) {
            "NO FLOW"
        } else if c.valve == 3 {
            "UNDO"
        } else {
            "OPERATE"
        };
        self.footer(
            &format!(
                "{} - VALVE    {} - {cue}",
                self.pair(),
                self.key(Action::Interact)
            ),
            true,
        );
    }

    fn scope(&mut self, g: &Game) {
        let t = g.map_progress.tuner;
        let phase = t.band == Band::Phase;
        self.header(
            Icon::Radio,
            "ECHO RELAY   /   TRANSMITTER",
            if phase {
                if t.first_return {
                    "03   CATCH THE LATE ECHO"
                } else {
                    "02   CATCH THE EARLY ECHO"
                }
            } else {
                "01   MATCH THE CARRIER"
            },
        );
        self.caption(168, 160, "REFERENCE", BRASS);
        self.caption(337, 160, "RECEIVER", JADE);
        self.caption(
            706,
            160,
            &format!("DIAL   {:03}", (t.dial * 100.0).round() as i32),
            PAPER,
        );
        self.plate(164, 189, 728, 113, LINE, WELL);
        for x in (167..888).step_by(36) {
            self.fill(x, 191, 1, 109, 0x253537);
        }
        for y in (209..290).step_by(18) {
            self.fill(166, y, 724, 1, 0x253537);
        }
        for x in 0..720 {
            for (value, ink) in [(t.target(), BRASS), (t.dial, JADE)] {
                let n = x as f32 * std::f32::consts::TAU / 720.;
                let wave = if phase {
                    n * 4. + value * std::f32::consts::TAU
                } else {
                    n * (2. + value * 4.)
                };
                let y = 245 + ((wave - g.time * 3.0).sin() * 39.) as i32;
                self.fill(168 + x, y - 1, 2, 3, ink);
            }
        }
        if phase && t.matched() {
            self.fill(169, 319, 718, 10, LINE);
            let (lo, hi) = t.window();
            self.fill(
                169 + (lo * 718.) as i32,
                319,
                ((hi - lo) * 718.) as i32,
                10,
                0x4ea986,
            );
            self.fill(168 + (t.beat() * 718.) as i32, 314, 5, 20, PAPER);
        } else {
            self.fill(169, 319, 718, 10, LINE);
            self.fill(
                169 + ((t.target() - t.tolerance()) * 718.) as i32,
                319,
                (1436. * t.tolerance()) as i32,
                10,
                0x4ea986,
            );
            self.fill(168 + (t.dial * 718.) as i32, 314, 5, 20, PAPER);
        }
        let msg = if t.ready() {
            "SIGNAL CLEAR"
        } else if !t.matched() {
            "OVERLAP THE TWO TRACES"
        } else if phase {
            "WAIT FOR THE GREEN BEAT"
        } else {
            "STEADY THE SIGNAL"
        };
        self.center(528, 352, msg, if t.ready() { JADE } else { PAPER });
        self.footer(
            &format!(
                "{} - TUNE    {} - LOCK",
                self.pair(),
                self.key(Action::Interact)
            ),
            true,
        );
    }

    fn bearings(&mut self, g: &Game, r: survey::Reading) {
        self.header(
            Icon::Compass,
            &format!("ELARA'S SURVEY   /   {} OF 3", r.index + 1),
            survey::NAMES[r.index],
        );
        self.plate(164, 163, 355, 209, LINE, WELL);
        for x in (179..516).step_by(24) {
            self.fill(x, 165, 1, 205, 0x243338);
        }
        for y in (178..370).step_by(24) {
            self.fill(166, y, 351, 1, 0x243338);
        }
        let source = survey::Reading::signal_origin();
        let markers = linear_campaign::markers();
        let plot = |x: f32, y: f32| (192 + (x * 1.36) as i32, 177 + (y * 1.36) as i32);
        for (i, &(x, y)) in markers.iter().enumerate().take(r.index + 1) {
            let current = i == r.index;
            let (x, y) = if current {
                (r.origin.x, r.origin.y)
            } else {
                (x as f32 + 0.5, y as f32 + 0.5)
            };
            let (a, b) = plot(x, y);
            let angle = if current {
                g.angle
            } else {
                (source.y - y).atan2(source.x - x)
            };
            let color = if current { BRASS } else { JADE };
            for step in 0..351 {
                let px = a + (angle.cos() * step as f32).round() as i32;
                let py = b + (angle.sin() * step as f32).round() as i32;
                if !(168..514).contains(&px) || !(167..367).contains(&py) {
                    break;
                }
                self.fill(px, py, 2, 2, color);
            }
            self.fill(a - 4, b - 4, 9, 9, color);
        }
        let aligned = r.aligned(g.angle);
        if r.index == 2 && aligned {
            let (x, y) = plot(source.x, source.y);
            self.plate(x - 6, y - 6, 13, 13, LILAC, INK);
        }
        let echo = r.echo(g.angle);
        self.caption(
            545,
            171,
            if echo.is_some() {
                "WALL REFLECTION"
            } else {
                "SIGNAL STRENGTH"
            },
            if echo.is_some() { BRASS } else { STEEL },
        );
        let strength = echo.unwrap_or((r.strength(g.angle) + 1.) * 0.5);
        for n in 0..24 {
            let h = 8 + n * 2;
            let lit = strength * 24. > n as f32 + 0.3;
            self.fill(
                545 + n * 14,
                264 - h,
                11,
                h,
                if !lit {
                    LINE
                } else if echo.is_some() {
                    BRASS
                } else if aligned {
                    JADE
                } else {
                    LILAC
                },
            );
        }
        let synced = aligned && r.sample >= 1.0;
        if r.index != 0 && synced {
            let (a, b) = r.window();
            self.caption(545, 286, "RETURN PULSE", STEEL);
            self.fill(545, 312, 333, 10, LINE);
            self.fill(
                545 + (a * 333.) as i32,
                312,
                ((b - a) * 333.) as i32,
                10,
                0x4ea986,
            );
            self.fill(543 + (r.pulse() * 333.) as i32, 307, 5, 20, PAPER);
        } else {
            self.caption(545, 286, "SAMPLE", STEEL);
            self.meter(545, 312, 333, 9, r.sample, JADE);
        }
        let hint = if echo.is_some() {
            "ECHO - KEEP TURNING"
        } else if !aligned {
            "TURN TO FIND THE PEAK"
        } else if !synced {
            "HOLD THE BEARING"
        } else if r.ready(g.angle) {
            "LOG NOW"
        } else {
            "WAIT FOR GREEN"
        };
        self.caption(545, 344, hint, if r.ready(g.angle) { JADE } else { PAPER });
        self.footer(
            &format!(
                "{} - SCAN    {} - LOG",
                self.pair(),
                self.key(Action::Interact)
            ),
            true,
        );
    }

    fn forge(&mut self, job: Job, now: f32) {
        self.header(
            Icon::Furnace,
            "MOLTING WORKS   /   FOUNDRY",
            "TEMPER THE VEST",
        );
        let sprite = PickupKind::Vest(50).sprite();
        self.plate(162, 163, 204, 205, LINE, WELL);
        self.sprite(264, 253, 154, sprite.pixels, sprite.edge);
        self.center(264, 335, "50 ARMOR", PAPER);
        let key = self.key(Action::Interact);
        let action = if let Some(t) = job.gauge(now) {
            let (a, b) = job.band();
            let cooling = matches!(job, Job::Cooling(_));
            let good = (a..=b).contains(&t);
            self.caption(
                394,
                174,
                if cooling {
                    "2/2   STOP IN THE GREEN BAND"
                } else {
                    "1/2   COOL IN THE GREEN BAND"
                },
                PAPER,
            );
            self.caption(394, 208, "BONUS   /   REPAIR PLATE", BRASS);
            for n in 0..40 {
                let fraction = (n as f32 + 0.5) / 40.;
                let color = if (a..=b).contains(&fraction) {
                    0x48a687
                } else if fraction < t {
                    if cooling {
                        0x4589c8
                    } else {
                        0xde6d38
                    }
                } else {
                    0x543a2d
                };
                self.fill(394 + n * 12, 259, 10, 37, color);
            }
            self.fill(393 + (t * 478.) as i32, 249, 5, 57, PAPER);
            self.caption(
                394,
                333,
                if good {
                    if cooling {
                        "CLOSE VALVE NOW"
                    } else {
                        "QUENCH NOW"
                    }
                } else if cooling {
                    if t > b {
                        "COOLING"
                    } else {
                        "TOO COLD"
                    }
                } else if t < a {
                    "HEATING"
                } else {
                    "TOO HOT"
                },
                if good { JADE } else { BRASS },
            );
            if cooling {
                format!("{key} - CLOSE VALVE")
            } else {
                format!("{key} - RELEASE COOLANT")
            }
        } else {
            let bonus = matches!(job, Job::OnRack { bonus: true, .. });
            self.caption(
                394,
                192,
                if bonus {
                    "PERFECT QUENCH"
                } else {
                    "VEST READY"
                },
                if bonus { JADE } else { PAPER },
            );
            self.caption(
                394,
                242,
                if bonus {
                    "REPAIR PLATE INCLUDED"
                } else {
                    "REHEAT FOR ANOTHER TRY"
                },
                BRASS,
            );
            self.caption(394, 293, "KEEPS HIGHER ARMOR IF EQUIPPED", STEEL);
            if bonus {
                format!("{key} - TAKE VEST AND PLATE")
            } else {
                format!(
                    "{key} - TAKE VEST    {} + {key} - REHEAT",
                    self.key(Action::Sprint)
                )
            }
        };
        self.footer(&action, false);
    }
}

pub(super) fn crossing(
    frame: &mut [u32],
    factor: usize,
    settings: &Settings,
    index: usize,
    opened: bool,
) {
    let mut p = Panel {
        frame,
        factor,
        settings,
    };
    let (heading, detail) = if index == 0 {
        ("NORTH WINCH", "LONGER ROUTE WITH COVER")
    } else {
        ("SOUTH WINCH", "SHORTER ROUTE IN THE OPEN")
    };
    p.plate(278, 313, 500, 130, BRONZE, INK);
    p.icon(Icon::Valve, 333, 368, 74);
    p.caption(388, 330, heading, BRASS);
    p.caption(388, 355, crate::spillway::CROSSINGS[index].name, PAPER);
    p.caption(388, 380, detail, STEEL);
    p.fill(280, 403, 496, 38, 0x223135);
    if opened {
        p.center(528, 415, "CROSSING RELEASED", JADE);
    } else {
        p.center(
            528,
            415,
            &format!("{} - LOWER CROSSING", p.key(Action::Interact)),
            BRASS,
        );
    }
}

pub(super) fn draw(
    frame: &mut [u32],
    factor: usize,
    g: &Game,
    settings: &Settings,
    at_forge: bool,
) -> bool {
    let p = &g.map_progress;
    let mut panel = Panel {
        frame,
        factor,
        settings,
    };
    if let Some((s, r)) = p.workshop.selected.zip(Recipe::for_chapter(g.chapter)) {
        panel.order(g, s, r);
    } else if p.pumps.active {
        panel.hydraulics(p.pumps);
    } else if p.tuner.active() {
        panel.scope(g);
    } else if let Some(r) = p.reading {
        panel.bearings(g, r);
    } else if at_forge
        && matches!(
            p.vest_job,
            Job::Heating(_) | Job::Cooling(_) | Job::OnRack { .. }
        )
    {
        panel.forge(p.vest_job, g.time);
    } else {
        return false;
    }
    true
}
