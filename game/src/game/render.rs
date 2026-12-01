//! Drawing: sprites, HUD and overlays.
use agb::{
    display::{
        AffineMatrix, GraphicsFrame, Priority, WinIn,
        object::{AffineMatrixObject, AffineMode, Object, ObjectAffine, Sprite, SpriteVram},
    },
    fixnum::{Rect, num, vec2},
};

use super::story::{self, frequency};
use super::update::{angle_of, plate_pos};
use super::*;
use crate::assets as a;
use crate::res::gfx::*;
use crate::save::ACHIEVEMENTS;
use crate::text::SBuf;

fn spark_tag(c: u8) -> &'static agb::display::object::Tag {
    match c {
        SPARK_CYAN => &a::SPARK_CYAN,
        SPARK_MAGENTA => &a::SPARK_MAGENTA,
        SPARK_ORANGE => &a::SPARK_ORANGE,
        SPARK_LIME => &a::SPARK_LIME,
        SPARK_GOLD => &a::SPARK_GOLD,
        SPARK_VIOLET => &a::SPARK_VIOLET,
        SPARK_RED => &a::SPARK_RED,
        _ => &a::SPARK_WHITE,
    }
}

fn enemy_tag(k: Kind) -> &'static agb::display::object::Tag {
    match k {
        Kind::Drifter => &a::DRIFTER,
        Kind::Bulwark => &a::BULWARK,
        Kind::Spitter => &a::SPITTER,
        Kind::Splitter => &a::SPLITTER,
        Kind::Mini => &a::MINI,
        Kind::Cutter => &a::CUTTER,
        Kind::Weaver => &a::WEAVER,
    }
}

pub fn needle_tag(n: usize) -> &'static agb::display::object::Tag {
    match n {
        1 => &a::NEEDLE_SWIFT,
        2 => &a::NEEDLE_HEAVY,
        3 => &a::NEEDLE_TWIN,
        _ => &a::NEEDLE,
    }
}

/// Open-addressed cache of sprites already in VRAM, keyed by sprite address.
/// Avoids agb's per-object hashmap lookup; clones are just refcount bumps.
pub struct SprCache {
    keys: alloc::boxed::Box<[usize; 256]>,
    vals: alloc::vec::Vec<Option<SpriteVram>>,
}

impl SprCache {
    pub fn new() -> Self {
        let mut vals = alloc::vec::Vec::with_capacity(256);
        vals.resize_with(256, || None);
        SprCache { keys: alloc::boxed::Box::new([0; 256]), vals }
    }

    /// Drop every cached sprite so unused ones can leave VRAM.
    pub fn clear(&mut self) {
        self.keys.fill(0);
        for v in self.vals.iter_mut() {
            *v = None;
        }
    }

    #[inline]
    pub fn get(&mut self, s: &'static Sprite) -> SpriteVram {
        let key = s as *const Sprite as usize;
        let mut h = (key >> 2).wrapping_mul(2654435761) >> 24 & 255;
        loop {
            if self.keys[h] == key {
                return self.vals[h].clone().unwrap();
            }
            if self.keys[h] == 0 {
                let v = SpriteVram::from(s);
                self.keys[h] = key;
                self.vals[h] = Some(v.clone());
                return v;
            }
            h = (h + 1) & 255;
        }
    }
}

#[inline]
fn obj(frame: &mut GraphicsFrame, cache: &mut SprCache, s: &'static Sprite, x: i32, y: i32) {
    Object::new(cache.get(s)).set_pos((x, y)).set_priority(Priority::P1).show(frame);
}

#[cfg(feature = "cheats")]
fn vline() -> u32 {
    crate::engine::timer3()
}


fn kind_tip(k: Kind) -> &'static str {
    match k {
        Kind::Drifter => "DASH THROUGH OR STITCH THEM",
        Kind::Bulwark => "WON'T BUDGE. STITCH OR BURN",
        Kind::Spitter => "LOOPS ERASE DENUNCIATIONS",
        Kind::Splitter => "SPLITS INTO SMALLER GROUPS",
        Kind::Cutter => "IT CUTS YOUR THREAD!",
        Kind::Weaver => "AVOID ITS TRAIL OF OUTRAGE",
        Kind::Mini => "",
    }
}

