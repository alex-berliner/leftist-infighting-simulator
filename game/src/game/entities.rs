//! Entity structs.
use crate::engine::F;
use crate::game::data::Kind;

#[derive(Clone, Copy)]
pub struct Enemy {
    pub kind: Kind,
    pub x: F,
    pub y: F,
    pub vx: F,
    pub vy: F,
    pub hp: i16,
    pub t: u32,
    pub flash: u8,
    pub state: u8,
    pub dash_hit: u16,
    pub burn_cd: u8,
    pub slow: u8,
    pub spawn: u8,
    /// per-enemy wobble seed
    pub seed: u8,
    pub angle: F,
    pub dead: bool,
}

#[derive(Clone, Copy)]
pub struct Bullet {
    pub x: F,
    pub y: F,
    pub vx: F,
    pub vy: F,
    pub life: u16,
}

#[derive(Clone, Copy)]
pub struct Hazard {
    pub x: i32,
    pub y: i32,
    pub life: u16,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum PickupKind {
    Heart,
    Orb,
}

#[derive(Clone, Copy)]
pub struct Pickup {
    pub kind: PickupKind,
    pub x: F,
    pub y: F,
    pub life: u16,
}

#[derive(Clone, Copy)]
pub struct Spark {
    pub x: F,
    pub y: F,
    pub vx: F,
    pub vy: F,
    pub life: u8,
    pub max: u8,
    pub colour: u8,
}

#[derive(Clone, Copy)]
pub struct Popup {
    pub x: i32,
    pub y: i32,
    pub value: u32,
    pub life: u8,
    pub gold: bool,
}

#[derive(Clone, Copy)]
pub struct Ring {
    pub x: i32,
    pub y: i32,
    pub t: u8,
}

pub struct Boss {
    pub x: F,
    pub y: F,
    pub t: u32,
    pub hp: i32,
    pub max_hp: i32,
    pub angle: F,
    pub plates: usize,
    pub flash: u8,
    pub invuln: u16,
    pub attack_t: i32,
    pub summon_t: i32,
    pub dying: u32,
    pub intro: u32,
    pub level: u32,
    pub next_anchor: Option<(i32, i32)>,
}

pub const SPARK_CYAN: u8 = 0;
pub const SPARK_MAGENTA: u8 = 1;
pub const SPARK_ORANGE: u8 = 2;
pub const SPARK_LIME: u8 = 3;
pub const SPARK_GOLD: u8 = 4;
pub const SPARK_VIOLET: u8 = 5;
pub const SPARK_RED: u8 = 6;
pub const SPARK_WHITE: u8 = 7;

pub fn kind_spark(k: Kind) -> u8 {
    match k {
        Kind::Drifter | Kind::Mini => SPARK_MAGENTA,
        Kind::Bulwark => SPARK_ORANGE,
        Kind::Spitter => SPARK_LIME,
        Kind::Splitter => SPARK_GOLD,
        Kind::Cutter => SPARK_RED,
        Kind::Weaver => SPARK_VIOLET,
    }
}
