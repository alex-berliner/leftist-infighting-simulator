//! Persistent data in SRAM.
use agb::save::{SaveSlotManager, Slot};
use serde::{Deserialize, Serialize};

pub const SAVE_MAGIC: [u8; 32] = *b"leftist-infighting-sim-v4_______";

pub const MODE_RUN: usize = 0;
pub const MODE_ENDLESS: usize = 1;
pub const MODE_DAILY: usize = 2;

#[derive(Clone, Copy, Serialize, Deserialize, Default, PartialEq, Eq)]
pub struct ScoreEntry {
    pub score: u32,
    pub initials: [u8; 3],
    pub wave: u8,
    pub needle: u8,
}

#[derive(Clone, Copy, Serialize, Deserialize)]
pub struct Options {
    pub music: u8, // 0..=4
    pub sfx: u8,   // 0..=4
    pub shake: bool,
    pub flashes: bool,
}

impl Default for Options {
    fn default() -> Self {
        Options { music: 3, sfx: 4, shake: true, flashes: true }
    }
}

#[derive(Clone, Copy, Serialize, Deserialize, Default)]
pub struct Stats {
    pub runs: u32,
    pub kills: u32,
    pub stitches: u32,
    pub best_stitch: u32,
    pub knots: u32,
    pub waves: u32,
    pub frames: u32,
    pub best_combo: u32,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct SaveData {
    pub scores: [[ScoreEntry; 5]; 3],
    pub needles: u8,       // bitmask of unlocked needles (bit0 always)
    pub achievements: u16, // bitmask
    pub stats: Stats,
    pub options: Options,
    pub seen_howto: bool,
    pub cleared_run: bool,
    pub last_initials: [u8; 3],
    pub last_needle: u8,
    pub last_difficulty: u8,
    pub daily_code: [u8; 4],
    /// Best score per seed code (most recent codes kept).
    pub seed_bests: [([u8; 4], u32); 8],
    pub custom_name: [u8; 12],
    pub custom_style: u8,
    pub last_cell: u8,
    pub cells_played: u16,
}

impl Default for SaveData {
    fn default() -> Self {
        SaveData {
            scores: [[ScoreEntry::default(); 5]; 3],
            needles: 1,
            achievements: 0,
            stats: Stats::default(),
            options: Options::default(),
            seen_howto: false,
            cleared_run: false,
            last_initials: *b"AAA",
            last_needle: 0,
            last_difficulty: 1,
            daily_code: *b"BELL",
            seed_bests: [([0; 4], 0); 8],
            custom_name: *b"SPLITTERS   ",
            custom_style: 0,
            last_cell: 0,
            cells_played: 0,
        }
    }
}

pub struct SaveSys {
    mgr: Option<SaveSlotManager<()>>,
    pub data: SaveData,
}

impl SaveSys {
    pub fn new(mgr: Option<SaveSlotManager<()>>) -> Self {
        let mut s = SaveSys { mgr, data: SaveData::default() };
        if let Some(m) = &mut s.mgr {
            if let Slot::Valid(_) = m.slot(0) {
                if let Ok(d) = m.read::<SaveData>(0) {
                    s.data = d;
                }
            }
        }
        s
    }

    pub fn write(&mut self) {
        if let Some(m) = &mut self.mgr {
            let _ = m.write(0, &self.data, &());
        }
    }

    pub fn erase(&mut self) {
        self.data = SaveData::default();
        self.write();
    }

    /// Returns rank (0..5) if the score qualifies.
    pub fn qualifies(&self, mode: usize, score: u32) -> Option<usize> {
        if score == 0 {
            return None;
        }
        self.data.scores[mode].iter().position(|e| score > e.score)
    }

    pub fn insert_score(&mut self, mode: usize, rank: usize, e: ScoreEntry) {
        let list = &mut self.data.scores[mode];
        for i in (rank + 1..5).rev() {
            list[i] = list[i - 1];
        }
        list[rank] = e;
    }

    pub fn seed_best(&self, code: [u8; 4]) -> u32 {
        self.data.seed_bests.iter().find(|e| e.0 == code).map(|e| e.1).unwrap_or(0)
    }

    pub fn record_seed(&mut self, code: [u8; 4], score: u32) {
        if let Some(e) = self.data.seed_bests.iter_mut().find(|e| e.0 == code) {
            e.1 = e.1.max(score);
            return;
        }
        // replace the lowest entry
        let i = (0..8).min_by_key(|&i| self.data.seed_bests[i].1).unwrap_or(0);
        self.data.seed_bests[i] = (code, score);
    }

    pub fn has_ach(&self, a: usize) -> bool {
        self.data.achievements & (1 << a) != 0
    }
}

pub const ACHIEVEMENTS: [(&str, &str); 12] = [
    ("FIRST STITCH", "CLOSE YOUR FIRST LOOP"),
    ("COALITION", "STITCH 5 RIVALS AT ONCE"),
    ("POPULAR FRONT", "STITCH 8 RIVALS AT ONCE"),
    ("UNITED FRONT", "DEFEAT A RIVAL LEADER"),
    ("FLAWLESS", "BEAT A LEADER UNHARMED"),
    ("DEEP COVER", "REACH SECTOR 3"),
    ("ONE REBELLION", "CLEAR A FULL RUN"),
    ("FRAYED NERVES", "CLEAR A RUN ON FRAYED"),
    ("MASS MOVEMENT", "REACH A x9 COMBO"),
    ("PROPAGANDA HIT", "SCORE 100000 IN A GAME"),
    ("ENDLESS STRUGGLE", "REACH WAVE 25 IN ENDLESS"),
    ("BIG TENT", "PLAY AS ALL EIGHT CELLS"),
];

pub const ACH_FIRST: usize = 0;
pub const ACH_CRADLE: usize = 1;
pub const ACH_GRAND: usize = 2;
pub const ACH_KNOT: usize = 3;
pub const ACH_FLAWLESS: usize = 4;
pub const ACH_SECTOR3: usize = 5;
pub const ACH_CLEAR: usize = 6;
pub const ACH_FRAYED: usize = 7;
pub const ACH_COMBO: usize = 8;
pub const ACH_SCORE: usize = 9;
pub const ACH_ENDLESS: usize = 10;
pub const ACH_COLLECT: usize = 11;
