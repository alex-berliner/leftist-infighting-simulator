//! Shared runtime: context, sky backgrounds, fades, RNG.
use agb::{
    display::{
        GraphicsFrame, Priority,
        tiled::{BackgroundId, RegularBackground, RegularBackgroundSize, TileEffect, TileFormat, TileSetting},
    },
    fixnum::{Num, num},
    input::{Button, ButtonController},
    sound::mixer::Mixer,
};

use crate::assets::{BGPAL_SKY, FAR_TILES, NEAR_TILES};
use crate::audio::Audio;
use crate::res::gfx::{FAR_MAP, NEAR_MAP, SECTOR_PALS, UI_PAL_ORDER, THREAD_PAL, LOGO_PAL};
use crate::save::SaveSys;

pub type F = Num<i32, 8>;

pub struct Rng(pub u32);

impl Rng {
    pub fn new(seed: u32) -> Self {
        Rng(if seed == 0 { 0x1234_5678 } else { seed })
    }
    pub fn next(&mut self) -> u32 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.0 = x;
        x
    }
    /// 0..n
    pub fn range(&mut self, n: u32) -> u32 {
        if n == 0 { 0 } else { ((self.next() >> 8) % n) as u32 }
    }
    pub fn range_i(&mut self, lo: i32, hi: i32) -> i32 {
        lo + self.range((hi - lo) as u32) as i32
    }
    /// fixnum in [0, 1)
    pub fn unit(&mut self) -> F {
        F::from_raw((self.next() & 0xff) as i32)
    }
    pub fn signed(&mut self) -> F {
        F::from_raw((self.next() & 0x1ff) as i32 - 256)
    }
}

/// Two parallax star layers that persist across scenes.
pub struct Sky {
    pub far: RegularBackground,
    pub near: RegularBackground,
    pub far_pos: (F, F),
    pub near_pos: (F, F),
    pub vel: (F, F),
    pub shake: (i32, i32),
    pub show_near: bool,
}

impl Sky {
    pub fn new() -> Self {
        let mut far = RegularBackground::new(Priority::P3, RegularBackgroundSize::Background32x32, TileFormat::FourBpp);
        let mut near = RegularBackground::new(Priority::P3, RegularBackgroundSize::Background32x32, TileFormat::FourBpp);
        for y in 0..32 {
            for x in 0..32 {
                let i = (y * 32 + x) as usize;
                let eff = TileEffect::new(false, false, BGPAL_SKY);
                if FAR_MAP[i] != 0 {
                    far.set_tile((x, y), &FAR_TILES, TileSetting::new(FAR_MAP[i], eff));
                } else {
                    far.set_tile((x, y), &FAR_TILES, TileSetting::BLANK);
                }
                if NEAR_MAP[i] != 0 {
                    near.set_tile((x, y), &NEAR_TILES, TileSetting::new(NEAR_MAP[i], eff));
                } else {
                    near.set_tile((x, y), &NEAR_TILES, TileSetting::BLANK);
                }
            }
        }
        Sky {
            far,
            near,
            far_pos: (num!(0.), num!(0.)),
            near_pos: (num!(0.), num!(0.)),
            vel: (num!(0.15), num!(0.05)),
            shake: (0, 0),
            show_near: true,
        }
    }

    pub fn update(&mut self) {
        self.far_pos.0 += self.vel.0 / 3;
        self.far_pos.1 += self.vel.1 / 3;
        self.near_pos.0 += self.vel.0;
        self.near_pos.1 += self.vel.1;
        let wrap = |v: F| if v > num!(256.) { v - num!(256.) } else if v < num!(0.) { v + num!(256.) } else { v };
        self.far_pos = (wrap(self.far_pos.0), wrap(self.far_pos.1));
        self.near_pos = (wrap(self.near_pos.0), wrap(self.near_pos.1));
        self.far.set_scroll_pos((self.far_pos.0.floor() - self.shake.0 / 2, self.far_pos.1.floor() - self.shake.1 / 2));
        self.near.set_scroll_pos((self.near_pos.0.floor() - self.shake.0, self.near_pos.1.floor() - self.shake.1));
    }

    pub fn show(&self, frame: &mut GraphicsFrame) -> [Option<BackgroundId>; 2] {
        let a = self.far.show(frame);
        let b = if self.show_near { Some(self.near.show(frame).into()) } else { None };
        [Some(a.into()), b]
    }
}

