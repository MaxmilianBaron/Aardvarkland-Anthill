//! Campaign order, persistent IDs and mission budgets. Routes never cross episode boundaries.
use super::{music, Activation, Mission, Tool};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Chapter {
    Burrow,
    Foundry,
    Roots,
    Survey,
    Relay,
    Vault,
    Spillway,
}

pub(crate) struct MissionSpec {
    pub chapter: Chapter,
    pub save_id: &'static str,
    pub title: &'static str,
    pub score: music::Track,
    pub masonry: usize,
    pub unlock: Option<Tool>,
    pub par: u32,
    pub minimum_cells: u16,
    pub practice_kit: Option<(u16, u8)>,
    pub enemies: usize,
    pub waves: usize,
    pub boss: bool,
    pub requires: Activation,
    pub required_label: &'static str,
    pub status: &'static str,
    pub results: &'static str,
}

pub(crate) struct Episode {
    pub title: &'static str,
    pub missions: &'static [MissionSpec],
    pub build: fn(Chapter) -> Mission,
}

impl Episode {
    pub fn chapters(&self) -> impl ExactSizeIterator<Item = Chapter> + '_ {
        self.missions.iter().map(|m| m.chapter)
    }
    pub fn start(&self) -> Chapter {
        self.missions[0].chapter
    }
    pub fn next(&self, current: Chapter) -> Option<Chapter> {
        let index = self.missions.iter().position(|m| m.chapter == current)?;
        self.missions.get(index + 1).map(|m| m.chapter)
    }
}

pub(crate) const EPISODES: &[Episode] =
    &[Episode { title: "Ancient Burrow", missions: ANCIENT_BURROW, build: super::build }];

const ANCIENT_BURROW: &[MissionSpec] = &[
    MissionSpec {
        chapter: Chapter::Burrow,
        masonry: 0,
        unlock: Some(Tool::Riveter),
        save_id: "burrow",
        title: "THE AMBER RUN",
        score: music::Track::Burrow,
        par: 125,
        minimum_cells: 0,
        practice_kit: None,
        enemies: 24,
        waves: 0,
        boss: false,
        requires: Activation::Objective,
        required_label: "AMBER CORE REQUIRED",
        status: "AMBER CORE",
        results: "DESCENT OPEN",
    },
    MissionSpec {
        chapter: Chapter::Foundry,
        masonry: 1,
        unlock: None,
        save_id: "foundry",
        title: "THE MOLTING WORKS",
        score: music::Track::Foundry,
        par: 210,
        minimum_cells: 9,
        practice_kit: Some((18, 0)),
        enemies: 73,
        waves: 1,
        boss: false,
        requires: Activation::Always,
        required_label: "",
        status: "SHAFT GATE",
        results: "SHAFT REACHED",
    },
    MissionSpec {
        chapter: Chapter::Roots,
        masonry: 2,
        unlock: Some(Tool::Repeater),
        save_id: "roots",
        title: "WHISPERING ROOTS",
        score: music::Track::Roots,
        par: 165,
        minimum_cells: 0,
        practice_kit: Some((18, 8)),
        enemies: 113,
        waves: 1,
        boss: false,
        requires: Activation::Objective,
        required_label: "ROOT SEED REQUIRED",
        status: "ROOT SEAL",
        results: "ROOT SEAL OPEN",
    },
    MissionSpec {
        chapter: Chapter::Survey,
        masonry: 6,
        unlock: None,
        save_id: "elaras-survey",
        title: "ELARA'S LOST SURVEY",
        score: music::Track::Survey,
        par: 240,
        minimum_cells: 0,
        practice_kit: Some((26, 8)),
        enemies: 107,
        waves: 1,
        boss: false,
        requires: Activation::Objective,
        required_label: "ELARA'S NOTEBOOK REQUIRED",
        status: "RETURN PATH",
        results: "SURVEY RECOVERED",
    },
    MissionSpec {
        chapter: Chapter::Relay,
        masonry: 3,
        unlock: None,
        save_id: "relay",
        title: "THE ECHO RELAY",
        score: music::Track::Relay,
        par: 150,
        minimum_cells: 0,
        practice_kit: Some((30, 8)),
        enemies: 88,
        waves: 1,
        boss: true,
        requires: Activation::Objective,
        required_label: "RELAY LEDGER REQUIRED",
        status: "RELAY LIFT",
        results: "SIGNAL RESTORED",
    },
    MissionSpec {
        chapter: Chapter::Vault,
        masonry: 4,
        unlock: None,
        save_id: "signal-vault",
        title: "THE SIGNAL VAULT",
        score: music::Track::Vault,
        par: 270,
        minimum_cells: 0,
        practice_kit: Some((24, 12)),
        enemies: 155,
        waves: 3,
        boss: false,
        requires: Activation::Objective,
        required_label: "CONTROL CORE REQUIRED",
        status: "FLOOD LOCK",
        results: "TUNNELS SECURED",
    },
    MissionSpec {
        chapter: Chapter::Spillway,
        masonry: 5,
        unlock: None,
        save_id: "last-spillway",
        title: "THE LAST SPILLWAY",
        score: music::Track::Spillway,
        par: 330,
        minimum_cells: 0,
        practice_kit: Some((30, 18)),
        enemies: 174,
        waves: 3,
        boss: true,
        requires: Activation::LockkeeperDown,
        required_label: "DEFEAT THE FLOOD REGENT",
        status: "SPILLWAY",
        results: "LIBERTARIA SAFE",
    },
];