impl Game {
    pub fn render(&mut self, ctx: &mut Ctx) {
        #[cfg(feature = "cheats")]
        let m0 = vline();
        let shake_on = ctx.save.data.options.shake;
        let (sx, sy) = if self.shake > 0 && shake_on && !self.paused {
            let m = (self.shake / 3).clamp(1, 4) as u32;
            (self.rng.range_i(-(m as i32), m as i32 + 1), self.rng.range_i(-(m as i32), m as i32 + 1))
        } else {
            (0, 0)
        };
        ctx.sky.shake = (sx, sy);
        self.canvas.bg.set_scroll_pos((-sx, -sy));
        if !self.paused {
            self.draw_hud();
            self.draw_toast();
            self.draw_phase_overlay();
        }

        #[cfg(feature = "cheats")]
        let m1 = vline();
        // plenty of spare CPU outside active play: draw overlays faster
        self.hud.budget = if self.phase == Phase::Play && !self.paused { 48 } else if self.phase == Phase::Talk || self.hitstop > 0 { 24 } else { 64 };
        self.hud.flush();
        // a large pending redraw (screen change) stays hidden until it is complete
        let hide_overlay = self.hud.pending_count() > 24 && self.phase != Phase::Play;
        let mut frame = ctx.gfx.frame();
        self.draw_sprites(&mut frame, sx, sy);
        #[cfg(feature = "cheats")]
        let m2 = vline();
        let hud_id = self.hud.bg.show(&mut frame);
        let canvas_id = self.canvas.bg.show(&mut frame);
        let sky = ctx.sky.show(&mut frame);
        let ids = [Some(canvas_id.into()), sky[0], sky[1], if ctx.fader.level >= 8 { Some(hud_id.into()) } else { None }];
        {
            // sprites never draw over the HUD strip
            let wins = frame.windows();
            let w0 = wins.win_in(WinIn::Win0);
            if !hide_overlay {
                w0.enable_background(hud_id);
            }
            w0.enable_background(canvas_id).enable_objects().enable_blending();
            for b in sky.iter().flatten() {
                w0.enable_background(*b);
            }
            w0.set_pos(Rect::new(vec2(0, 18), vec2(240, 142)));
            let out = wins.win_out();
            out.enable_background(hud_id).enable_background(canvas_id).enable_blending();
            for b in sky.iter().flatten() {
                out.enable_background(*b);
            }
        }
        if self.paused {
            let amount: agb::fixnum::Num<u8, 4> = num!(0.5);
            let mut fx = frame.blend().darken(amount);
            fx.enable_background(canvas_id);
            for b in sky.iter().flatten() {
                fx.enable_background(*b);
            }
            fx.enable_backdrop();
        } else if self.white_flash > 0 && ctx.save.data.options.flashes {
            let amount: agb::fixnum::Num<u8, 4> = agb::fixnum::Num::from_raw((self.white_flash as u8).min(7));
            let mut fx = frame.blend().brighten(amount);
            fx.enable_background(canvas_id);
            for b in sky.iter().flatten() {
                fx.enable_background(*b);
            }
            fx.enable_backdrop();
        } else {
            ctx.fader.apply(&mut frame, &ids);
        }
        #[cfg(feature = "cheats")]
        let m3 = vline();
        ctx.audio.frame(&mut ctx.mixer);
        #[cfg(feature = "cheats")]
        {
            let m4 = vline();
            let st = ctx.perf_start;
            let d = |a: u32| (a.wrapping_sub(st)) & 0xffff;
            let total = d(m4);
            if total > 4389 {
                agb::println!("OVER {}%: upd {} [flash {} play {:?}] hud {} spr {} audio {} | phase {} en {} bul {} haz {} spk {} pop {} hs {} fl {}", total * 100 / 4389, d(ctx.perf_upd) * 100 / 4389, self.dbg_flash * 100 / 4389, self.dbg_play.map(|v| v * 100 / 4389), (d(m1) - d(m0)) * 100 / 4389, (d(m3) - d(m2)) * 100 / 4389, (d(m4) - d(m3)) * 100 / 4389, self.phase as u8, self.enemies.len(), self.bullets.len(), self.hazards.len(), self.sparks.len(), self.popups.len(), self.hitstop, self.flash_t);
            }
            if total > self.perf_max {
                self.perf_max = total;
                self.perf_marks = [d(ctx.perf_upd), d(m0), d(m1), d(m2), d(m3), d(m4)];
            }
            if self.now % 120 == 0 && self.now > 0 {
                let pc = |v: u32| v * 100 / 4389;
                agb::println!("perf: worst {}% [update {} hud {} sprites {} audio {}] enemies {} sparks {}", pc(self.perf_max), pc(self.perf_marks[0]), pc(self.perf_marks[2] - self.perf_marks[1]), pc(self.perf_marks[3] - self.perf_marks[2]), pc(self.perf_marks[5] - self.perf_marks[4]), self.enemies.len(), self.sparks.len());
                self.perf_max = 0;
            }
        }
        frame.commit();
    }

