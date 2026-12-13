use super::Chapter;

#[derive(Clone, Copy, Debug)]
pub(crate) enum Task {
    Stamp {
        pairs: u8,
        since: f32,
        retry_at: f32,
    },
    Wind {
        contacts: u8,
        pair: u8,
    },
}

impl Task {
    pub fn start(chapter: Chapter, now: f32) -> Option<Self> {
        match chapter {
            Chapter::Burrow => Some(Self::Stamp {
                pairs: 0,
                since: now,
                retry_at: now,
            }),
            Chapter::Roots => Some(Self::Wind {
                contacts: 0b010010,
                pair: 0,
            }),
            _ => None,
        }
    }

    pub fn move_pair(&mut self, step: i32) {
        if let Self::Wind { pair, .. } = self {
            *pair = (i32::from(*pair) + step).rem_euclid(5) as u8;
        }
    }

    // The marker bounces. Missing a stroke never costs a blank or a previous hit.
    pub fn gauge(self, now: f32) -> Option<(f32, f32, f32)> {
        let Self::Stamp { pairs, since, .. } = self else {
            return None;
        };
        let &(target, radius) = [(0.36, 0.15), (0.69, 0.13), (0.49, 0.105)].get(pairs as usize)?;
        let phase = (now - since).max(0.0) / 3.2;
        Some((1.0 - (phase.fract() * 2.0 - 1.0).abs(), target, radius))
    }

    pub fn confirm(&mut self, now: f32) -> bool {
        let gauge = self.gauge(now);
        match self {
            Self::Stamp {
                pairs,
                since,
                retry_at,
            } => {
                if now < *retry_at {
                    return false;
                }
                let Some((x, target, radius)) = gauge else {
                    return false;
                };
                if (x - target).abs() > radius {
                    *retry_at = now + 0.36;
                    return false;
                }
                *pairs += 1;
                *since = now;
                *pairs == 3
            }
            Self::Wind { contacts, pair } => {
                *contacts ^= 3 << *pair;
                *contacts == 0b111111
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn missed_stamp_retains_the_strip_and_cannot_be_spammed() {
        let mut t = Task::start(Chapter::Burrow, 0.0).unwrap();
        assert!(!t.confirm(0.30));
        assert!(!t.confirm(0.57));
        assert!(matches!(t, Task::Stamp { pairs: 0, .. }));
        assert!(!t.confirm(0.69));
        assert!(!t.confirm(0.70));
        assert!(matches!(t, Task::Stamp { pairs: 1, .. }));
        assert!(!t.confirm(1.80));
        assert!(t.confirm(2.58));
    }
    #[test]
    fn every_reachable_polarity_can_be_reversed() {
        for mask in 0..32 {
            let mut t = Task::start(Chapter::Roots, 0.0).unwrap();
            for _ in 0..2 {
                for i in 0..5 {
                    if mask & (1 << i) != 0 {
                        t.confirm(0.0);
                    }
                    t.move_pair(1);
                }
            }
            assert!(matches!(
                t,
                Task::Wind {
                    contacts: 0b010010,
                    pair: 0
                }
            ));
            for switch in [0, 1, 3, 4] {
                if let Task::Wind { pair, .. } = &mut t {
                    *pair = switch;
                }
                assert_eq!(t.confirm(0.0), switch == 4);
            }
        }
    }
}