impl Chapter {
    pub const COUNT: usize = {
        let mut count = 0;
        let mut i = 0;
        while i < EPISODES.len() {
            count += EPISODES[i].missions.len();
            i += 1;
        }
        count
    };
    pub fn all() -> impl Iterator<Item = Chapter> {
        EPISODES.iter().flat_map(Episode::chapters)
    }

    // Dense indices are for caches only. Saves always use the stable string identifier.
    const LOOKUP: [(&'static Episode, &'static MissionSpec); Self::COUNT] = {
        let mut table = [(&EPISODES[0], &EPISODES[0].missions[0]); Self::COUNT];
        let mut seen = [false; Self::COUNT];
        let mut i = 0;
        while i < EPISODES.len() {
            let episode = &EPISODES[i];
            assert!(!episode.missions.is_empty());
            let mut j = 0;
            while j < episode.missions.len() {
                let spec = &episode.missions[j];
                let index = spec.chapter.index();
                assert!(!seen[index], "duplicate campaign map");
                seen[index] = true;
                table[index] = (episode, spec);
                j += 1;
            }
            i += 1;
        }
        table
    };

    pub const fn index(self) -> usize {
        self as usize
    }
    pub const fn episode(self) -> &'static Episode {
        Self::LOOKUP[self.index()].0
    }
    pub const fn spec(self) -> &'static MissionSpec {
        Self::LOOKUP[self.index()].1
    }
    pub fn same_episode(self, other: Self) -> bool {
        self.episode().start() == other.episode().start()
    }
    pub fn next(self) -> Option<Self> {
        self.episode().next(self)
    }
    pub fn title(self) -> &'static str {
        self.spec().title
    }
    pub fn score(self) -> music::Track {
        self.spec().score
    }
    pub fn par(self) -> u32 {
        self.spec().par
    }
    pub fn save_id(self) -> &'static str {
        self.spec().save_id
    }
    pub fn from_save_id(id: &str) -> Option<Self> {
        EPISODES.iter().flat_map(|e| e.missions).find(|m| m.save_id == id).map(|m| m.chapter)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stable_ids_and_indices_are_unique_across_all_episodes() {
        let mut ids = std::collections::HashSet::new();
        for chapter in Chapter::all() {
            assert_eq!(chapter.spec().chapter, chapter);
            assert!(chapter.spec().masonry < 7);
            let id = chapter.save_id();
            assert!(ids.insert(id) && !id.is_empty() && !id.contains(char::is_whitespace));
            assert_eq!(Chapter::from_save_id(id), Some(chapter));
            let spec = chapter.spec();
            assert_eq!(chapter.foes(), spec.enemies);
            assert_eq!(chapter.definition().waves.len(), spec.waves);
        }
        assert_eq!(ids.len(), Chapter::COUNT);
    }
    #[test]
    fn an_episode_ends_at_its_own_finale() {
        for e in EPISODES {
            let mut cursor = Some(e.start());
            for chapter in e.chapters() {
                assert_eq!(cursor, Some(chapter));
                cursor = chapter.next();
            }
            assert_eq!(cursor, None);
        }
        let short = Episode { title: "Test", missions: &ANCIENT_BURROW[..2], build: super::super::build };
        assert_eq!(short.next(Chapter::Foundry), None);
        assert_eq!(short.next(Chapter::Roots), None);
        assert_eq!(Chapter::Roots.next(), Some(Chapter::Survey));
        assert_eq!(Chapter::Survey.next(), Some(Chapter::Relay));
    }
}