    fn draw_sprites(&mut self, frame: &mut GraphicsFrame, sx: i32, sy: i32) {
        let t = self.now;
        if self.paused {
            self.draw_pause_sprites(frame);
        }
        let codec_left = if self.phase == Phase::Talk { self.codec_left() } else { 0 };
        let codec_pending = self.hud.pending_count() > 24;
        let cache = &mut self.spr_cache;
        // popups on top
        for p in self.popups.iter() {
            if p.life < 8 && p.life % 2 == 0 {
                continue;
            }
            let tag = if p.gold { &a::DIGITS_GOLD } else { &a::DIGITS_WHITE };
            let mut b = [0u8; 10];
            let digits = crate::text::fmt_u32(p.value, &mut b);
            let w = digits.len() as i32 * 6 + 6;
            let mut x = p.x - w / 2 + sx;
            obj(frame, cache, tag.sprite(10), x - 1, p.y - 4 + sy);
            x += 6;
            for &d in digits {
                obj(frame, cache, tag.sprite((d - b'0') as usize), x - 1, p.y - 4 + sy);
                x += 6;
            }
        }

        if self.phase == Phase::Talk {
            let line = &self.talk[self.talk_i];
            let talking = self.talk_shown < line.text.len() && (t / 5) % 2 == 0;
            if line.codec {
                // codec call: two framed portraits at double size; the arena is hidden behind the panel
                let left = codec_left;
                let me = CELLS[self.cfg.cell].portrait;
                let lf = left as usize * 2 + (talking && !line.right) as usize;
                let rf = me as usize * 2 + (talking && line.right) as usize;
                let half: F = num!(0.5);
                let m = AffineMatrixObject::new(AffineMatrix::from_scale(vec2(half, half)));
                // portraits appear once the codec frame has finished drawing
                if !codec_pending {
                    ObjectAffine::new(cache.get(a::PORTRAITS.sprite(lf)), m.clone(), AffineMode::AffineDouble)
                        .set_pos((16, 32))
                        .set_priority(Priority::P0)
                        .show(frame);
                    ObjectAffine::new(cache.get(a::PORTRAITS.sprite(rf)), m, AffineMode::AffineDouble)
                        .set_pos((160, 32))
                        .set_priority(Priority::P0)
                        .show(frame);
                }
                return;
            }
            let f = line.portrait as usize * 2 + talking as usize;
            Object::new(a::PORTRAITS.sprite(f)).set_pos((8, 13 * 8 + 12)).set_priority(Priority::P0).show(frame);
        }
        if self.phase == Phase::Draft {
            for k in 0..3 {
                let u = self.draft[k];
                let y = 4 + 5 * k as i32;
                let bob = if k == self.draft_sel { ((t / 8) % 2) as i32 } else { 0 };
                Object::new(a::ICONS.sprite(UPGRADES[u].icon)).set_pos((2 * 8 + 4, (y + 1) * 8 + 4 - bob)).set_priority(Priority::P0).show(frame);
            }
            Object::new(a::CURSOR.sprite(0))
                .set_pos((2 + ((t / 6) % 3) as i32, (4 + 5 * self.draft_sel as i32) * 8 + 16))
                .set_priority(Priority::P0)
                .show(frame);
        }

        // player
        let p = &self.p;
        let blink = p.invuln > 0 && p.dash_t == 0 && (p.invuln / 3) % 2 == 0;
        if p.hp > 0 && !blink && self.phase != Phase::Dead {
            let tag = needle_tag(self.cfg.needle);
            let f = if p.hurt_flash > 0 { 3 } else if p.dash_t > 0 { 1 } else if p.charges == 0 { 2 } else { 0 };
            let mut m = AffineMatrix::from_rotation(-p.angle);
            if p.squash > 0 {
                let s = num!(1.0) - F::new(p.squash as i32) / 40;
                m = AffineMatrix::from_scale(vec2(s, num!(1.0) / s)) * m;
            }
            let mo = AffineMatrixObject::new(m);
            ObjectAffine::new(cache.get(tag.sprite(f)), mo, AffineMode::Affine)
                .set_pos((p.x.floor() - 8 + sx, p.y.floor() - 8 + sy))
                .set_priority(Priority::P1)
                .show(frame);
        }

        // pickups
        for pk in self.pickups.iter() {
            if pk.life < 120 && (pk.life / 4) % 2 == 0 {
                continue;
            }
            let tag = match pk.kind {
                PickupKind::Heart => &a::HEART,
                PickupKind::Orb => &a::ORB,
            };
            let bob = (((t + pk.life as u32) / 10) % 2) as i32;
            obj(frame, cache, tag.sprite(((t / 12) % 2) as usize), pk.x.floor() - 4 + sx, pk.y.floor() - 4 - bob + sy);
        }

        // bullets
        for b in self.bullets.iter() {
            obj(frame, cache, a::BULLET.sprite(((t / 4) % 2) as usize), b.x.floor() - 4 + sx, b.y.floor() - 4 + sy);
        }

        // boss plates
        if let Some(b) = &self.boss {
            if b.dying == 0 {
                for k in 0..b.plates {
                    let (x, y) = plate_pos(b, k);
                    let f = if b.flash > 0 && b.flash % 4 < 2 { 2 } else { ((t / 10) % 2) as usize };
                    obj(frame, cache, a::PLATE.sprite(f), x - 8 + sx, y - 8 + sy);
                }
            }
        }

        // enemies
        for e in self.enemies.iter() {
            let ex = e.x.floor() + sx;
            let ey = e.y.floor() + sy;
            if e.spawn > 0 {
                let f = ((40 - e.spawn as usize) / 10).min(3);
                if e.spawn % 4 < 3 {
                    obj(frame, cache, a::TELEGRAPH.sprite(f), ex - 8, ey - 8);
                }
                continue;
            }
            let tag = enemy_tag(e.kind);
            let mut f = if e.flash > 0 { 2 } else { ((t + e.seed as u32) / 16 % 2) as usize };
            if e.kind == Kind::Spitter && e.state > 0 && e.state % 4 < 2 {
                f = 2;
            }
            let half = if e.kind == Kind::Mini { 4 } else { 8 };
            if e.kind == Kind::Cutter {
                let ang = if e.state == 1 { angle_of(e.vx, e.vy) + num!(0.25) } else { e.angle };
                let mo = AffineMatrixObject::new(AffineMatrix::from_rotation(-ang));
                let ff = if e.state == 0 && e.t > 30 && e.t % 6 < 3 { 2 } else { f };
                ObjectAffine::new(cache.get(tag.sprite(ff)), mo, AffineMode::Affine)
                    .set_pos((ex - 8, ey - 8))
                    .set_priority(Priority::P1)
                    .show(frame);
            } else {
                obj(frame, cache, tag.sprite(f), ex - half, ey - half);
            }
        }

        // boss glide telegraph: shrinking rings at the destination
        if let Some(b) = &self.boss {
            if let Some((nx, ny)) = b.next_anchor {
                if t % 6 < 4 {
                    let f = ((t / 8) % 4) as usize;
                    obj(frame, cache, a::TELEGRAPH.sprite(f), nx - 8 + sx, ny - 8 + sy);
                    obj(frame, cache, a::TELEGRAPH.sprite((f + 2) % 4), nx - 8 + sx - 12, ny - 8 + sy);
                    obj(frame, cache, a::TELEGRAPH.sprite((f + 2) % 4), nx - 8 + sx + 12, ny - 8 + sy);
                }
            }
        }

        // boss core
        if let Some(b) = &self.boss {
            if b.dying < 90 {
                let f = if b.flash > 0 && b.flash % 4 < 2 {
                    3
                } else if b.attack_t < 30 && b.attack_t % 6 < 3 {
                    2
                } else {
                    ((t / 12) % 2) as usize
                };
                let mo = AffineMatrixObject::new(AffineMatrix::from_rotation(-b.angle / 2));
                let blink = b.dying > 0 && b.dying % 4 < 2;
                if !blink {
                    let tag = match (b.level.max(1) - 1) % 4 {
                        0 => &a::BOSS_CORE,
                        1 => &a::BOSS_CORE2,
                        2 => &a::BOSS_CORE3,
                        _ => &a::BOSS_CORE4,
                    };
                    ObjectAffine::new(cache.get(tag.sprite(f)), mo, AffineMode::AffineDouble)
                        .set_pos((b.x.floor() - 64 + sx, b.y.floor() - 64 + sy))
                        .set_priority(Priority::P1)
                        .show(frame);
                }
            }
        }

        // hazards
        for h in self.hazards.iter() {
            if h.life < 30 && h.life % 4 < 2 {
                continue;
            }
            obj(frame, cache, a::HAZARD.sprite(((t / 6) % 2) as usize), h.x - 4 + sx, h.y - 4 + sy);
        }

        // sparks
        for s in self.sparks.iter() {
            let f = (((s.max - s.life) as usize) * 4 / s.max as usize).min(3);
            obj(frame, cache, spark_tag(s.colour).sprite(f), s.x.floor() - 4 + sx, s.y.floor() - 4 + sy);
        }

        // rings
        for r in self.rings.iter() {
            obj(frame, cache, a::RING.sprite((r.t / 4).min(3) as usize), r.x - 16 + sx, r.y - 16 + sy);
        }
    }

