//! The arena: a full run of Nova Stitch.
pub mod data;
pub mod entities;
pub mod thread;
mod render;
mod update;
pub use render::needle_tag as render_needle_tag;

use alloc::vec::Vec;

use agb::{
    display::Priority,
    fixnum::num,
    input::Button,
};

use crate::audio::{Music, Sfx};
use crate::engine::{Ctx, F, Rng};
use crate::save::*;
use crate::text::Text;
use data::*;
use entities::*;
use thread::{Canvas, Thread};

#[derive(Clone, Copy)]
pub struct Config {
    pub mode: usize,
    pub needle: usize,
    pub difficulty: usize,
    pub seed: u32,
}

#[derive(Clone, Copy, Default)]
pub struct RunResult {
    pub score: u32,
    pub wave: u32,
    pub cleared: bool,
    pub best_stitch: u32,
    pub max_combo: u32,
    pub kills: u32,
    pub frames: u32,
    pub mode: usize,
    pub needle: usize,
    pub difficulty: usize,
    pub new_ach: u16,
    pub knots: u32,
}

pub enum Outcome {
    Finished(RunResult),
    Restart,
    Quit,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    WaveIntro,
    Play,
    WaveClear,
    Draft,
    SectorChange,
    Dead,
    Victory,
}

pub struct Player {
    pub x: F,
    pub y: F,
    pub fx: F,
    pub fy: F,
    pub angle: F,
    pub hp: i32,
    pub max_hp: i32,
    pub invuln: u32,
    pub dash_t: i32,
    pub dash_vx: F,
    pub dash_vy: F,
    pub dash_cd: i32,
    pub dash_id: u16,
    pub charges: u8,
    pub pulse: u8,
    pub pulse_max: u8,
    pub squash: u8,
    pub hurt_flash: u8,
}

pub struct Game {
    pub cfg: Config,
    pub rng: Rng,
    pub now: u32,
    pub hud: Text,
    pub canvas: Canvas,
    pub thread: Thread,
    pub p: Player,
    pub enemies: Vec<Enemy>,
    pub bullets: Vec<Bullet>,
    pub hazards: Vec<Hazard>,
    pub pickups: Vec<Pickup>,
    pub sparks: Vec<Spark>,
    pub popups: Vec<Popup>,
    pub rings: Vec<Ring>,
    pub boss: Option<Boss>,
    pub upg: [u8; NUM_UPGRADES],
    pub score: u32,
    pub combo: u32,
    pub combo_timer: u32,
    pub max_combo: u32,
    pub best_stitch: u32,
    pub kills: u32,
    pub knots: u32,
    pub wave: u32,
    pub sector: usize,
    pub spawn_queue: Vec<Kind>,
    pub spawn_timer: i32,
    pub new_kind: Option<Kind>,
    pub phase: Phase,
    pub phase_t: u32,
    pub shake: i32,
    pub hitstop: u32,
    pub flash_t: u32,
    pub field: Option<(Vec<(i32, i32)>, u32)>,
    pub field_tick: u32,
    pub hud_dirty: bool,
    pub damaged_wave: bool,
    pub damaged_boss: bool,
    pub toasts: Vec<(usize, u32)>,
    pub new_ach: u16,
    pub draft: [usize; 3],
    pub draft_sel: usize,
    pub draft_repeat: u32,
    pub paused: bool,
    pub pause_sel: usize,
    pub pause_repeat: u32,
    pub outcome: Option<Outcome>,
    pub white_flash: u32,
    pub wave_bonus: u32,
    pub last_hud: (u32, u32, i32, u8, u32),
    pub perf_max: u32,
    pub god: bool,
    pub dbg_flash: u32,
    pub dbg_play: [u32; 7],
    pub spr_cache: render::SprCache,
    pub pending_fill: Option<(Vec<(i32, i32)>, i32)>,
    pub bot_step: u32,
    pub bot_wait: u32,
    pub bot_t: u32,
    pub bot_target: (i32, i32, i32),
    pub perf_marks: [u32; 6],
}

