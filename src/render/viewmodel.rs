//! First-person layers use one coordinate space, including the flash and hand anchors.
use super::*;
use weapon_animation::ease;

struct Layer {
    bgra: &'static [u8],
    width: usize,
    height: usize,
}

impl Layer {
    const fn new(bgra: &'static [u8], width: usize, height: usize) -> Self {
        assert!(bgra.len() == width * height * 4);
        Self { bgra, width, height }
    }

    // Ignore transparent padding when anchoring the flash to a pose.
    const fn center_rim(&self) -> f32 {
        let mut row = 0;
        while row < self.height {
            let alpha = self.bgra[(row * self.width + self.width / 2) * 4 + 3];
            if alpha >= 225 {
                return (row as f32 + 0.5) / self.height as f32;
            }
            row += 1;
        }
        panic!("missing center of foreground sprite");
    }
}

const SPARK: Layer = Layer::new(include_bytes!("../../assets/resonator-spark.bgra"), 80, 80);
const FLARE: Layer = Layer::new(include_bytes!("../../assets/repeater-flash.bgra"), 48, 32);

// The prop and its paws share one frame. Slide it behind the HUD at native scale.
const HUD_OVERLAP: usize = 24;
const STRIDE_BOB: f32 = 3.5;
const KICK_STEPS: usize = 12;
const LIFT_STEPS: usize = 5;
const PULL_STEPS: usize = 8;
const BASE_POSES: usize = 1 + KICK_STEPS;
const RESONATOR: PoseAtlas = PoseAtlas::new(include_bytes!("../../assets/resonator-poses.bgra"), 256, 184, BASE_POSES);
const REPEATER: PoseAtlas = PoseAtlas::new(include_bytes!("../../assets/repeater-poses.bgra"), 304, 240, BASE_POSES);
const RIVETER: PoseAtlas =
    PoseAtlas::new(include_bytes!("../../assets/riveter-poses.bgra"), 256, 184, BASE_POSES + LIFT_STEPS + PULL_STEPS);

// Each atlas can extend upwards without moving the wrist at the HUD.
#[derive(Clone, Copy)]
struct PoseAtlas {
    bytes: &'static [u8],
    width: usize,
    height: usize,
}

impl PoseAtlas {
    const fn new(bytes: &'static [u8], width: usize, height: usize, count: usize) -> Self {
        let atlas = Self { bytes, width, height };
        assert!(height > HUD_OVERLAP && bytes.len() == count * atlas.frame_bytes());
        atlas
    }

    const fn frame_bytes(self) -> usize {
        self.width * self.height * 4
    }

    fn pose(self, index: usize) -> Layer {
        let size = self.frame_bytes();
        let at = index * size;
        Layer::new(&self.bytes[at..at + size], self.width, self.height)
    }
}

const fn rest_height(frame_height: usize) -> usize {
    frame_height - HUD_OVERLAP
}

fn sample(fraction: f32, steps: usize) -> usize {
    (fraction.clamp(0.0, 1.0) * steps as f32).round() as usize
}

fn riveter_layer(pose: &weapon_animation::RiveterPose) -> Layer {
    // The last lift frame doubles as the first frame of the slide.
    let stroke = sample(pose.lift, LIFT_STEPS) + sample(pose.pull, PULL_STEPS);
    let index = if stroke == 0 { sample(pose.kick, KICK_STEPS) } else { KICK_STEPS + stroke };
    RIVETER.pose(index)
}

struct View<'a> {
    frame: &'a mut [u32],
    factor: usize,
    center: f32,
    base: f32,
}