    // -------------------------------------------------------------------- HUD
    pub fn draw_hud(&mut self) {
        let boss_hp = self.boss.as_ref().map(|b| b.hp.max(0) as u32 + 100 * (b.dying > 0) as u32).unwrap_or(999);
        let bar = if self.combo > 1 { (self.combo_timer * 8 / (150 + 60 * self.upg[U_STEADY] as u32)).min(8) } else { 0 };
        let foes = (self.enemies.len() + self.spawn_queue.len()) as u32;
        let sig = (
            self.score,
            (self.p.hp as u32) | (self.p.max_hp as u32) << 8 | (self.p.pulse as u32) << 16 | (self.p.pulse_max as u32) << 24,
            self.combo as i32 | (bar as i32) << 8,
            self.wave as u8,
            foes | boss_hp << 12,
        );
        if !self.hud_dirty && sig == self.last_hud {
            return;
        }
        self.last_hud = sig;
        self.hud_dirty = false;
        let endless = self.is_endless();
        let boss_short = self.boss_short();
        // Compose the HUD into a buffer, then write only changed cells.
        let mut buf = [(SOLID_BASE + 6, PAL_WHITE); 90];
        for x in 0..30 {
            buf[60 + x] = (T_HUDLINE, PAL_CYAN);
        }
        let mut put = |x: i32, y: i32, t: u16, p: u8| {
            if (0..30).contains(&x) && (0..3).contains(&y) {
                buf[(y * 30 + x) as usize] = (t, p);
            }
        };
        let text = |put: &mut dyn FnMut(i32, i32, u16, u8), x: i32, y: i32, s: &str, p: u8| {
            for (i, &c) in s.as_bytes().iter().enumerate() {
                if c != b' ' {
                    put(x + i as i32, y, crate::text::char_tile(c), p);
                }
            }
        };
        // hearts
        for i in 0..self.p.max_hp.min(8) {
            if i < self.p.hp {
                put(1 + i, 0, T_HEART, PAL_RED);
            } else {
                put(1 + i, 0, T_HEART_E, PAL_GREY);
            }
        }
        // score
        let mut s = SBuf::new();
        s.n_pad(self.score, 8);
        text(&mut put, 10, 0, s.as_str(), PAL_GOLD);
        // wave
        let mut s = SBuf::new();
        s.s("WAVE ").n(self.wave);
        if !endless {
            s.s("/").n(RUN_WAVES);
        }
        let len = s.len as i32;
        text(&mut put, 29 - len, 0, s.as_str(), PAL_CYAN);
        // combo
        let mut s = SBuf::new();
        s.s("x").n(self.combo);
        let cpal = if self.combo > 1 { PAL_CYAN } else { PAL_GREY };
        text(&mut put, 1, 1, s.as_str(), cpal);
        for i in 0..4 {
            let filled = bar as i32 - i * 2;
            let tile = if filled >= 2 { T_BAR_FULL } else if filled == 1 { T_BAR_HALF } else { T_BAR_EMPTY };
            put(3 + i, 1, tile, cpal);
        }
        // pulse charges
        put(8, 1, T_BTN_B, PAL_GREY);
        for i in 0..self.p.pulse_max.min(4) as i32 {
            put(9 + i, 1, T_PULSE, if i < self.p.pulse as i32 { PAL_MAGENTA } else { PAL_GREY });
        }
        // boss or foes
        if let Some(b) = &self.boss {
            let nm = boss_short;
            text(&mut put, 19 - nm.len() as i32, 1, nm, PAL_MAGENTA);
            for i in 0..b.max_hp.min(9) {
                put(20 + i, 1, if i < b.hp { T_DIAMOND } else { T_DOT }, if i < b.hp { PAL_MAGENTA } else { PAL_GREY });
            }
        } else if self.phase == Phase::Play {
            let mut s = SBuf::new();
            s.s("FOES ").n(foes);
            let len = s.len as i32;
            text(&mut put, 29 - len, 1, s.as_str(), PAL_GREY);
        }
        for (i, (t, p)) in buf.iter().enumerate() {
            self.hud.put((i % 30) as i32, (i / 30) as i32, *t, *p);
        }
    }