impl Game {
    pub fn new(cfg: Config, save: &SaveData) -> Self {
        let n = &NEEDLES[cfg.needle];
        let hearts = (DIFFICULTIES[cfg.difficulty].2 + n.hearts).max(1);
        let _ = save;
        let mut g = Game {
            cfg,
            rng: Rng::new(cfg.seed),
            now: 0,
            hud: Text::new(Priority::P0),
            canvas: Canvas::new(),
            thread: Thread::new(),
            p: Player {
                x: num!(120.),
                y: num!(92.),
                fx: num!(1.),
                fy: num!(0.),
                angle: num!(0.),
                hp: hearts,
                max_hp: hearts,
                invuln: 0,
                dash_t: 0,
                dash_vx: num!(0.),
                dash_vy: num!(0.),
                dash_cd: 0,
                dash_id: 0,
                charges: n.charges,
                pulse: 1,
                pulse_max: 1,
                squash: 0,
                hurt_flash: 0,
            },
            enemies: Vec::with_capacity(32),
            bullets: Vec::with_capacity(32),
            hazards: Vec::with_capacity(24),
            pickups: Vec::with_capacity(8),
            sparks: Vec::with_capacity(48),
            popups: Vec::with_capacity(6),
            rings: Vec::with_capacity(4),
            boss: None,
            upg: [0; NUM_UPGRADES],
            score: 0,
            combo: 1,
            combo_timer: 0,
            max_combo: 1,
            best_stitch: 0,
            kills: 0,
            knots: 0,
            wave: 1,
            sector: 0,
            spawn_queue: Vec::with_capacity(64),
            spawn_timer: 0,
            new_kind: None,
            phase: Phase::WaveIntro,
            phase_t: 0,
            shake: 0,
            hitstop: 0,
            flash_t: 0,
            field: None,
            field_tick: 0,
            hud_dirty: true,
            damaged_wave: false,
            damaged_boss: false,
            toasts: Vec::new(),
            new_ach: 0,
            draft: [0, 1, 2],
            draft_sel: 0,
            draft_repeat: 0,
            paused: false,
            pause_sel: 0,
            pause_repeat: 0,
            outcome: None,
            white_flash: 0,
            wave_bonus: 0,
            last_hud: (u32::MAX, 0, 0, 0, 0),
            perf_max: 0,
            god: false,
            dbg_flash: 0,
            dbg_play: [0; 7],
            spr_cache: render::SprCache::new(),
            pending_fill: None,
            bot_step: 0,
            bot_wait: 0,
            bot_t: 0,
            bot_target: (120, 88, 40),
            perf_marks: [0; 6],
        };
        g.hud.clear();
        g
    }

    pub fn is_endless(&self) -> bool {
        self.cfg.mode == MODE_ENDLESS
    }

    pub fn is_boss_wave(&self) -> bool {
        self.wave % 5 == 0
    }

    pub fn sector_for_wave(&self, w: u32) -> usize {
        (((w.max(1) - 1) / 5) % 4) as usize
    }

    pub fn result(&self, cleared: bool) -> RunResult {
        RunResult {
            score: self.score,
            wave: self.wave,
            cleared,
            best_stitch: self.best_stitch,
            max_combo: self.max_combo,
            kills: self.kills,
            frames: self.now,
            mode: self.cfg.mode,
            needle: self.cfg.needle,
            difficulty: self.cfg.difficulty,
            new_ach: self.new_ach,
            knots: self.knots,
        }
    }

    /// Unlock an achievement (saved at the end of the run).
    pub fn achieve(&mut self, ctx: &mut Ctx, a: usize) {
        if ctx.save.has_ach(a) || self.new_ach & (1 << a) != 0 {
            return;
        }
        self.new_ach |= 1 << a;
        ctx.save.data.achievements |= 1 << a;
        self.toasts.push((a, 150));
        ctx.audio.play(Sfx::Achieve);
    }
}

