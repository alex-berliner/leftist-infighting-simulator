//! The arena: a full run of Nova Stitch.
pub mod data;
pub mod entities;
pub mod thread;
mod render;
mod update;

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
    /// Movement/dash style (index into NEEDLES)
    pub needle: usize,
    /// Which rebel cell you lead (index into CELLS)
    pub cell: usize,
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
    Talk,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum TalkNext {
    WaveIntro,
    ResumeClear,
    Victory,
    Finish,
}

#[derive(Clone, Copy)]
pub struct Line {
    pub portrait: u8,
    pub name: [u8; 14],
    pub text: &'static str,
}

pub fn name14(s: &[u8]) -> [u8; 14] {
    let mut n = [b' '; 14];
    for (i, &c) in s.iter().take(14).enumerate() {
        n[i] = c;
    }
    n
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
    pub pause_confirm: bool,
    pub outcome: Option<Outcome>,
    pub white_flash: u32,
    pub wave_bonus: u32,
    pub last_hud: (u32, u32, i32, u8, u32),
    pub perf_max: u32,
    pub god: bool,
    pub rivals: [usize; 3],
    pub custom_name: [u8; 12],
    pub talk: Vec<Line>,
    pub talk_i: usize,
    pub talk_shown: usize,
    pub talk_next: TalkNext,
    pub talk_drawn: usize,
    pub talk_prev: Phase,
    pub talk_painted: usize,
    pub rebuild_stage: u8,
    pub rebuild_edge: usize,
    pub talk_rows: [(usize, usize); 3],
    pub dbg_flash: u32,
    pub dbg_stitch: [u32; 5],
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
        let cell = &CELLS[cfg.cell];
        let hearts = (DIFFICULTIES[cfg.difficulty].2 + n.hearts + cell.hearts).max(1);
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
            pause_confirm: false,
            outcome: None,
            white_flash: 0,
            wave_bonus: 0,
            last_hud: (u32::MAX, 0, 0, 0, 0),
            perf_max: 0,
            god: false,
            rivals: [0, 1, 2],
            custom_name: [b' '; 12],
            talk: Vec::new(),
            talk_i: 0,
            talk_shown: 0,
            talk_next: TalkNext::WaveIntro,
            talk_drawn: usize::MAX,
            talk_prev: Phase::WaveIntro,
            talk_painted: 0,
            rebuild_stage: 0,
            rebuild_edge: 0,
            talk_rows: [(0, 0); 3],
            dbg_flash: 0,
            dbg_stitch: [0; 5],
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
        g.custom_name = save.custom_name;
        // three rival cells for this run (never your own), then the ISB
        let mut pool: Vec<usize> = (0..CUSTOM_CELL).filter(|&c| c != cfg.cell).collect();
        for k in 0..3 {
            let i = g.rng.range(pool.len() as u32) as usize;
            g.rivals[k] = pool.remove(i);
        }
        if let Some(u) = cell.start_upgrade {
            g.apply_upgrade(u);
        }
        g
    }

    /// The rival cell for a 0-based sector count; None = the ISB.
    pub fn sector_rival(&self, k: u32) -> Option<usize> {
        if k % 4 == 3 { None } else { Some(self.rivals[((k - k / 4) % 3) as usize]) }
    }

    pub fn wave_sector_k(&self) -> u32 {
        (self.wave.max(1) - 1) / 5
    }

    pub fn sector_home(&self) -> &'static str {
        match self.sector_rival(self.wave_sector_k()) {
            Some(c) => CELLS[c].home,
            None => ISB_HOME,
        }
    }

    pub fn boss_title(&self) -> &'static str {
        match self.sector_rival(self.wave_sector_k()) {
            Some(c) => CELLS[c].leader,
            None => "DEDRA MEERO",
        }
    }

    pub fn boss_short(&self) -> &'static str {
        match self.sector_rival(self.wave_sector_k()) {
            Some(c) => CELLS[c].short,
            None => "MEERO",
        }
    }

    fn me_line(&self, text: &'static str) -> Line {
        let c = &CELLS[self.cfg.cell];
        let name = if self.cfg.cell == CUSTOM_CELL { self.custom_name_trim() } else { name14(c.leader.as_bytes()) };
        Line { portrait: c.portrait, name, text }
    }

    fn custom_name_trim(&self) -> [u8; 14] {
        name14(&self.custom_name)
    }

    fn rival_line(&self, k: u32, defeat: bool) -> Line {
        match self.sector_rival(k) {
            Some(c) => Line { portrait: CELLS[c].portrait, name: name14(CELLS[c].leader.as_bytes()), text: if defeat { CELLS[c].defeat } else { CELLS[c].taunt } },
            None => Line { portrait: P_DEDRA, name: name14(b"DEDRA MEERO"), text: if defeat { ISB_DEFEAT } else { ISB_TAUNT } },
        }
    }

    pub fn start_talk(&mut self, lines: Vec<Line>, next: TalkNext) {
        if lines.is_empty() {
            return;
        }
        self.talk = lines;
        self.talk_i = 0;
        self.talk_shown = 0;
        self.talk_next = next;
        self.talk_drawn = usize::MAX;
        self.talk_prev = self.phase;
        self.hud.clear_rect(0, 3, 30, 17);
        self.phase = Phase::Talk;
        self.phase_t = 0;
    }

    /// Lines shown when a new sector begins: your intro on the first, the rival's taunt and your retort.
    pub fn sector_talk(&self) -> Vec<Line> {
        let mut v = Vec::new();
        if self.wave == 1 {
            let c = &CELLS[self.cfg.cell];
            v.push(self.me_line(c.intro[0]));
            v.push(self.me_line(c.intro[1]));
        }
        v.push(self.rival_line(self.wave_sector_k(), false));
        v.push(self.me_line(CELLS[self.cfg.cell].retort));
        v
    }

    pub fn ending_talk(&self) -> Vec<Line> {
        let quitter = if self.cfg.cell == 0 { (P_LUTHEN, "LUTHEN RAEL") } else { (P_SAW, "SAW GERRERA") };
        alloc::vec![
            self.me_line("EVERY CELL. ONE REBELLION. WE ACTUALLY DID IT."),
            Line { portrait: P_SYRIL, name: name14(b"SYRIL KARN"), text: "ISB NOTE: THE REBELS AGREE ON ONE THING. THEY HATE EACH OTHER." },
            self.me_line("...WAIT. WHO CALLED A VOTE ON THE NAME?"),
            Line { portrait: quitter.0, name: name14(quitter.1.as_bytes()), text: "I DID. I AM LEAVING. I AM STARTING MY OWN CELL." },
        ]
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
        if ctx.pressed(Button::Start) && matches!(self.phase, Phase::Play | Phase::WaveIntro) {
            self.paused = true;
            self.pause_sel = 0;
            self.pause_confirm = false;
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
        if d != 0 {
            self.pause_confirm = false;
        }
        let resume = ctx.pressed(Button::Start) || ctx.pressed(Button::B) || (ctx.pressed(Button::A) && self.pause_sel == 0);
        if ctx.pressed(Button::A) && self.pause_sel != 0 && !self.pause_confirm {
            // restart / quit ask once more
            self.pause_confirm = true;
            ctx.audio.play(Sfx::MenuMove);
            self.draw_pause();
            return;
        }
        if resume {
            self.pause_confirm = false;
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
        // release sprites from the previous wave (e.g. the last boss's frames) from VRAM
        self.spr_cache.clear();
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
        if self.wave % 5 == 1 {
            let lines = self.sector_talk();
            self.start_talk(lines, TalkNext::WaveIntro);
        }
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