    fn draw_toast(&mut self) {
        if let Some(&(ach, t)) = self.toasts.first() {
            if t == 149 || t == 150 {
                self.hud.fill(0, 19, 30, 1, SOLID_BASE + 6, PAL_WHITE);
                self.hud.put(1, 19, T_STAR, PAL_GOLD);
                {
                    self.hud.print(3, 19, ACHIEVEMENTS[ach].0, PAL_GOLD);
                    let len = ACHIEVEMENTS[ach].0.len() as i32;
                    self.hud.print(4 + len, 19, "UNLOCKED", PAL_WHITE);
                }
            }
        }
    }

    fn draw_phase_overlay(&mut self) {
        match self.phase {
            Phase::Dead => {
                if self.phase_t == 40 {
                    self.hud.band(7, 12);
                    self.hud.opaque = true;
                    self.hud.big_center(8, "DIVIDED", PAL_RED);
                    let mut s = SBuf::new();
                    s.s("REACHED WAVE ").n(self.wave);
                    self.hud.print_center(11, s.as_str(), PAL_WHITE);
                    self.hud.opaque = false;
                }
            }
            Phase::Victory => {
                if self.phase_t == 30 {
                    self.hud.band(6, 11);
                    self.hud.opaque = true;
                    self.hud.big_center(7, "VICTORY", PAL_GOLD);
                    self.hud.print_center(10, "UNITED. FOR NOW.", PAL_CYAN);
                    self.hud.opaque = false;
                }
            }
            Phase::WaveIntro => {
                if self.phase_t == 1 {
                    self.draw_wave_banner();
                }
            }
            Phase::Talk => self.draw_talk(),
            _ => {}
        }
    }