/// Run one game until it ends.
pub fn play(ctx: &mut Ctx, cfg: Config) -> Outcome {
    #[cfg(feature = "cheats")]
    unsafe {
        // timer 3, prescaler 64 => 4389 ticks per frame
        (0x0400_010E as *mut u16).write_volatile(0);
        (0x0400_010E as *mut u16).write_volatile(0x0081);
    }
    let mut g = Game::new(cfg, &ctx.save.data);
    #[cfg(feature = "cheats")]
    {
        use crate::engine::timer3;
        let t0 = timer3();
        g.canvas.core_only(10, 40, 110, 40, 1);
        let t1 = timer3();
        g.canvas.glow_only(10, 60, 110, 60, 2, 1);
        let t2 = timer3();
        g.canvas.dotted(10, 80, 110, 80, 3);
        let t3 = timer3();
        g.canvas.clear();
        let t4 = timer3();
        for _ in 0..100 {
            g.canvas.plot(50, 50, 1);
        }
        let t5 = timer3();
        g.canvas.fill_poly(&[(40, 40), (104, 40), (104, 104), (40, 104)], 15);
        let t6 = timer3();
        g.canvas.clear();
        let t7 = timer3();
        agb::println!("bench fill64 {} clear-after-fill {}", t6.wrapping_sub(t5) & 0xffff, t7.wrapping_sub(t6) & 0xffff);
        let vp = g.canvas.tile_ptr(5);
        let mut ram = alloc::vec![0u32; 8];
        let a0 = timer3();
        thread::bench_writes(vp, 1000);
        let a1 = timer3();
        thread::bench_writes(ram.as_mut_ptr(), 1000);
        let a2 = timer3();
        agb::println!("bench 1000 writes: vram {} ewram {}", a1.wrapping_sub(a0) & 0xffff, a2.wrapping_sub(a1) & 0xffff);
        g.canvas.clear();
        agb::println!("bench(ticks of 64cyc): core100 {} glow100 {} dotted100 {} clear {} plot x100 {}", t1.wrapping_sub(t0) & 0xffff, t2.wrapping_sub(t1) & 0xffff, t3.wrapping_sub(t2) & 0xffff, t4.wrapping_sub(t3) & 0xffff, t5.wrapping_sub(t4) & 0xffff);
        g.canvas.clear();
    }
    ctx.set_sector_palette(0);
    ctx.sky.show_near = true;
    g.enter_wave_intro(ctx);
    ctx.fader.fade_in(1);

    loop {
        ctx.tick();
        #[cfg(feature = "cheats")]
        {
            ctx.perf_start = crate::engine::timer3();
        }
        if g.outcome.is_some() && ctx.fader.done() {
            break;
        }
        g.frame_update(ctx);
        #[cfg(feature = "cheats")]
        {
            ctx.perf_upd = crate::engine::timer3();
        }
        g.render(ctx);
    }

    // persist lifetime stats
    let s = &mut ctx.save.data.stats;
    s.kills += g.kills;
    s.frames = s.frames.saturating_add(g.now);
    s.knots += g.knots;
    if g.best_stitch > s.best_stitch {
        s.best_stitch = g.best_stitch;
    }
    if g.max_combo > s.best_combo {
        s.best_combo = g.max_combo;
    }
    s.waves += g.wave.saturating_sub(1);
    s.runs += 1;
    ctx.save.write();

    g.outcome.take().unwrap_or(Outcome::Quit)
}

impl Game {
    fn frame_update(&mut self, ctx: &mut Ctx) {
        if self.outcome.is_some() {
            return;
        }
        if self.paused {
            self.update_pause(ctx);
            return;
        }
        #[cfg(feature = "cheats")]
        self.cheats(ctx);
        if ctx.pressed(Button::Start) && matches!(self.phase, Phase::Play | Phase::WaveIntro | Phase::WaveClear) {
            self.paused = true;
            self.pause_sel = 0;
            ctx.audio.play(Sfx::MenuOk);
            self.draw_pause();
            return;
        }
        self.update(ctx);
    }