impl View<'_> {
    // All placement happens in game pixels before scaling to the destination.
    fn layer(&mut self, art: &Layer, center: f32, top: f32, width: f32, height: f32, glow: u32) {
        let scale = self.factor as f32;
        let stride = WIDTH * self.factor;
        let left = ((center - width * 0.5) * scale).round() as i32;
        let top = (top * scale).round() as i32;
        let w = (width * scale).round() as i32;
        let h = (height * scale).round() as i32;
        let start = left.max(0);
        let end = (left + w).min(stride as i32);
        if w <= 0 || h <= 0 || end <= start {
            return;
        }
        let du = ((art.width as i32) << 16) / w;
        for y in top.max(0)..(top + h).min(HUD * self.factor as i32) {
            let v = ((2 * (y - top) + 1) as usize * art.height / (2 * h) as usize) * art.width;
            let row = &mut self.frame[y as usize * stride..][start as usize..end as usize];
            let mut u = (start - left) * du + du / 2;
            for pixel in row {
                let i = (v + (u >> 16) as usize) * 4;
                u += du;
                let [b, g, r, a] = art.bgra[i..i + 4].try_into().unwrap();
                if a < 12 {
                    continue;
                }
                let color = rgb((u32::from(r) + glow).min(255), (u32::from(g) + glow / 2).min(255), u32::from(b));
                *pixel = if a >= 250 { color } else { sectors::surfaces::mix(*pixel, color, u32::from(a)) };
            }
        }
    }

    // Each pose has its own silhouette. The light follows the visible
    // center edge of that exact pose during recoil, swaying and tool changes.
    fn pose(&mut self, art: &Layer, flash: f32, spark: bool) -> (f32, f32) {
        let top = self.base - rest_height(art.height) as f32;
        let tip = top + art.height as f32 * art.center_rim();
        if flash > 0.0 {
            if spark {
                let size = 32.0 + 26.0 * flash;
                self.layer(&SPARK, self.center, tip - size * 0.67, size, size, 0);
            } else {
                let size = 25.0 + flash * 52.0;
                self.layer(&FLARE, self.center, tip - size * 0.39, size, size * 0.67, 0);
            }
        }
        let glow = if spark { 0 } else { (flash * 23.0) as u32 };
        self.layer(art, self.center, top, art.width as f32, art.height as f32, glow);
        (self.center, tip)
    }

    fn resonator(&mut self, g: &Game) -> (f32, f32) {
        let (kick, flash) = weapon_animation::pistol(g.actions.pulse);
        let art = RESONATOR.pose(sample(kick, KICK_STEPS));
        let intensity = if flash { 1.0 - (1.0 - g.actions.pulse / PULSE_TIME) / 0.24 } else { 0.0 };
        self.pose(&art, intensity, true)
    }

    fn riveter(&mut self, g: &Game) {
        let remaining = g.actions.rivet_reload - (RIVETER_COOLDOWN_TIME - RIVETER_RELOAD_TIME);
        let pose = weapon_animation::riveter_view(remaining);
        self.pose(&riveter_layer(&pose), pose.flash, false);
    }

    fn repeater(&mut self, g: &Game) {
        let time = combat::REPEATER_COOLDOWN - g.actions.repeat_cd;
        let kick = ease(time / 0.029) - ease((time - 0.029) / 0.105);
        let art = REPEATER.pose(sample(kick, KICK_STEPS));
        self.pose(&art, 1.0 - ease(time / 0.067), false);
    }
}

