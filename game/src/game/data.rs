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
    UpgradeDef { name: "OUTREACH", l1: "PICKUPS ARE DRAWN", l2: "TOWARD YOU.", max: 1, icon: 6 },
    UpgradeDef { name: "RICOCHET", l1: "DASHES BOUNCE OFF", l2: "THE ARENA WALLS.", max: 1, icon: 7 },
    UpgradeDef { name: "KEEN POINT", l1: "+1 DASH DAMAGE.", l2: "PIERCE ARMOUR.", max: 2, icon: 8 },
    UpgradeDef { name: "GRAND STITCH", l1: "+2 DAMAGE TO ALL", l2: "STITCHED FOES.", max: 2, icon: 9 },
    UpgradeDef { name: "SLOW FADE", l1: "THREAD LASTS ONE", l2: "SECOND LONGER.", max: 3, icon: 10 },
    UpgradeDef { name: "SOLIDARITY", l1: "+1 MAX HEART AND", l2: "HEAL FULLY.", max: 2, icon: 11 },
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
        Kind::Drifter => &EnemyDef { hp: 1, radius: 6, score: 50, cost: 1, intro: 1, name: "HECKLER" },
        Kind::Bulwark => &EnemyDef { hp: 3, radius: 7, score: 150, cost: 3, intro: 2, name: "HARDLINER" },
        Kind::Spitter => &EnemyDef { hp: 2, radius: 7, score: 100, cost: 3, intro: 4, name: "PAMPHLETEER" },
        Kind::Splitter => &EnemyDef { hp: 2, radius: 7, score: 100, cost: 3, intro: 6, name: "SPLINTER GROUP" },
        Kind::Mini => &EnemyDef { hp: 1, radius: 3, score: 25, cost: 1, intro: 99, name: "SPLINTER" },
        Kind::Cutter => &EnemyDef { hp: 1, radius: 5, score: 75, cost: 2, intro: 8, name: "SABOTEUR" },
        Kind::Weaver => &EnemyDef { hp: 4, radius: 7, score: 200, cost: 4, intro: 11, name: "AGITATOR" },
    }
}

pub const SPAWNABLE: [Kind; 6] = [Kind::Drifter, Kind::Bulwark, Kind::Spitter, Kind::Splitter, Kind::Cutter, Kind::Weaver];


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
    NeedleDef { name: "STEADY", desc1: "BALANCED.", desc2: "NO SURPRISES.", unlock: "", speed: 384, dash_len: 64, dash_cd: 20, hearts: 0, dash_dmg: 1, charges: 1, pierce: false },
    NeedleDef { name: "SWIFT", desc1: "FAST, FAR DASH.", desc2: "ONE HEART LESS.", unlock: "", speed: 480, dash_len: 76, dash_cd: 16, hearts: -1, dash_dmg: 1, charges: 1, pierce: false },
    NeedleDef { name: "HEAVY", desc1: "BREAKS ARMOUR.", desc2: "SLOW RECOVERY.", unlock: "", speed: 336, dash_len: 64, dash_cd: 28, hearts: 0, dash_dmg: 2, charges: 1, pierce: true },
    NeedleDef { name: "TWIN", desc1: "DOUBLE DASH.", desc2: "LONG RECHARGE.", unlock: "", speed: 384, dash_len: 46, dash_cd: 34, hearts: 0, dash_dmg: 1, charges: 2, pierce: false },
];

pub const DIFFICULTIES: [(&str, &str, i32); 3] = [
    ("CALM", "5 HEARTS. GENTLER FOES.", 5),
    ("STANDARD", "3 HEARTS. AS INTENDED.", 3),
    ("FRAYED", "2 HEARTS. x1.5 SCORE.", 2),
];

pub const RUN_WAVES: u32 = 20;

// ------------------------------------------------------------------ story

pub const P_SAW: u8 = 0;
pub const P_LUTHEN: u8 = 1;
pub const P_MON: u8 = 2;
pub const P_KREEGYR: u8 = 3;
pub const P_VEL: u8 = 4;
pub const P_BIX: u8 = 5;
pub const P_CARRO: u8 = 6;
pub const P_KINO: u8 = 7;
pub const P_DEDRA: u8 = 8;
pub const P_HOOD: u8 = 9;
pub const P_SYRIL: u8 = 10;

