//! Static game data: upgrades, enemies, needles, sectors.

pub struct UpgradeDef {
    pub name: &'static str,
    pub l1: &'static str,
    pub l2: &'static str,
    pub max: u8,
    pub icon: usize,
}

pub const U_SPOOL: usize = 0;
pub const U_REACH: usize = 1;
pub const U_QUICK: usize = 2;
pub const U_HOT: usize = 3;
pub const U_FIELD: usize = 4;
pub const U_PULSE: usize = 5;
pub const U_MAGNET: usize = 6;
pub const U_RICOCHET: usize = 7;
pub const U_KEEN: usize = 8;
pub const U_GRAND: usize = 9;
pub const U_FADE: usize = 10;
pub const U_HEART: usize = 11;
pub const U_CHAIN: usize = 12;
pub const U_GLOW: usize = 13;
pub const U_STEADY: usize = 14;
pub const U_FLEET: usize = 15;
pub const U_SHATTER: usize = 16;
pub const U_BOUNTY: usize = 17;
pub const U_MEND: usize = 18;
pub const NUM_UPGRADES: usize = 19;

pub const UPGRADES: [UpgradeDef; NUM_UPGRADES] = [
    UpgradeDef { name: "LONG SPOOL", l1: "+1 THREAD SEGMENT.", l2: "BIGGER LOOPS.", max: 3, icon: 0 },
    UpgradeDef { name: "FAR REACH", l1: "DASHES TRAVEL 20%", l2: "FARTHER.", max: 3, icon: 1 },
    UpgradeDef { name: "QUICKSILVER", l1: "DASH RECOVERS", l2: "MUCH FASTER.", max: 3, icon: 2 },
    UpgradeDef { name: "HOT THREAD", l1: "THREAD BURNS FOES", l2: "TWICE AS FAST.", max: 2, icon: 3 },
    UpgradeDef { name: "STATIC FIELD", l1: "STITCHES LEAVE A", l2: "DAMAGING FIELD.", max: 2, icon: 4 },
    UpgradeDef { name: "SPARE PULSE", l1: "+1 PULSE CHARGE", l2: "AND REFILL PULSES.", max: 2, icon: 5 },
    UpgradeDef { name: "LODESTAR", l1: "PICKUPS ARE DRAWN", l2: "TOWARD YOU.", max: 1, icon: 6 },
    UpgradeDef { name: "RICOCHET", l1: "DASHES BOUNCE OFF", l2: "THE ARENA WALLS.", max: 1, icon: 7 },
    UpgradeDef { name: "KEEN POINT", l1: "+1 DASH DAMAGE.", l2: "PIERCE ARMOUR.", max: 2, icon: 8 },
    UpgradeDef { name: "GRAND STITCH", l1: "+2 DAMAGE TO ALL", l2: "STITCHED FOES.", max: 2, icon: 9 },
    UpgradeDef { name: "SLOW FADE", l1: "THREAD LASTS ONE", l2: "SECOND LONGER.", max: 3, icon: 10 },
    UpgradeDef { name: "STARHEART", l1: "+1 MAX HEART AND", l2: "HEAL FULLY.", max: 2, icon: 11 },
    UpgradeDef { name: "CHAIN LINK", l1: "STITCHING RESETS", l2: "YOUR DASH.", max: 1, icon: 12 },
    UpgradeDef { name: "AFTERGLOW", l1: "LONGER SAFETY", l2: "AFTER A HIT.", max: 2, icon: 13 },
    UpgradeDef { name: "STEADY HAND", l1: "COMBO DECAYS", l2: "MORE SLOWLY.", max: 2, icon: 14 },
    UpgradeDef { name: "FLEET", l1: "MOVE 15% FASTER.", l2: "", max: 2, icon: 15 },
    UpgradeDef { name: "SHATTER", l1: "STITCH KILLS HURT", l2: "NEARBY FOES.", max: 1, icon: 16 },
    UpgradeDef { name: "BOUNTY", l1: "+25% SCORE FROM", l2: "EVERYTHING.", max: 2, icon: 17 },
    UpgradeDef { name: "MEND", l1: "RESTORE TWO", l2: "HEARTS.", max: 99, icon: 11 },
];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Drifter,
    Bulwark,
    Spitter,
    Splitter,
    Mini,
    Cutter,
    Weaver,
}