    pub fn draw_wave_banner(&mut self) {
        let boss = self.is_boss_wave();
        let boss_name = self.boss_title();
        let home = self.sector_home();
        let h = &mut self.hud;
        h.clear_rect(0, 3, 30, 16);
        let first_of_sector = self.wave % 5 == 1;
        h.band(if first_of_sector { 3 } else { 6 }, 12);
        h.opaque = true;
        if first_of_sector {
            let mut s = SBuf::new();
            s.s("SECTOR ").n((self.wave - 1) / 5 + 1);
            h.print_center(4, s.as_str(), PAL_GREY);
            h.print_center(5, home, PAL_CYAN);
        }
        if boss {
            h.big_center(7, boss_name, PAL_MAGENTA);
            h.print_center(10, "STITCH A LOOP AROUND", PAL_WHITE);
            h.print_center(11, "THEIR CORE OF CONVICTION", PAL_WHITE);
        } else {
            let mut s = SBuf::new();
            s.s("WAVE ").n(self.wave);
            h.big_center(7, s.as_str(), PAL_WHITE);
            if self.wave == 1 {
                h.print_center(10, "DASH IN A LOOP TO STITCH", PAL_CYAN);
                h.print_center(11, "RIVALS INSIDE ARE PURGED", PAL_WHITE);
            } else if let Some(k) = self.new_kind {
                let mut s = SBuf::new();
                s.s("NEW FOE: ").s(edef(k).name);
                h.print_center(10, s.as_str(), PAL_GOLD);
                h.print_center(11, kind_tip(k), PAL_WHITE);
            }
        }
        h.opaque = false;
    }