    #[cfg(feature = "cheats")]
    fn cheats(&mut self, ctx: &mut Ctx) {
        if !ctx.input.is_pressed(Button::Select) {
            return;
        }
        if ctx.pressed(Button::L) && self.phase == Phase::Play {
            for i in 0..self.enemies.len() {
                self.hurt_enemy(ctx, i, 99);
            }
            self.spawn_queue.clear();
            if let Some(b) = &mut self.boss {
                if b.dying == 0 {
                    b.hp = 0;
                    b.intro = 0;
                }
            }
            if self.boss.as_ref().map(|b| b.hp == 0 && b.dying == 0).unwrap_or(false) {
                self.boss_defeated_pub(ctx);
            }
        }
        if ctx.pressed(Button::Down) && self.phase == Phase::Play {
            self.p.invuln = 0;
            self.p.hp = 1;
            self.hurt_player(ctx);
        }
        if ctx.pressed(Button::R) {
            self.god = !self.god;
            self.p.hp = self.p.max_hp;
            self.hud_dirty = true;
        }
        if ctx.pressed(Button::Up) && self.phase == Phase::WaveIntro {
            self.wave = (self.wave / 5 + 1) * 5;
            self.sector = self.sector_for_wave(self.wave);
            ctx.set_sector_palette(self.sector);
            self.enter_wave_intro(ctx);
        }
    }

    fn update_pause(&mut self, ctx: &mut Ctx) {
        let d = ctx.nav_y(&mut self.pause_repeat);
        if d != 0 {
            self.pause_sel = ((self.pause_sel as i32 + d + 3) % 3) as usize;
            ctx.audio.play(Sfx::MenuMove);
            self.draw_pause();
        }
        let resume = ctx.pressed(Button::Start) || ctx.pressed(Button::B) || (ctx.pressed(Button::A) && self.pause_sel == 0);
        if resume {
            self.paused = false;
            self.hud.clear_rect(0, 3, 30, 17);
            self.hud_dirty = true;
            self.redraw_phase_text();
            ctx.audio.play(Sfx::MenuBack);
        } else if ctx.pressed(Button::A) {
            ctx.audio.play(Sfx::MenuOk);
            self.outcome = Some(if self.pause_sel == 1 { Outcome::Restart } else { Outcome::Quit });
            ctx.fader.fade_out(1);
            ctx.audio.music(Music::None);
        }
    }

    pub fn enter_wave_intro(&mut self, ctx: &mut Ctx) {
        self.phase = Phase::WaveIntro;
        self.phase_t = 0;
        self.damaged_wave = false;
        let sec = self.sector_for_wave(self.wave);
        if sec != self.sector || self.wave == 1 {
            self.sector = sec;
        }
        self.new_kind = None;
        if !self.is_endless() || self.wave <= 20 {
            for k in SPAWNABLE {
                if edef(k).intro == self.wave {
                    self.new_kind = Some(k);
                }
            }
        }
        let music = if self.is_boss_wave() {
            Music::Boss
        } else if self.sector % 4 < 2 {
            Music::SectorA
        } else {
            Music::SectorB
        };
        if ctx.audio.current_music() != music {
            ctx.audio.music(music);
        }
        // a heart drop every 4th wave
        if self.wave % 4 == 0 {
            let x = self.rng.range_i(40, 200);
            let y = self.rng.range_i(40, 140);
            self.pickups.push(Pickup { kind: PickupKind::Heart, x: F::new(x), y: F::new(y), life: 900 });
        }
        self.redraw_phase_text();
        self.hud_dirty = true;
    }

    pub fn redraw_phase_text(&mut self) {
        self.hud.clear_rect(0, 3, 30, 17);
        match self.phase {
            Phase::WaveIntro => self.draw_wave_banner(),
            Phase::Draft => self.draw_draft(),
            _ => {}
        }
    }

    pub fn score_mult(&self) -> u32 {
        // percentage
        let mut m = 100 + 25 * self.upg[U_BOUNTY] as u32;
        if self.cfg.difficulty == 2 {
            m = m * 3 / 2;
        }
        m
    }

    pub fn add_score(&mut self, base: u32) -> u32 {
        let v = base * self.score_mult() / 100;
        self.score = self.score.saturating_add(v);
        self.hud_dirty = true;
        v
    }
}
