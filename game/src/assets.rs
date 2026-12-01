//! Compile-time asset includes.
use agb::display::tiled::{TileFormat, TileSet};

agb::include_aseprite!(
    mod spr,
    16 "gfx/sprites/needle.png",
    16 "gfx/sprites/needle_swift.png",
    16 "gfx/sprites/needle_heavy.png",
    16 "gfx/sprites/needle_twin.png",
    16 "gfx/sprites/drifter.png",
    16 "gfx/sprites/bulwark.png",
    16 "gfx/sprites/spitter.png",
    16 "gfx/sprites/cutter.png",
    16 "gfx/sprites/weaver.png",
    16 "gfx/sprites/splitter.png",
    8 "gfx/sprites/mini.png",
    8 "gfx/sprites/bullet.png",
    8 "gfx/sprites/hazard.png",
    8 "gfx/sprites/spark_cyan.png",
    8 "gfx/sprites/spark_magenta.png",
    8 "gfx/sprites/spark_orange.png",
    8 "gfx/sprites/spark_lime.png",
    8 "gfx/sprites/spark_gold.png",
    8 "gfx/sprites/spark_violet.png",
    8 "gfx/sprites/spark_red.png",
    8 "gfx/sprites/spark_white.png",
    16 "gfx/sprites/telegraph.png",
    32 "gfx/sprites/ring.png",
    8 "gfx/sprites/heart.png",
    8 "gfx/sprites/orb.png",
    8 "gfx/sprites/digits_gold.png",
    8 "gfx/sprites/digits_white.png",
    8 "gfx/sprites/digits_cyan.png",
    64 "gfx/sprites/boss_core.png",
    64 "gfx/sprites/boss_core2.png",
    64 "gfx/sprites/boss_core3.png",
    64 "gfx/sprites/boss_core4.png",
    16 "gfx/sprites/plate.png",
    16 "gfx/sprites/icons.png",
    32 "gfx/sprites/portraits.png",
    "gfx/sprites/cursor.png",
);

pub use spr::*;

#[repr(C, align(4))]
struct Align4<T: ?Sized>(T);

static UI_BYTES: &Align4<[u8]> = &Align4(*include_bytes!("../gfx/bg/ui.bin"));
static FAR_BYTES: &Align4<[u8]> = &Align4(*include_bytes!("../gfx/bg/far.bin"));
static NEAR_BYTES: &Align4<[u8]> = &Align4(*include_bytes!("../gfx/bg/near.bin"));
static LOGO_BYTES: &Align4<[u8]> = &Align4(*include_bytes!("../gfx/bg/logo.bin"));

pub static UI_TILES: TileSet = unsafe { TileSet::new(&UI_BYTES.0, TileFormat::FourBpp) };
pub static FAR_TILES: TileSet = unsafe { TileSet::new(&FAR_BYTES.0, TileFormat::FourBpp) };
pub static NEAR_TILES: TileSet = unsafe { TileSet::new(&NEAR_BYTES.0, TileFormat::FourBpp) };
pub static LOGO_TILES: TileSet = unsafe { TileSet::new(&LOGO_BYTES.0, TileFormat::FourBpp) };

/// Background palette slots.
pub const BGPAL_SKY: u8 = 9;
pub const BGPAL_THREAD: u8 = 11;
pub const BGPAL_LOGO: u8 = 12;