    /// Portrait shown on the left of a codec call: the most recent non-player speaker.
    pub fn codec_left(&self) -> u8 {
        let i = self.talk_i;
        if let Some(l) = self.talk[..=i].iter().rev().find(|l| !l.right) {
            return l.portrait;
        }
        self.talk[i..].iter().find(|l| !l.right).map(|l| l.portrait).unwrap_or(story::P_KLEYA)
    }

    fn draw_talk(&mut self) {
        let codec = self.talk[self.talk_i].codec;
        let (col, row0, width, rows) = if codec { (2, 15, 26usize, 4usize) } else { (6, 15, 22usize, 3usize) };
        let left = if codec { self.codec_left() } else { 0 };
        let h = &mut self.hud;
        if self.talk_drawn != self.talk_i {
            let line = &self.talk[self.talk_i];
            let text = line.text.as_bytes();
            let mode_changed = self.talk_drawn == usize::MAX || self.talk_codec_drawn != codec;
            self.talk_drawn = self.talk_i;
            self.talk_codec_drawn = codec;
            self.talk_painted = 0;
            if codec {
                if mode_changed {
                    h.band(3, 19);
                    h.panel(1, 3, 10, 10, PAL_WHITE);
                    h.panel(19, 3, 10, 10, PAL_WHITE);
                    h.panel(0, 13, 30, 7, PAL_SEL);
                    h.opaque = true;
                    h.print(13, 5, "PTT", PAL_GREY);
                    h.print(12, 11, "CODEC", PAL_GREY);
                    h.opaque = false;
                }
                h.opaque = true;
                h.print(12, 7, frequency(left), PAL_CYAN);
                // clear the text area
                for y in 14..19 {
                    h.print(1, y, "                            ", PAL_WHITE);
                }
            } else {
                if mode_changed {
                    h.clear_rect(0, 3, 30, 10);
                }
                h.band(13, 19);
                h.opaque = true;
            }
            let name = core::str::from_utf8(&line.name).unwrap_or("").trim_end();
            h.print(col, 14, "              ", PAL_GOLD);
            h.print(col, 14, name, if line.right { PAL_CYAN } else { PAL_GOLD });
            h.opaque = false;
            // word wrap once per line
            let mut start = 0;
            for r in self.talk_rows.iter_mut() {
                *r = (start, start);
            }
            for r in self.talk_rows.iter_mut().take(rows) {
                while start < text.len() && text[start] == b' ' {
                    start += 1;
                }
                let mut end = (start + width).min(text.len());
                if end < text.len() {
                    if let Some(sp) = text[start..end + 1].iter().rposition(|&c| c == b' ') {
                        if sp > 0 {
                            end = start + sp;
                        }
                    }
                }
                *r = (start, end);
                start = end;
            }
        }
        let text = self.talk[self.talk_i].text.as_bytes();
        let shown = self.talk_shown.min(text.len());
        h.opaque = true;
        for i in self.talk_painted..shown {
            for (k, &(a, b)) in self.talk_rows.iter().enumerate() {
                if i >= a && i < b && text[i] != b' ' {
                    h.put(col + (i - a) as i32, row0 + k as i32, crate::text::char_tile(text[i]) - 1 + OPAQUE_BASE, PAL_WHITE);
                }
            }
        }
        self.talk_painted = shown;
        if codec {
            // signal meter pulses while someone is talking
            let lvl = if shown < text.len() { 2 + ((self.now / 3) % 5) as i32 } else { 1 };
            for k in 0..6 {
                h.put(12 + k, 9, if k < lvl { T_BAR_FULL } else { T_BAR_EMPTY }, PAL_CYAN);
            }
        }
        let done = shown >= text.len();
        let (ax, ay) = if codec { (27, 18) } else { (27, 18) };
        if done && (self.now / 16) % 2 == 0 {
            h.put(ax, ay, T_ARROW_D, PAL_CYAN);
        } else {
            h.put(ax, ay, PANEL_BASE + 4, if codec { PAL_SEL } else { PAL_WHITE });
        }
        h.opaque = false;
    }