/// Full screen fade using the hardware darken effect. level 0 = clear, 16 = black.
pub struct Fader {
    pub level: i32,
    pub target: i32,
    pub speed: i32,
    pub white: bool,
}

impl Fader {
    pub fn new() -> Self {
        Fader { level: 16, target: 0, speed: 1, white: false }
    }
    pub fn fade_in(&mut self, speed: i32) {
        self.target = 0;
        self.speed = speed;
    }
    pub fn fade_out(&mut self, speed: i32) {
        self.target = 16;
        self.speed = speed;
    }
    pub fn done(&self) -> bool {
        self.level == self.target
    }
    pub fn update(&mut self) {
        if self.level < self.target {
            self.level = (self.level + self.speed).min(self.target);
        } else if self.level > self.target {
            self.level = (self.level - self.speed).max(self.target);
        }
    }
    pub fn apply(&self, frame: &mut GraphicsFrame, bgs: &[Option<BackgroundId>]) {
        if self.level <= 0 {
            return;
        }
        let amount: Num<u8, 4> = Num::from_raw(self.level.clamp(0, 16) as u8);
        let blend = frame.blend();
        let mut fx = if self.white { blend.brighten(amount) } else { blend.darken(amount) };
        for b in bgs.iter().flatten() {
            fx.enable_background(*b);
        }
        fx.enable_object();
        fx.enable_backdrop();
    }
}

pub struct Ctx<'a> {
    pub gfx: agb::display::Graphics<'a>,
    pub mixer: Mixer<'a>,
    pub audio: Audio,
    pub input: ButtonController,
    pub save: SaveSys,
    pub sky: Sky,
    pub fader: Fader,
    pub frame: u32,
    pub sector_pal: usize,
    pub menu_sel: usize,
    pub perf_start: u32,
    pub perf_upd: u32,
}

impl Ctx<'_> {
    pub fn tick(&mut self) {
        self.input.update();
        self.frame = self.frame.wrapping_add(1);
        self.sky.update();
        self.fader.update();
        self.audio.update_volumes(&self.save.data.options);
    }

    pub fn pressed(&self, b: Button) -> bool {
        self.input.is_just_pressed(b)
    }

    pub fn confirm(&self) -> bool {
        self.input.is_just_pressed(Button::A) || self.input.is_just_pressed(Button::Start)
    }

    pub fn back(&self) -> bool {
        self.input.is_just_pressed(Button::B)
    }

    /// Menu navigation with key repeat. Returns -1/0/1.
    pub fn nav_y(&mut self, repeat: &mut u32) -> i32 {
        nav(&self.input, Button::Up, Button::Down, repeat)
    }

    pub fn nav_x(&mut self, repeat: &mut u32) -> i32 {
        nav(&self.input, Button::Left, Button::Right, repeat)
    }

    pub fn load_palettes(&mut self) {
        for (i, p) in UI_PAL_ORDER.iter().enumerate() {
            self.gfx.set_background_palette(i as u8, p);
        }
        self.set_sector_palette(self.sector_pal);
        self.gfx.set_background_palette(crate::assets::BGPAL_THREAD, &THREAD_PAL);
        self.gfx.set_background_palette(crate::assets::BGPAL_LOGO, &LOGO_PAL);
    }

    pub fn set_sector_palette(&mut self, s: usize) {
        self.sector_pal = s;
        let p = SECTOR_PALS[s % 4];
        self.gfx.set_background_palette(BGPAL_SKY, p);
        // backdrop colour lives in palette 0 index 0
        self.gfx.set_background_palette_colour(0, 0, p.colour(0));
    }
}

fn nav(input: &ButtonController, neg: Button, pos: Button, repeat: &mut u32) -> i32 {
    let dir = if input.is_pressed(neg) {
        -1
    } else if input.is_pressed(pos) {
        1
    } else {
        *repeat = 0;
        return 0;
    };
    *repeat += 1;
    if *repeat == 1 || (*repeat > 18 && (*repeat - 18) % 5 == 0) { dir } else { 0 }
}

/// Approximate distance (octagonal) in pixels.
pub fn approx_dist(dx: i32, dy: i32) -> i32 {
    let ax = dx.abs();
    let ay = dy.abs();
    let (mx, mn) = if ax > ay { (ax, ay) } else { (ay, ax) };
    mx + (mn * 3) / 8
}

#[cfg(feature = "cheats")]
pub fn timer3() -> u32 {
    unsafe { (0x0400_010C as *const u16).read_volatile() as u32 }
}