pub struct CellDef {
    /// Short cell name (<= 13 chars)
    pub name: &'static str,
    pub leader: &'static str,
    /// Surname for the HUD boss label
    pub short: &'static str,
    pub portrait: u8,
    /// Where they fight from (sector name when they are the rival)
    pub home: &'static str,
    pub motto: &'static str,
    pub perk: &'static str,
    /// Index into NEEDLES (movement/dash style)
    pub style: usize,
    pub hearts: i32,
    pub start_upgrade: Option<usize>,
    pub intro: [&'static str; 2],
    pub taunt: &'static str,
    pub retort: &'static str,
    pub retort2: &'static str,
    pub defeat: &'static str,
}

pub const CUSTOM_CELL: usize = 8;

pub const CELLS: [CellDef; 9] = [
    CellDef {
        name: "PARTISANS", leader: "SAW GERRERA", short: "GERRERA", portrait: P_SAW, home: "SEGRA MILO",
        motto: "EXTREMISTS. PROUDLY.", perk: "DASH BREAKS ARMOUR, BURNS", style: 2, hearts: 0, start_upgrade: Some(U_HOT),
        intro: ["THE EMPIRE IS THE ENEMY. SO IS EVERY CELL THAT ISN'T US.", "I WILL FIGHT THEM ALL. I HAVE THE TIME."],
        taunt: "YOU ARE NOT REBELS. YOU ARE TOURISTS. LEAVE MY ROCK.",
        retort: "SAW GERRERA WILL NOT BE LECTURED. ON ANYTHING.",
        retort2: "I HAVE BEEN BETRAYED BY BETTER CELLS THAN YOURS.",
        defeat: "FINE. I WILL FOLLOW YOU. UNTIL I DON'T.",
    },
    CellDef {
        name: "THE NETWORK", leader: "LUTHEN RAEL", short: "RAEL", portrait: P_LUTHEN, home: "THE GALLERY",
        motto: "EVERYONE IS EXPENDABLE.", perk: "SWIFT. QUICK RECOVERY", style: 1, hearts: 0, start_upgrade: Some(U_QUICK),
        intro: ["I BURN MY LIFE TO MAKE A SUNRISE I'LL NEVER SEE.", "THE OTHER CELLS WON'T LISTEN. MAKE THEM."],
        taunt: "I SACRIFICED YOU WEEKS AGO. YOU JUST DON'T KNOW IT YET.",
        retort: "SACRIFICE THEM. ALSO, ACCEPTABLY, US.",
        retort2: "I HAVE A GALLERY TO RUN. MAKE THIS QUICK.",
        defeat: "...I CAN WORK WITH THIS. AND AROUND IT.",
    },
    CellDef {
        name: "SENATE BLOC", leader: "MON MOTHMA", short: "MOTHMA", portrait: P_MON, home: "THE SENATE",
        motto: "REFORM. EVENTUALLY.", perk: "+1 HEART. FUNDED: +25%", style: 0, hearts: 1, start_upgrade: Some(U_BOUNTY),
        intro: ["WE NEED A UNITED REBELLION. AND A BUDGET.", "SOME CELLS WILL REQUIRE... PERSUADING."],
        taunt: "I'M SURE WE CAN DISCUSS THIS. AFTER I DEFUND YOU.",
        retort: "I MOVE THAT WE CRUSH THEM. ALL IN FAVOUR?",
        retort2: "MOTION CARRIED. GENTLY. THEN VIOLENTLY.",
        defeat: "I'LL TELL THE SENATE IT WAS MY IDEA.",
    },
    CellDef {
        name: "KREEGYR CELL", leader: "ANTO KREEGYR", short: "KREEGYR", portrait: P_KREEGYR, home: "SPELLHAUS",
        motto: "FORTY FIGHTERS. ONE PLAN.", perk: "TWIN DASH. FAR REACH", style: 3, hearts: 0, start_upgrade: Some(U_REACH),
        intro: ["SPELLHAUS IS OURS TO HIT.", "NOBODY ELSE GETS THE CREDIT. NOBODY."],
        taunt: "SPELLHAUS IS MY OPERATION. GET YOUR OWN POWER STATION.",
        retort: "FORTY OF MY BEST WILL SETTLE THIS.",
        retort2: "WE STILL HAVE THIRTY-NINE. PROBABLY.",
        defeat: "SPELLHAUS WAS PROBABLY A TRAP ANYWAY.",
    },
    CellDef {
        name: "ALDHANI CREW", leader: "VEL SARTHA", short: "SARTHA", portrait: P_VEL, home: "ALDHANI",
        motto: "WE HAD A PLAN. ONCE.", perk: "BALANCED. LONGER THREAD", style: 0, hearts: 0, start_upgrade: Some(U_SPOOL),
        intro: ["ALDHANI PROVED CELLS CAN WORK TOGETHER.", "ONCE. FOR ONE AFTERNOON."],
        taunt: "WE PLANNED FOR MONTHS. YOU PLANNED NOTHING.",
        retort: "STICK TO THE PLAN. THE PLAN IS HIT THEM.",
        retort2: "NEW PLAN. SAME AS THE OLD PLAN. HIT THEM.",
        defeat: "OKAY. BUT CINTA GETS TO HATE YOU.",
    },
    CellDef {
        name: "FERRIX", leader: "BIX CALEEN", short: "CALEEN", portrait: P_BIX, home: "FERRIX",
        motto: "RING THE BELL.", perk: "BALANCED. EXTRA PULSE", style: 0, hearts: 0, start_upgrade: Some(U_PULSE),
        intro: ["FERRIX STANDS. THE BELL RINGS FOR EVERYONE.", "IF THE OTHER CELLS COMPLAIN, BANG LOUDER."],
        taunt: "FERRIX DOESN'T TAKE ORDERS. ASK PRE-MOR.",
        retort: "RING THE BELL. LET THEM HEAR IT.",
        retort2: "WE BURIED MAARVA LOUDER THAN THIS.",
        defeat: "FERRIX WILL REMEMBER THIS. LOUDLY.",
    },
    CellDef {
        name: "GHORMAN FRONT", leader: "CARRO RYLANZ", short: "RYLANZ", portrait: P_CARRO, home: "GHORMAN",
        motto: "A FRONT, NOT A COMMITTEE.", perk: "LOOPS LEAVE A FIELD", style: 0, hearts: 0, start_upgrade: Some(U_FIELD),
        intro: ["GHORMAN WILL NOT KNEEL.", "NOT TO THE EMPIRE. NOT TO SAW. NOT TO ANYONE."],
        taunt: "THE FRONT HAS MET. YOU ARE DENOUNCED. UNANIMOUSLY.",
        retort: "THEN WE STITCH THEM INTO THE FRONT. BY FORCE.",
        retort2: "A FRONT, NOT A COMMITTEE. VOTE ON THAT.",
        defeat: "THE FRONT ACCEPTS YOUR MOTION. WITH AMENDMENTS.",
    },
    CellDef {
        name: "NARKINA 5", leader: "KINO LOY", short: "LOY", portrait: P_KINO, home: "NARKINA 5",
        motto: "ONE WAY OUT.", perk: "+1 HEART. AFTERGLOW", style: 0, hearts: 1, start_upgrade: Some(U_GLOW),
        intro: ["I WAS A MODEL PRISONER. NOW I'M A MODEL REVOLUTIONARY.", "EVERY OTHER CELL IS STANDING IN THE WAY OUT."],
        taunt: "I KNOW HOW TO RUN A FLOOR. YOU'RE OFF SHIFT.",
        retort: "WE BROKE OUT WITH NO PLAN. WE CAN BREAK YOU.",
        retort2: "I KNOW EXACTLY HOW MANY OF YOU ARE LEFT. ME.",
        defeat: "...ONE WAY OUT. YOURS, APPARENTLY.",
    },
    CellDef {
        name: "YOUR OWN", leader: "YOU", short: "YOU", portrait: P_HOOD, home: "A BASEMENT",
        motto: "A CELL OF ONE.", perk: "PICK YOUR OWN STYLE", style: 0, hearts: 0, start_upgrade: None,
        intro: ["OUR CELL HAS ONE MEMBER AND ZERO ALLIES.", "THE OTHER EIGHT CELLS ARE ALL SELLOUTS. LET'S GO."],
        taunt: "",
        retort: "OUR MANIFESTO IS 400 PAGES. YOU WILL ALL READ IT.",
        retort2: "WE SPLIT FROM YOU BEFORE IT WAS COOL.",
        defeat: "",
    },
];

pub const ISB_HOME: &str = "IMPERIAL SECURITY";
pub const ISB_TAUNT: &str = "PLEASE, KEEP FIGHTING EACH OTHER. IT SAVES US PAPERWORK.";
pub const ISB_DEFEAT: &str = "THIS IS GOING TO LOOK TERRIBLE IN MY REPORT.";
pub const DEATH_LINE: &str = "THE EMPIRE THANKS YOU FOR YOUR DIVISION.";