    pub fn draw_wave_clear(&mut self) {
        let h = &mut self.hud;
        h.clear_rect(0, 3, 30, 16);
        h.band(6, 12);
        h.opaque = true;
        h.big_center(7, "CLEAR!", PAL_CYAN);
        let mut s = SBuf::new();
        s.s("BONUS +").n(self.wave_bonus);
        h.print_center(10, s.as_str(), PAL_GOLD);
        if !self.damaged_wave {
            h.print_center(11, "FLAWLESS!", PAL_LIME);
        }
        h.opaque = false;
    }

    pub fn draw_draft(&mut self) {
        let h = &mut self.hud;
        h.clear_rect(0, 3, 30, 17);
        h.opaque = true;
        h.print_center(3, " CHOOSE A THREAD ", PAL_GOLD);
        h.opaque = false;
        for k in 0..3 {
            let u = self.draft[k];
            let d = &UPGRADES[u];
            let y = 4 + 5 * k as i32;
            let sel = k == self.draft_sel;
            h.panel(1, y, 28, 5, if sel { PAL_SEL } else { PAL_WHITE });
            h.opaque = true;
            h.print(5, y + 1, d.name, if sel { PAL_GOLD } else { PAL_WHITE });
            if u != U_MEND {
                let lv = self.upg[u] + 1;
                let mut s = SBuf::new();
                if lv == 1 {
                    s.s("NEW");
                } else {
                    s.s("LV").n(lv as u32);
                }
                h.print(27 - s.len as i32, y + 1, s.as_str(), PAL_CYAN);
            }
            h.print(5, y + 2, d.l1, if sel { PAL_WHITE } else { PAL_GREY });
            h.print(5, y + 3, d.l2, if sel { PAL_WHITE } else { PAL_GREY });
            h.opaque = false;
        }
    }

    pub fn draw_pause(&mut self) {
        let h = &mut self.hud;
        h.clear_rect(0, 3, 30, 17);
        h.panel(6, 4, 18, 11, PAL_WHITE);
        h.opaque = true;
        h.print_center(5, "PAUSED", PAL_GOLD);
        let items = ["RESUME", "RESTART", "QUIT"];
        for (i, it) in items.iter().enumerate() {
            let y = 7 + 2 * i as i32;
            h.print(12, y, it, if i == self.pause_sel { PAL_CYAN } else { PAL_GREY });
            if i > 0 {
                h.print(12 + it.len() as i32, y, if i == self.pause_sel && self.pause_confirm { "?" } else { " " }, PAL_RED);
            }
        }
        h.print_center(13, if self.pause_confirm { "CONFIRM WITH A" } else { "              " }, PAL_RED);
        h.opaque = false;
        let owned = self.upg.iter().filter(|&&l| l > 0).count();
        if owned > 0 {
            h.print_center(16, " THREADS ", PAL_GREY);
        }
    }

    fn draw_pause_sprites(&self, frame: &mut GraphicsFrame) {
        Object::new(a::CURSOR.sprite(0))
            .set_pos((8 * 10 - 4, (7 + 2 * self.pause_sel as i32) * 8))
            .set_priority(Priority::P0)
            .show(frame);
        let mut n = 0;
        for u in 0..NUM_UPGRADES {
            if self.upg[u] == 0 {
                continue;
            }
            let x = 8 + (n % 12) * 19;
            let y = 136 + (n / 12) * 14;
            Object::new(a::ICONS.sprite(UPGRADES[u].icon)).set_pos((x as i32, y as i32)).set_priority(Priority::P0).show(frame);
            n += 1;
        }
    }
}