pub struct EnemyDef {
    pub hp: i16,
    pub radius: i32,
    pub score: u32,
    pub cost: i32,
    /// Introduced on this wave number (1-based).
    pub intro: u32,
    pub name: &'static str,
}

pub const fn edef(k: Kind) -> &'static EnemyDef {
    match k {
        Kind::Drifter => &EnemyDef { hp: 1, radius: 6, score: 50, cost: 1, intro: 1, name: "DRIFTER" },
        Kind::Bulwark => &EnemyDef { hp: 3, radius: 7, score: 150, cost: 3, intro: 2, name: "BULWARK" },
        Kind::Spitter => &EnemyDef { hp: 2, radius: 7, score: 100, cost: 3, intro: 4, name: "SPITTER" },
        Kind::Splitter => &EnemyDef { hp: 2, radius: 7, score: 100, cost: 3, intro: 6, name: "SPLITTER" },
        Kind::Mini => &EnemyDef { hp: 1, radius: 3, score: 25, cost: 1, intro: 99, name: "MOTE" },
        Kind::Cutter => &EnemyDef { hp: 1, radius: 5, score: 75, cost: 2, intro: 8, name: "CUTTER" },
        Kind::Weaver => &EnemyDef { hp: 4, radius: 7, score: 200, cost: 4, intro: 11, name: "WEAVER" },
    }
}

pub const SPAWNABLE: [Kind; 6] = [Kind::Drifter, Kind::Bulwark, Kind::Spitter, Kind::Splitter, Kind::Cutter, Kind::Weaver];

pub const SECTOR_NAMES: [&str; 4] = ["THE OUTER LOOM", "ROSE NEBULA", "TIDEGLASS REACH", "EMBER CORE"];

pub struct NeedleDef {
    pub name: &'static str,
    pub desc1: &'static str,
    pub desc2: &'static str,
    pub unlock: &'static str,
    /// move speed raw Num<i32,8>
    pub speed: i32,
    pub dash_len: i32,
    pub dash_cd: i32,
    pub hearts: i32,
    pub dash_dmg: i16,
    pub charges: u8,
    pub pierce: bool,
}

pub const NEEDLES: [NeedleDef; 4] = [
    NeedleDef { name: "LUMEN", desc1: "BALANCED AND TRUE.", desc2: "THE FIRST NEEDLE.", unlock: "", speed: 384, dash_len: 64, dash_cd: 20, hearts: 0, dash_dmg: 1, charges: 1, pierce: false },
    NeedleDef { name: "SWIFT", desc1: "FAST, FAR DASHES.", desc2: "ONE HEART LESS.", unlock: "REACH SECTOR 2", speed: 480, dash_len: 76, dash_cd: 16, hearts: -1, dash_dmg: 1, charges: 1, pierce: false },
    NeedleDef { name: "HEAVY", desc1: "DASH SMASHES ARMOUR.", desc2: "SLOWER RECOVERY.", unlock: "DEFEAT 3 KNOTS", speed: 336, dash_len: 64, dash_cd: 28, hearts: 0, dash_dmg: 2, charges: 1, pierce: true },
    NeedleDef { name: "TWIN", desc1: "TWO SHORT DASHES", desc2: "BACK TO BACK.", unlock: "CLEAR A FULL RUN", speed: 384, dash_len: 46, dash_cd: 34, hearts: 0, dash_dmg: 1, charges: 2, pierce: false },
];

pub const DIFFICULTIES: [(&str, &str, i32); 3] = [
    ("CALM", "5 HEARTS. GENTLER FOES.", 5),
    ("STANDARD", "3 HEARTS. AS INTENDED.", 3),
    ("FRAYED", "2 HEARTS. x1.5 SCORE.", 2),
];

pub const RUN_WAVES: u32 = 20;