pub(crate) fn draw(frame: &mut [u32], g: &Game, factor: usize, phase: f32) {
    let lower =
        ease(if g.actions.swap > SWAP_IN { (SWAP_TIME - g.actions.swap) / SWAP_OUT } else { g.actions.swap / SWAP_IN });
    // Include the overlap so even the flash clears the HUD on an upward stride.
    let drop = if g.loadout.tool == Tool::Repeater { REPEATER.height as f32 } else { 205.0 };
    let mut view = View {
        frame,
        factor,
        center: WIDTH as f32 * 0.5 + g.motion.lean * 7.0 + phase.sin() * g.motion.gait * 5.0,
        base: HUD as f32 + drop * lower + (phase * 2.0).cos() * g.motion.gait * STRIDE_BOB,
    };
    match g.loadout.tool {
        Tool::Resonator => {
            view.resonator(g);
        }
        Tool::Riveter => view.riveter(g),
        Tool::Repeater => view.repeater(g),
        Tool::Tongue => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exported_poses_have_padding_and_one_continuous_wrist_at_the_hud() {
        let max_bob = STRIDE_BOB.ceil() as usize;
        for (name, atlas) in [("Resonator", RESONATOR), ("Riveter", RIVETER), ("Repeater", REPEATER)] {
            let rest = rest_height(atlas.height);
            assert!(rest + max_bob <= atlas.height);
            // Check the last visible row at every possible stride offset.
            let hud_rows = (rest - max_bob - 1)..(rest + max_bob);
            for (i, pose) in atlas.bytes.chunks_exact(atlas.frame_bytes()).enumerate() {
                let rows = pose.chunks_exact(atlas.width * 4);
                for (y, row) in rows.enumerate() {
                    let opaque = |p: &[u8]| p[3] >= 12;
                    let first = row.chunks_exact(4).position(opaque);
                    let last = row.chunks_exact(4).rposition(opaque);
                    if let (Some(a), Some(b)) = (first, last) {
                        assert!(a > 0 && b < atlas.width - 1 && y > 0, "{name} pose {i} cropped at row {y}");
                        if !hud_rows.contains(&y) {
                            continue;
                        }
                        assert!(
                            row[a * 4..(b + 1) * 4].chunks_exact(4).all(opaque),
                            "{name} pose {i} loose edge at row {y}"
                        );
                        let offset = a + b + 1;
                        if name == "Resonator" {
                            assert!(offset > atlas.width, "{name} pose {i} wrist on wrong side");
                        } else {
                            assert!(offset < atlas.width, "{name} pose {i} wrist on wrong side");
                        }
                    } else {
                        assert!(!hud_rows.contains(&y), "{name} pose {i} empty above the HUD");
                    }
                }
            }
        }
    }

    #[test]
    fn support_paws_stay_visible_below_the_housings() {
        // A visible paw has a warm outer edge to the left of the casting.
        // Ignore small asymmetries in the sights and highlights on the metal.
        for (name, atlas) in [("Riveter", RIVETER), ("Repeater", REPEATER)] {
            let rest = rest_height(atlas.height);
            for (i, pose) in atlas.bytes.chunks_exact(atlas.frame_bytes()).enumerate() {
                let top = pose
                    .chunks_exact(atlas.width * 4)
                    .take(rest)
                    .position(|row| {
                        let transparent = |p: &&[u8]| p[3] < 128;
                        let pixels = row.chunks_exact(4);
                        let left = pixels.clone().take_while(transparent).count();
                        let right = pixels.rev().take_while(transparent).count();
                        right >= left + 4
                            && row[4 * left..4 * right]
                                .chunks_exact(4)
                                .any(|p| p[3] >= 160 && p[2] > 130 && p[2].saturating_sub(p[1]) >= 47)
                    })
                    .unwrap_or(rest);
                let visible = rest - top;
                // A low wrist leaves the upper half unobscured, even at peak recoil.
                let rim = (atlas.pose(i).center_rim() * atlas.height as f32) as usize;
                assert!((18..=(rest - rim) / 2).contains(&visible), "{name} pose {i}: {visible} support rows");
            }
        }
    }

    #[test]
    fn riveter_atlas_keeps_the_housing_still_while_the_paw_slides() {
        use weapon_animation::RiveterPose;
        let raised = RiveterPose { lift: 1.0, ..Default::default() };
        let start = riveter_layer(&raised);
        let mut edges = Vec::new();
        for step in 0..=PULL_STEPS {
            let art = riveter_layer(&RiveterPose { pull: step as f32 / PULL_STEPS as f32, ..raised });
            assert_eq!(art.center_rim(), start.center_rim());
            // The centre of the casting must remain registered while the layer
            // behind it moves. Allow tiny differences from alpha resampling.
            let rest = rest_height(RIVETER.height);
            for y in 80..rest {
                let offset = (y * art.width + art.width / 2 - 16) * 4;
                let strip = offset..offset + 32 * 4;
                assert!(
                    art.bgra[strip.clone()].iter().zip(&start.bgra[strip]).all(|(a, b)| a.abs_diff(*b) <= 3),
                    "housing moved at step {step}, row {y}"
                );
            }
            let bottom = &art.bgra[(rest - 1) * art.width * 4..rest * art.width * 4];
            let edge = bottom.chunks_exact(4).position(|p| p[3] >= 128).unwrap();
            assert!(edge > 0 && edge < art.width / 4, "slide step {step}");
            edges.push(edge);
        }
        assert!(edges.windows(2).all(|p| p[0] < p[1] && p[1] - p[0] <= 4), "slide: {edges:?}");
        assert!(edges[PULL_STEPS] >= edges[0] + 12, "short slide: {edges:?}");
    }

    #[test]
    fn repeater_vents_stay_distinct_through_recoil() {
        for i in 0..BASE_POSES {
            let art = REPEATER.pose(i);
            let rim = (art.center_rim() * art.height as f32) as usize;
            let mid = art.width / 2;
            // Read only the flat top between the two bands. The dark bevels
            // lie outside it and the visible surface widens towards the HUD.
            let dark = |x: usize, y: usize| {
                let p = (y * art.width + x) * 4;
                art.bgra[p + 3] >= 225 && art.bgra[p + 1] < 32
            };
            let rows: Vec<_> = (rim + 23..rim + 78).collect();
            let slots = rows.split(|&y| !dark(mid, y)).filter(|s| !s.is_empty());
            assert_eq!(slots.clone().count(), 5, "Repeater rows in pose {i}");
            for (index, slot) in slots.enumerate() {
                let y = slot[slot.len() / 2];
                let half = 35 + index * 6;
                let row: Vec<_> = (mid - half..mid + half).map(|x| dark(x, y)).collect();
                let widths: Vec<_> = row.split(|&v| !v).filter(|s| !s.is_empty()).map(|s| s.len()).collect();
                assert_eq!(widths.len(), 3, "merged slots in pose {i}, row {y}");
                assert!(
                    widths.iter().all(|&w| w >= 12 && w > 2 * slot.len()),
                    "lost horizontal shape in pose {i}, row {y}: {widths:?}"
                );
            }
        }
    }

    #[test]
    fn repeater_keeps_the_low_wide_silhouette_during_recoil() {
        let rest = rest_height(REPEATER.height);
        let mut last_height = 0;
        for i in 0..BASE_POSES {
            let art = REPEATER.pose(i);
            let rim = (art.center_rim() * art.height as f32) as usize;
            let height = rest - rim;
            if i == 0 {
                assert_eq!(height, 141);
            } else {
                assert!((last_height..=last_height + 1).contains(&height), "jump in pose {i}");
            }
            last_height = height;
            for (y, expected) in [(rim + 25, 82..=99), (rim + 75, 156..=183), (rest - 1, 260..=280)] {
                let row = &art.bgra[y * art.width * 4..(y + 1) * art.width * 4];
                let width = row.chunks_exact(4).filter(|p| p[3] >= 128).count();
                assert!(expected.contains(&width), "Repeater pose {i}, width {width} at {y}");
            }
            // Both bronze peaks frame a dark gap on the near band, below the vents.
            let bronze = |x: usize, y: usize| {
                let p = &art.bgra[(y * art.width + x) * 4..];
                p[3] >= 225 && p[2].saturating_sub(p[0]) > 45
            };
            let mid = art.width / 2;
            assert!(
                (rest - 34..rest - 22).any(|y| bronze(mid - 22, y) && !bronze(mid, y) && bronze(mid + 22, y)),
                "missing rear notch in pose {i}"
            );
        }
        assert_eq!(last_height, 148);
    }

    #[test]
    fn swap_hides_the_entire_pose_and_flash_even_during_stride() {
        let mut g = Game::new();
        g.motion.gait = 1.0;
        g.actions.swap = SWAP_IN;
        let mut frame = vec![0xff00_0000; WIDTH * HEIGHT];
        for tool in [Tool::Resonator, Tool::Riveter, Tool::Repeater] {
            g.loadout.tool = tool;
            for time in [0.0, 0.015, 0.029, 0.06, 0.12] {
                g.actions.repeat_cd = (combat::REPEATER_COOLDOWN - time).max(0.0);
                g.actions.pulse = (PULSE_TIME - time).max(0.0);
                g.actions.rivet_reload = (RIVETER_COOLDOWN_TIME - time).max(0.0);
                draw(&mut frame, &g, 1, std::f32::consts::FRAC_PI_2);
                assert!(frame.iter().all(|&pixel| pixel == 0xff00_0000), "{} at {time}", tool.definition().name);
            }
        }
    }

    #[test]
    fn repeater_side_window_shows_eight_separate_cells() {
        let profile = include_bytes!("../../assets/repeater-profile.bgra");
        // Count pale strips between dark dividers in the exported pickup.
        for y in 290..301 {
            let row = &profile[(y * 384 + 192) * 4..(y * 384 + 272) * 4];
            let light: Vec<_> = row.chunks_exact(4).map(|p| p[1]).collect();
            let cells = light.split(|&v| v < 90).filter(|strip| strip.iter().filter(|&&v| v > 180).count() >= 3);
            assert_eq!(cells.count(), 8, "obscured cells at row {y}");
        }
    }

    #[test]
    fn support_paws_stay_below_the_top_plane_and_attached_during_stride() {
        // Black is valid art in the vent openings. The renderer writes RGB24,
        // so the high byte marks pixels it has not touched.
        const EMPTY: u32 = 0xff00_0000;
        let mut frame = vec![EMPTY; WIDTH * HEIGHT];
        let mut g = Game::new();
        g.motion.gait = 1.0;
        for tool in [Tool::Riveter, Tool::Repeater] {
            g.loadout.tool = tool;
            // Use each model's silhouette to stay below its crest and above the paw.
            let atlas = if tool == Tool::Riveter { RIVETER } else { REPEATER };
            let rim = atlas.pose(0).center_rim() * atlas.height as f32;
            let shell_height = (rest_height(atlas.height) - rim as usize) * 4 / 5;
            for tick in 0..=63 {
                let time = tick as f32 * simulation::STEP;
                g.actions.rivet_reload = (RIVETER_COOLDOWN_TIME - time).max(0.0);
                g.actions.repeat_cd = (combat::REPEATER_COOLDOWN - time).max(0.0);
                for step in 0..4 {
                    let phase = step as f32 * std::f32::consts::FRAC_PI_2;
                    let center = WIDTH as i32 / 2 + (phase.sin() * 5.0).round() as i32;
                    frame.fill(EMPTY);
                    draw(&mut frame, &g, 1, phase);
                    for dy in [shell_height, 1] {
                        let start = (HUD as usize - dy) * WIDTH;
                        let row = &frame[start..start + WIDTH];
                        let first = row.iter().position(|&p| p != EMPTY).unwrap();
                        let last = row.iter().rposition(|&p| p != EMPTY).unwrap();
                        let extra = 2 * center - (first + last + 1) as i32;
                        let expected = if dy == 1 { 3..=85 } else { -3..=3 };
                        assert!(
                            expected.contains(&extra),
                            "{} tick {tick}, step {step}, row {dy}, offset {extra}",
                            tool.definition().name
                        );
                        assert!(
                            !row[first..=last].contains(&EMPTY),
                            "{} gap at tick {tick}, phase {step}, row {dy}",
                            tool.definition().name
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn resonator_claws_follow_the_wood_through_recoil() {
        let mut tops = Vec::new();
        for i in 0..BASE_POSES {
            let art = RESONATOR.pose(i);
            // Track the ivory on the outside of the grip, away from the
            // warm highlights on the broad pad of the thumb.
            let mut bands = Vec::new();
            let mut previous = false;
            let rim = (art.center_rim() * art.height as f32) as usize;
            for y in rim + 43..rim + 74 {
                let tip = (art.width / 2 - 18..=art.width / 2 - 11).find(|&x| {
                    let p = &art.bgra[(y * art.width + x) * 4..];
                    p[3] > 160 && p[2] > 165 && p[1] > 148 && p[0] > 105
                });
                if let Some(x) = tip {
                    if !previous {
                        bands.push((x, y));
                    }
                }
                previous = tip.is_some();
            }
            let &[(ax, upper), (bx, lower)] = bands.as_slice() else {
                panic!("Resonator pose {i}: claw tips {bands:?}");
            };
            assert!(
                (61..=65).contains(&(upper - rim)) && (5..=8).contains(&(lower - upper)),
                "claw spacing in pose {i}: {bands:?}"
            );
            assert!(ax.abs_diff(bx) <= 1, "misaligned claws in pose {i}: {bands:?}");
            // The rounded pad covers the upper wood without a third protruding tip.
            let left_edge = |y: usize| {
                let row = &art.bgra[y * art.width * 4..(y + 1) * art.width * 4];
                row.chunks_exact(4).position(|p| p[3] >= 160).unwrap()
            };
            let edge = (upper - 9..upper - 4).map(left_edge).min().unwrap();
            assert!(edge <= ax && edge + 4 >= ax && left_edge(upper - 3) > edge, "pad outline in pose {i}");
            tops.push(upper);
        }
        assert!(tops.windows(2).all(|p| p[0].abs_diff(p[1]) <= 1));
        assert!(tops[0] >= tops[KICK_STEPS] + 10, "stationary paw: {tops:?}");
    }

    #[test]
    fn resonator_collar_lens_and_flash_stay_on_the_same_axis() {
        for factor in [1, 2] {
            for kick in [0.0, 0.35, 0.94] {
                let mut g = Game::new();
                let mut frame = vec![0; WIDTH * HEIGHT * factor * factor];
                let mut view = View { frame: &mut frame, factor, center: WIDTH as f32 / 2.0, base: HUD as f32 };
                g.actions.pulse = PULSE_TIME * kick;
                let (x, y) = view.resonator(&g);
                // The anchor is at the pixel centre. Rounding would skip the first row at 1x.
                let pixel = |dy: f32| {
                    let row = ((y + dy) * factor as f32).floor() as usize;
                    frame[(row * WIDTH + x as usize) * factor]
                };
                assert_eq!(x, (WIDTH / 2) as f32);
                // The worn iron rim is only one or two source rows high.
                assert!(
                    (0..=2).any(|i| {
                        let c = pixel(i as f32);
                        (c >> 16) > 110 && (c >> 16) > (c & 255)
                    }),
                    "missing iron rim, {factor}x, {kick}"
                );
                // Keep the end of the wooden grip above the HUD at rest.
                let height = (HUD as f32 - y).round() as usize;
                if kick == 0.0 {
                    assert!((82..=90).contains(&height), "idle height {height}, {factor}x");
                }
                // The light collar and the smoked lens are cool against warm metal.
                // Measure them independently so the steel roof never counts as glass.
                for (name, band, position, size, min_blue) in
                    [("collar", 6..14, 8..=11, 1..=3, 115), ("lens", 25..40, 28..=31, 5..=8, 41)]
                {
                    let rows: Vec<_> = band
                        .filter(|&dy| {
                            let c = pixel(dy as f32);
                            let red = c >> 16;
                            let green = (c >> 8) & 255;
                            let blue = c & 255;
                            blue >= min_blue && blue >= red + 8 && green > red && blue >= green
                        })
                        .collect();
                    assert!(size.contains(&rows.len()), "{name} size, {factor}x, {kick}: {rows:?}");
                    assert!(position.contains(&rows[0]), "{name} position, {factor}x, {kick}: {rows:?}");
                    assert!(rows.windows(2).all(|p| p[1] == p[0] + 1), "broken {name}, {factor}x, {kick}");
                }
                if kick > 0.9 {
                    assert!(pixel(-3.0) & 255 > 185);
                }
            }
        }
    }
}
