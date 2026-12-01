//! Gameplay simulation.
use alloc::vec::Vec;

use agb::{
    fixnum::num,
    input::Button,
};

use super::*;
use crate::engine::approx_dist;
use thread::{dist2_point_seg, point_in_poly, C_FLASH};

const ARENA_L: i32 = 5;
const ARENA_R: i32 = 235;
const ARENA_T: i32 = 27;
const ARENA_B: i32 = 155;

const DIAG: F = F::from_raw(181); // ~0.7071

fn clampf(v: F, lo: i32, hi: i32) -> F {
    if v < F::new(lo) {
        F::new(lo)
    } else if v > F::new(hi) {
        F::new(hi)
    } else {
        v
    }
}

/// Normalise a direction approximately and scale it.
fn toward(dx: F, dy: F, speed: F) -> (F, F) {
    let dxi = dx.floor();
    let dyi = dy.floor();
    let d = approx_dist(dxi, dyi).max(1);
    (dx * speed / d, dy * speed / d)
}

impl Game {
    pub fn update(&mut self, ctx: &mut Ctx) {
        // timers that run even during hit-stop
        if self.shake > 0 {
            self.shake -= 1;
        }
        for t in self.toasts.iter_mut() {
            t.1 = t.1.saturating_sub(1);
        }
        if let Some(t) = self.toasts.first() {
            if t.1 == 0 {
                self.toasts.remove(0);
                self.hud.clear_rect(0, 19, 30, 1);
            }
        }
        if self.white_flash > 0 {
            self.white_flash -= 1;
        }
        #[cfg(feature = "cheats")]
        let t0 = crate::engine::timer3();
        self.update_flash(ctx);
        #[cfg(feature = "cheats")]
        {
            let d = crate::engine::timer3().wrapping_sub(t0) & 0xffff;
            self.dbg_flash = d;
            self.dbg_play = [0; 7];
        }

        if self.hitstop > 0 {
            self.hitstop -= 1;
            return;
        }
        self.now += 1;
        self.phase_t += 1;

        match self.phase {
            Phase::WaveIntro => {
                self.update_player(ctx, true);
                self.update_effects();
                if self.phase_t == 30 || self.phase_t == 60 {
                    ctx.audio.play(Sfx::Beep);
                }
                if self.phase_t >= 90 {
                    ctx.audio.play(Sfx::Go);
                    self.start_wave(ctx);
                }
            }
            Phase::Play => {
                #[cfg(feature = "cheats")]
                let mut tm = [0u32; 8];
                #[cfg(feature = "cheats")]
                let mut last = crate::engine::timer3();
                macro_rules! mark {
                    ($i:expr) => {
                        #[cfg(feature = "cheats")]
                        {
                            let now = crate::engine::timer3();
                            tm[$i] = now.wrapping_sub(last) & 0xffff;
                            last = now;
                        }
                    };
                }
                self.update_player(ctx, true);
                mark!(0);
                self.update_spawning(ctx);
                mark!(1);
                self.update_enemies(ctx);
                mark!(2);
                self.update_boss(ctx);
                self.update_bullets(ctx);
                mark!(3);
                self.update_pickups(ctx);
                mark!(4);
                self.update_effects();
                mark!(5);
                self.update_combo();
                self.update_field();
                mark!(6);
                #[cfg(feature = "cheats")]
                {
                    self.dbg_play = [tm[0], tm[1], tm[2], tm[3], tm[4], tm[5], tm[6]];
                }
                if self.p.hp <= 0 {
                    #[cfg(feature = "cheats")]
                    agb::println!("DIED wave {} now={} score={} boss={}", self.wave, self.now, self.score, self.boss.is_some());
                    self.phase = Phase::Dead;
                    self.phase_t = 0;
                    ctx.audio.music(Music::None);
                    ctx.audio.play(Sfx::GameOver);
                } else if self.spawn_queue.is_empty() && self.enemies.is_empty() && self.boss.is_none() {
                    self.wave_cleared(ctx);
                }
            }
            Phase::WaveClear => {
                self.update_player(ctx, true);
                self.update_pickups(ctx);
                self.update_effects();
                if self.phase_t >= 30 && self.phase_t < 110 && ctx.pressed(Button::Start) {
                    self.phase_t = 110;
                }
                if self.phase_t >= 110 {
                    let run_done = !self.is_endless() && self.wave >= RUN_WAVES;
                    if run_done {
                        ctx.audio.music(Music::Results);
                        self.hud.clear_rect(0, 3, 30, 17);
                        let lines = self.ending_talk();
                        self.start_talk(lines, TalkNext::Victory);
                    } else {
                        self.enter_draft(ctx);
                    }
                }
            }
            Phase::Draft => {
                self.update_effects();
                self.update_draft(ctx);
            }
            Phase::Talk => {
                self.update_effects();
                self.update_talk(ctx);
            }
            Phase::SectorChange => {
                self.update_player(ctx, true);
                self.update_effects();
                if self.phase_t == 40 {
                    ctx.set_sector_palette(self.sector);
                }
                if self.phase_t < 40 {
                    ctx.fader.level = (self.phase_t as i32 * 16 / 40).min(12);
                    ctx.fader.target = ctx.fader.level;
                } else if self.phase_t < 80 {
                    ctx.fader.level = (12 - (self.phase_t as i32 - 40) * 12 / 40).max(0);
                    ctx.fader.target = ctx.fader.level;
                }
                if self.phase_t >= 80 {
                    ctx.fader.level = 0;
                    ctx.fader.target = 0;
                    self.enter_wave_intro(ctx);
                }
            }
            Phase::Dead => {
                self.update_effects();
                if self.phase_t % 6 == 0 && self.phase_t < 60 {
                    let (x, y) = (self.p.x, self.p.y);
                    self.burst(x, y, SPARK_CYAN, 6);
                }
                if self.phase_t == 150 {
                    self.hud.clear_rect(0, 3, 30, 17);
                    let lines = self.death_talk();
                    self.start_talk(lines, TalkNext::Finish);
                }
            }
            Phase::Victory => {
                self.update_player(ctx, false);
                self.update_effects();
                if self.phase_t % 10 == 0 && self.phase_t < 160 {
                    let x = F::new(self.rng.range_i(20, 220));
                    let y = F::new(self.rng.range_i(30, 150));
                    let c = (self.rng.range(8)) as u8;
                    self.burst(x, y, c, 8);
                    self.rings.push(Ring { x: x.floor(), y: y.floor(), t: 0 });
                }
                if self.phase_t == 240 {
                    self.outcome = Some(Outcome::Finished(self.result(true)));
                    ctx.fader.fade_out(1);
                }
            }
        }
    }

    // ------------------------------------------------------------------- talk
    fn update_talk(&mut self, ctx: &mut Ctx) {
        if self.talk[self.talk_i].codec && self.talk_i == 0 && (self.phase_t == 1 || self.phase_t == 9) {
            ctx.audio.play(Sfx::Beep);
        }
        let len = self.talk[self.talk_i].text.len();
        if self.talk_shown < len {
            self.talk_shown = (self.talk_shown + 2).min(len);
            if self.phase_t % 6 == 0 {
                ctx.audio.play_pitched(Sfx::MenuMove, 200 + (self.talk[self.talk_i].portrait as u16) * 12);
            }
        }
        if self.phase_t < 8 {
            return;
        }
        let skip = ctx.pressed(Button::Start) || (cfg!(feature = "bot") && self.phase_t > 30);
        if ctx.pressed(Button::A) || ctx.pressed(Button::B) || skip {
            if self.talk_shown < len && !skip {
                self.talk_shown = len;
            } else if self.talk_i + 1 < self.talk.len() && !skip {
                self.talk_i += 1;
                self.talk_shown = 0;
                ctx.audio.play(Sfx::MenuOk);
            } else {
                self.end_talk(ctx);
            }
        }
    }

    fn end_talk(&mut self, ctx: &mut Ctx) {
        self.hud.clear_rect(0, 3, 30, 17);
        self.talk_drawn = usize::MAX;
        self.phase_t = 0;
        match self.talk_next {
            TalkNext::WaveIntro => {
                self.phase = Phase::WaveIntro;
                self.redraw_phase_text();
            }
            TalkNext::ResumeClear => {
                self.phase = Phase::WaveClear;
                self.draw_wave_clear();
            }
            TalkNext::Victory => {
                self.phase = Phase::Victory;
            }
            TalkNext::Finish => {
                self.phase = Phase::Dead;
                self.phase_t = 151;
                self.outcome = Some(Outcome::Finished(self.result(false)));
                ctx.fader.fade_out(1);
            }
        }
        self.hud_dirty = true;
    }

    // ------------------------------------------------------------------ waves
    fn start_wave(&mut self, ctx: &mut Ctx) {
        self.phase = Phase::Play;
        self.phase_t = 0;
        self.hud.clear_rect(0, 3, 30, 17);
        let w = self.wave as i32;
        let mut budget = 6 + 3 * (w - 1);
        if self.is_boss_wave() {
            budget /= 3;
            let level = self.wave / 5;
            let hp = if level <= 1 { 2 } else { 2 + level as i32 };
            self.boss = Some(Boss {
                x: num!(120.),
                y: num!(-40.),
                t: 0,
                hp,
                max_hp: hp,
                angle: num!(0.),
                plates: (2 + level as usize).min(8),
                flash: 0,
                invuln: 0,
                attack_t: 240,
                summon_t: 360,
                dying: 0,
                intro: 90,
                level,
                next_anchor: None,
            });
            self.damaged_boss = false;
            ctx.audio.play(Sfx::Roar);
            self.shake = 30;
        }
        let avail: Vec<Kind> = SPAWNABLE.iter().copied().filter(|k| edef(*k).intro <= self.wave).collect();
        self.spawn_queue.clear();
        if let Some(k) = self.new_kind {
            self.spawn_queue.push(k);
            self.spawn_queue.push(k);
            budget -= 2 * edef(k).cost;
        }
        let mut guard = 0;
        while budget > 0 && guard < 200 {
            guard += 1;
            // weight toward cheaper kinds slightly but allow variety
            let k = avail[self.rng.range(avail.len() as u32) as usize];
            let c = edef(k).cost;
            if c <= budget || (budget > 0 && k == Kind::Drifter) {
                self.spawn_queue.push(k);
                budget -= c;
            }
        }
        // shuffle (Fisher-Yates) but keep introduced kind early
        let start = if self.new_kind.is_some() { 2 } else { 0 };
        let n = self.spawn_queue.len();
        if n > start + 1 {
            for i in (start + 1..n).rev() {
                let j = start + self.rng.range((i - start + 1) as u32) as usize;
                self.spawn_queue.swap(i, j);
            }
        }
        self.spawn_timer = 0;
        self.hud_dirty = true;
    }

    fn max_alive(&self) -> usize {
        (8 + self.wave as usize / 2).min(22)
    }

    fn update_spawning(&mut self, ctx: &mut Ctx) {
        if self.spawn_queue.is_empty() {
            return;
        }
        if let Some(b) = &self.boss {
            if b.intro > 0 {
                return;
            }
        }
        self.spawn_timer -= 1;
        let alive = self.enemies.len();
        if (self.spawn_timer <= 0 || alive < 2) && alive < self.max_alive() {
            let group = 2 + self.rng.range(2) as usize;
            for _ in 0..group {
                if let Some(k) = self.spawn_queue.pop() {
                    self.spawn_enemy(k, None);
                }
            }
            ctx.audio.play(Sfx::Spawn);
            self.spawn_timer = (170 - 4 * self.wave as i32).max(80);
        }
    }

    pub fn spawn_enemy(&mut self, k: Kind, at: Option<(F, F)>) {
        let (x, y) = match at {
            Some(p) => p,
            None => {
                let mut best = (F::new(30), F::new(40));
                for _ in 0..12 {
                    let x = F::new(self.rng.range_i(16, 224));
                    let y = F::new(self.rng.range_i(32, 148));
                    best = (x, y);
                    let d = approx_dist((x - self.p.x).floor(), (y - self.p.y).floor());
                    if d > 64 {
                        break;
                    }
                }
                best
            }
        };
        let def = edef(k);
        let mut hp = def.hp;
        if self.is_endless() && self.wave > 20 {
            hp += ((self.wave - 20) / 8) as i16;
        }
        let seed = self.rng.next() as u8;
        self.enemies.push(Enemy {
            kind: k,
            x,
            y,
            vx: num!(0.),
            vy: num!(0.),
            hp,
            t: self.rng.range(60),
            flash: 0,
            state: 0,
            dash_hit: 0,
            burn_cd: 0,
            slow: 0,
            spawn: if at.is_some() { 0 } else { 40 },
            seed,
            angle: num!(0.),
            dead: false,
        });
    }

    fn wave_cleared(&mut self, ctx: &mut Ctx) {
        #[cfg(feature = "cheats")]
        agb::println!("wave {} cleared at now={} hp={}/{} score={}", self.wave, self.now, self.p.hp, self.p.max_hp, self.score);
        self.phase = Phase::WaveClear;
        self.phase_t = 0;
        let mut bonus = 250 * self.wave;
        if !self.damaged_wave {
            bonus += 500 + 100 * self.wave;
        }
        self.wave_bonus = self.add_score(bonus);
        if self.is_boss_wave() {
            ctx.audio.music(Music::Clear);
        } else {
            ctx.audio.play(Sfx::Clear);
        }
        ctx.save.data.stats.waves += 0;
        // clear leftover hazards and bullets
        for b in core::mem::take(&mut self.bullets) {
            self.burst(b.x, b.y, SPARK_ORANGE, 1);
        }
        self.hazards.clear();
        self.draw_wave_clear();
        if self.is_boss_wave() {
            let lines = self.boss_defeat_talk();
            self.start_talk(lines, TalkNext::ResumeClear);
        }
        if self.sector_for_wave(self.wave + 1) >= 2 && !self.is_endless() {
            self.achieve(ctx, ACH_SECTOR3);
        }

        if self.is_endless() && self.wave + 1 >= 25 {
            self.achieve(ctx, ACH_ENDLESS);
        }
    }

    fn enter_draft(&mut self, ctx: &mut Ctx) {
        self.phase = Phase::Draft;
        self.phase_t = 0;
        if self.is_boss_wave() {
            let next = self.sector_for_wave(self.wave + 1);
            ctx.audio.music(if next % 4 < 2 { Music::SectorA } else { Music::SectorB });
        }
        self.draft_sel = 1;
        // pick three distinct upgrades that are not maxed
        let mut pool: Vec<usize> = (0..NUM_UPGRADES)
            .filter(|&u| u != U_MEND && self.upg[u] < UPGRADES[u].max)
            .collect();
        let mut picks = [usize::MAX; 3];
        let mut slot = 0;
        if self.p.hp < self.p.max_hp && self.rng.range(100) < 45 {
            picks[0] = U_MEND;
            slot = 1;
        }
        while slot < 3 && !pool.is_empty() {
            let i = self.rng.range(pool.len() as u32) as usize;
            picks[slot] = pool.remove(i);
            slot += 1;
        }
        while slot < 3 {
            picks[slot] = U_MEND;
            slot += 1;
        }
        self.draft = picks;
        ctx.audio.play(Sfx::Card);
        self.hud.clear_rect(0, 3, 30, 17);
        self.draw_draft();
    }

    fn update_draft(&mut self, ctx: &mut Ctx) {
        if self.phase_t < 20 {
            return;
        }
        #[cfg(feature = "bot")]
        if self.phase_t == 40 {
            self.draft_sel = self.rng.range(3) as usize;
            let u = self.draft[self.draft_sel];
            agb::println!("bot picks {}", UPGRADES[u].name);
            self.apply_upgrade(u);
            self.hud.clear_rect(0, 3, 30, 17);
            let was_boss = self.is_boss_wave();
            self.wave += 1;
            self.hud_dirty = true;
            if was_boss {
                self.sector = self.sector_for_wave(self.wave);
                self.phase = Phase::SectorChange;
                self.phase_t = 0;
            } else {
                self.enter_wave_intro(ctx);
            }
            return;
        }
        let d = ctx.nav_y(&mut self.draft_repeat);
        if d != 0 {
            self.draft_sel = ((self.draft_sel as i32 + d + 3) % 3) as usize;
            ctx.audio.play(Sfx::MenuMove);
            self.draw_draft();
        }
        if ctx.pressed(Button::A) {
            let u = self.draft[self.draft_sel];
            self.apply_upgrade(u);
            ctx.audio.play(Sfx::PowerUp);
            self.hud.clear_rect(0, 3, 30, 17);
            let was_boss = self.is_boss_wave();
            self.wave += 1;
            #[cfg(feature = "cheats")]
            agb::println!("draft pick {} -> wave {}", u, self.wave);
            self.hud_dirty = true;
            let (px, py) = (self.p.x, self.p.y);
            self.burst(px, py, SPARK_GOLD, 10);
            if was_boss {
                self.sector = self.sector_for_wave(self.wave);
                self.phase = Phase::SectorChange;
                self.phase_t = 0;
            } else {
                self.enter_wave_intro(ctx);
            }
        }
    }

    pub fn apply_upgrade(&mut self, u: usize) {
        if u != U_MEND {
            self.upg[u] += 1;
        }
        match u {
            U_PULSE => {
                self.p.pulse_max += 1;
                self.p.pulse = self.p.pulse_max;
            }
            U_HEART => {
                self.p.max_hp += 1;
                self.p.hp = self.p.max_hp;
            }
            U_MEND => {
                self.p.hp = (self.p.hp + 2).min(self.p.max_hp);
            }
            _ => {}
        }
        self.hud_dirty = true;
    }

    // ----------------------------------------------------------------- player
    fn dash_frames(&self) -> i32 {
        let n = &NEEDLES[self.cfg.needle];
        let len = n.dash_len * (10 + 2 * self.upg[U_REACH] as i32) / 10;
        // dash speed is 8 px/frame
        (len / 8).max(3)
    }

    fn update_player(&mut self, ctx: &mut Ctx, control: bool) {
        let n = &NEEDLES[self.cfg.needle];
        if self.p.invuln > 0 {
            self.p.invuln -= 1;
        }
        if self.p.squash > 0 {
            self.p.squash -= 1;
        }
        if self.p.hurt_flash > 0 {
            self.p.hurt_flash -= 1;
        }
        if self.p.dash_cd > 0 && self.p.dash_t == 0 {
            self.p.dash_cd -= 1;
            if self.p.dash_cd == 0 {
                self.p.charges = n.charges;
                // a small glint says the dash is ready again
                for k in 0..4 {
                    let a = F::new(k) / 4 + num!(0.125);
                    self.push_spark(Spark { x: self.p.x, y: self.p.y, vx: a.cos(), vy: a.sin(), life: 8, max: 8, colour: SPARK_WHITE });
                }
            }
        }
        if self.p.hp <= 0 {
            return;
        }
        let input = &ctx.input;
        let mut dx = 0;
        let mut dy = 0;
        if control {
            if input.is_pressed(Button::Left) {
                dx -= 1;
            }
            if input.is_pressed(Button::Right) {
                dx += 1;
            }
            if input.is_pressed(Button::Up) {
                dy -= 1;
            }
            if input.is_pressed(Button::Down) {
                dy += 1;
            }
        }
        let mut press_a = control && input.is_just_pressed(Button::A);
        let mut press_b = control && input.is_just_pressed(Button::B);
        #[cfg(feature = "bot")]
        if control {
            (dx, dy, press_a, press_b) = self.bot();
        }
        if dx != 0 || dy != 0 {
            let (fx, fy) = if dx != 0 && dy != 0 { (DIAG * dx, DIAG * dy) } else { (F::new(dx), F::new(dy)) };
            self.p.fx = fx;
            self.p.fy = fy;
        }
        // rotate visual angle toward facing
        let target = angle_of(self.p.fx, self.p.fy);
        let mut diff = target - self.p.angle;
        while diff > num!(0.5) {
            diff -= num!(1.);
        }
        while diff < num!(-0.5) {
            diff += num!(1.);
        }
        self.p.angle += diff / 3;
        if self.p.angle < num!(0.) {
            self.p.angle += num!(1.);
        }
        if self.p.angle >= num!(1.) {
            self.p.angle -= num!(1.);
        }

        if self.p.dash_t > 0 {
            self.step_dash(ctx);
            return;
        }

        let speed = F::from_raw(n.speed * (100 + 15 * self.upg[U_FLEET] as i32) / 100);
        if dx != 0 || dy != 0 {
            self.p.x = clampf(self.p.x + self.p.fx * speed, ARENA_L, ARENA_R);
            self.p.y = clampf(self.p.y + self.p.fy * speed, ARENA_T, ARENA_B);
        }

        if press_a && self.p.charges > 0 && self.phase != Phase::Dead {
            // start a dash
            self.p.charges -= 1;
            self.p.dash_t = self.dash_frames();
            self.p.dash_vx = self.p.fx * 8;
            self.p.dash_vy = self.p.fy * 8;
            self.p.dash_id = self.p.dash_id.wrapping_add(1);
            self.p.squash = 8;
            self.p.angle = target;
            let (x, y) = (self.p.x.floor(), self.p.y.floor());
            self.thread.start_dash(x, y, self.now);
            ctx.audio.play(Sfx::Dash);
        }
        if press_b {
            self.pulse(ctx);
        }
    }

    #[cfg(feature = "bot")]
    fn bot(&mut self) -> (i32, i32, bool, bool) {
        let px = self.p.x.floor();
        let py = self.p.y.floor();
        let can_dash = self.p.dash_t == 0 && self.p.charges > 0;
        let sgn = |v: i32| if v > 3 { 1 } else if v < -3 { -1 } else { 0 };
        self.bot_t += 1;

        // --- danger: nearest threat (bullets, hazards, enemy bodies, boss parts)
        let mut threat = (999, 0, 0);
        let mut bullet_close = false;
        for b in self.bullets.iter() {
            let d = approx_dist(b.x.floor() - px, b.y.floor() - py);
            if d < 22 {
                bullet_close = true;
            }
            if d < threat.0 {
                threat = (d, b.x.floor(), b.y.floor());
            }
        }
        for h in self.hazards.iter() {
            let d = approx_dist(h.x - px, h.y - py);
            if d < threat.0 {
                threat = (d, h.x, h.y);
            }
        }
        for e in self.enemies.iter() {
            if e.spawn > 0 {
                continue;
            }
            let d = approx_dist(e.x.floor() - px, e.y.floor() - py) - edef(e.kind).radius;
            if d < threat.0 {
                threat = (d, e.x.floor(), e.y.floor());
            }
        }
        if let Some(b) = &self.boss {
            if b.dying == 0 {
                let d = approx_dist(b.x.floor() - px, b.y.floor() - py) - 22;
                if d < threat.0 {
                    threat = (d, b.x.floor(), b.y.floor());
                }
                for k in 0..b.plates {
                    let (x, y) = plate_pos(b, k);
                    let d = approx_dist(x - px, y - py) - 14;
                    if d < threat.0 {
                        threat = (d, x, y);
                    }
                }
            }
        }
        let press_b = bullet_close && self.p.pulse > 0 && self.p.invuln == 0 && self.p.dash_t == 0 && self.bullets.len() >= 3;
        if self.p.dash_t > 0 {
            return (0, 0, false, press_b);
        }
        // predict incoming bullets: closest approach within the next 16 frames
        if self.p.invuln == 0 {
            for bl in self.bullets.iter() {
                let rx = self.p.x - bl.x;
                let ry = self.p.y - bl.y;
                let vv = bl.vx * bl.vx + bl.vy * bl.vy;
                if vv == num!(0.) {
                    continue;
                }
                let t = (rx * bl.vx + ry * bl.vy) / vv;
                if t < num!(0.) || t > num!(16.) {
                    continue;
                }
                let cx = rx - bl.vx * t;
                let cy = ry - bl.vy * t;
                if approx_dist(cx.floor(), cy.floor()) < 7 {
                    // step out perpendicular to the shot, toward the arena centre
                    let (mut ddx, mut ddy) = (-sgn(bl.vy.floor() * 8), sgn(bl.vx.floor() * 8));
                    if ddx == 0 && ddy == 0 {
                        ddx = 1;
                    }
                    let tox = 120 - px;
                    let toy = 90 - py;
                    if ddx * tox + ddy * toy < 0 {
                        ddx = -ddx;
                        ddy = -ddy;
                    }
                    let (ddx, ddy) = (ddx.clamp(-1, 1), ddy.clamp(-1, 1));
                    return (ddx, ddy, can_dash && t < num!(8.), press_b);
                }
            }
        }
        let in_danger = threat.0 < 10 && self.p.invuln == 0;

        // --- choose / keep a loop target
        let boss = self.boss.as_ref().filter(|b| b.dying == 0 && b.intro == 0).map(|b| (b.x.floor(), b.y.floor()));
        if let Some((bx, by)) = boss {
            if self.bot_step > 0 && approx_dist(bx - self.bot_target.0, by - self.bot_target.1) > 16 {
                self.bot_step = 0;
            }
        }
        if self.bot_step == 0 || self.bot_t > 420 {
            let (tx, ty, r) = if let Some((bx, by)) = boss {
                (bx, by, 46)
            } else {
                // densest point: the enemy with the most neighbours within 48px
                let mut best = (0, 120, 88);
                for e in self.enemies.iter() {
                    if e.spawn > 0 {
                        continue;
                    }
                    let (ex, ey) = (e.x.floor(), e.y.floor());
                    let n = self.enemies.iter().filter(|o| approx_dist(o.x.floor() - ex, o.y.floor() - ey) < 48).count();
                    if n > best.0 {
                        best = (n, ex, ey);
                    }
                }
                (best.1, best.2, 40)
            };
            let tx = tx.clamp(r + 8, 232 - r);
            let ty = ty.clamp(r + 24, 152 - r);
            self.bot_target = (tx, ty, r);
            self.bot_step = 1;
            self.bot_t = 0;
        }
        let (tx, ty, r) = self.bot_target;
        let corners = [(tx - r, ty - r), (tx + r, ty - r), (tx + r, ty + r), (tx - r, ty + r)];
        let dirs = [(1, 0), (0, 1), (-1, 0), (0, -1)];

        if in_danger {
            // dash (invulnerable) along the current side if possible, otherwise sidestep away
            if can_dash {
                let (ddx, ddy) = (-sgn(threat.1 - px), -sgn(threat.2 - py));
                let (ddx, ddy) = if ddx == 0 && ddy == 0 { (1, 0) } else { (ddx, ddy) };
                self.bot_step = 0;
                return (ddx, ddy, true, press_b);
            }
            return (-sgn(threat.1 - px), -sgn(threat.2 - py), false, press_b);
        }

        if self.bot_step == 1 {
            // walk to the first corner
            let (cx, cy) = corners[0];
            if approx_dist(cx - px, cy - py) < 6 {
                self.bot_step = 2;
            } else {
                return (sgn(cx - px), sgn(cy - py), false, press_b);
            }
        }
        // perimeter: steps 2..=6 walk sides 0,1,2,3 then side 0 again to close
        let side = (self.bot_step as usize - 2) % 4;
        let (ddx, ddy) = dirs[side];
        let (nx, ny) = corners[(side + 1) % 4];
        let done = match side {
            0 => px >= nx,
            1 => py >= ny,
            2 => px <= nx,
            _ => py <= ny,
        };
        if done {
            self.bot_step += 1;
            if self.bot_step > 6 || self.thread.verts.is_empty() && self.bot_step > 3 {
                self.bot_step = 0;
            }
            return (0, 0, false, press_b);
        }
        // keep on the side line
        let (lx, ly) = corners[side];
        let (ox, oy) = if ddx != 0 { (0, sgn(ly - py)) } else { (sgn(lx - px), 0) };
        (ddx + ox, ddy + oy, can_dash, press_b)
    }

    fn step_dash(&mut self, ctx: &mut Ctx) {
        let n = &NEEDLES[self.cfg.needle];
        let prev = (self.p.x.floor(), self.p.y.floor());
        let mut nx = self.p.x + self.p.dash_vx;
        let mut ny = self.p.y + self.p.dash_vy;
        let mut bounced = false;
        let ricochet = self.upg[U_RICOCHET] > 0;
        if nx < F::new(ARENA_L) || nx > F::new(ARENA_R) {
            if ricochet {
                self.p.dash_vx = -self.p.dash_vx;
                self.p.fx = -self.p.fx;
                bounced = true;
            }
            nx = clampf(nx, ARENA_L, ARENA_R);
        }
        if ny < F::new(ARENA_T) || ny > F::new(ARENA_B) {
            if ricochet {
                self.p.dash_vy = -self.p.dash_vy;
                self.p.fy = -self.p.fy;
                bounced = true;
            }
            ny = clampf(ny, ARENA_T, ARENA_B);
        }
        self.p.x = nx;
        self.p.y = ny;
        let cur = (nx.floor(), ny.floor());
        self.p.dash_t -= 1;

        // trail sparkle
        if self.now % 2 == 0 {
            self.push_spark(Spark { x: self.p.x, y: self.p.y, vx: num!(0.), vy: num!(0.), life: 10, max: 10, colour: SPARK_CYAN });
        }

        // loop check before drawing
        if let Some((poly, _x)) = self.thread.find_loop(prev, cur) {
            self.stitch(ctx, &poly);
            self.thread.clear();
            self.thread.start_dash(cur.0, cur.1, self.now);
            if self.upg[U_CHAIN] > 0 {
                self.p.charges = n.charges;
                self.p.dash_cd = 0;
            }
        } else {
            self.canvas.line(prev.0, prev.1, cur.0, cur.1, thread::C_CORE, thread::C_GLOW);
            self.thread.live_from = Some(cur);
        }

        // dash damage on contact
        self.dash_hits(ctx);

        let stopped_at_wall = !ricochet && (cur.0 <= ARENA_L || cur.0 >= ARENA_R || cur.1 <= ARENA_T || cur.1 >= ARENA_B);
        if bounced {
            self.thread.dash_point(cur.0, cur.1, self.now);
            self.thread.live_from = Some(cur);
            ctx.audio.play(Sfx::Deflect);
        }
        if self.p.dash_t <= 0 || stopped_at_wall {
            self.p.dash_t = 0;
            self.thread.end_dash(cur.0, cur.1, self.now);
            if self.p.charges == 0 || n.charges == 1 {
                self.p.dash_cd = (n.dash_cd - 5 * self.upg[U_QUICK] as i32).max(6);
            } else {
                // twin: short window before the second dash recharges anyway
                self.p.dash_cd = (n.dash_cd - 5 * self.upg[U_QUICK] as i32).max(6);
            }
        }
    }

    fn dash_hits(&mut self, ctx: &mut Ctx) {
        let n = &NEEDLES[self.cfg.needle];
        let px = self.p.x.floor();
        let py = self.p.y.floor();
        let dmg = n.dash_dmg + self.upg[U_KEEN] as i16;
        let pierce = n.pierce || self.upg[U_KEEN] > 0;
        let id = self.p.dash_id;
        for i in 0..self.enemies.len() {
            let e = &self.enemies[i];
            if e.spawn > 0 || e.dead || e.dash_hit == id {
                continue;
            }
            let r = edef(e.kind).radius + 5;
            if approx_dist(e.x.floor() - px, e.y.floor() - py) < r {
                self.enemies[i].dash_hit = id;
                if self.enemies[i].kind == Kind::Bulwark && !pierce {
                    self.enemies[i].flash = 6;
                    ctx.audio.play(Sfx::Clank);
                    let (x, y) = (self.enemies[i].x, self.enemies[i].y);
                    self.burst(x, y, SPARK_WHITE, 3);
                    continue;
                }
                self.hurt_enemy(ctx, i, dmg);
                if self.enemies[i].hp <= 0 {
                    self.hitstop = self.hitstop.max(2);
                }
            }
        }
        // plates deflect, core hurts nothing during dash
        if let Some(b) = &self.boss {
            if b.dying == 0 && b.intro == 0 {
                for k in 0..b.plates {
                    let (x, y) = plate_pos(b, k);
                    if approx_dist(x - px, y - py) < 10 {
                        // deflect: end the dash
                        self.p.dash_t = 1;
                        ctx.audio.play(Sfx::Clank);
                        self.burst(F::new(x), F::new(y), SPARK_WHITE, 4);
                        self.shake = self.shake.max(4);
                        break;
                    }
                }
            }
        }
    }

    fn pulse(&mut self, ctx: &mut Ctx) {
        if self.p.pulse == 0 {
            ctx.audio.play(Sfx::MenuBack);
            return;
        }
        self.p.pulse -= 1;
        self.hud_dirty = true;
        ctx.audio.play(Sfx::Pulse);
        self.shake = self.shake.max(8);
        self.white_flash = 6;
        let px = self.p.x.floor();
        let py = self.p.y.floor();
        let r = 60;
        self.bullets.retain(|b| approx_dist(b.x.floor() - px, b.y.floor() - py) > r);
        self.hazards.retain(|h| approx_dist(h.x - px, h.y - py) > r);
        for i in 0..self.enemies.len() {
            let e = &mut self.enemies[i];
            let ex = e.x.floor();
            let ey = e.y.floor();
            let d = approx_dist(ex - px, ey - py);
            if d < r && e.spawn == 0 {
                let (kx, ky) = toward(e.x - self.p.x, e.y - self.p.y, num!(3.));
                e.vx = kx;
                e.vy = ky;
                e.slow = 30;
            }
        }
        for i in 0..self.enemies.len() {
            let e = &self.enemies[i];
            if approx_dist(e.x.floor() - px, e.y.floor() - py) < r && e.spawn == 0 && !e.dead {
                self.hurt_enemy(ctx, i, 1);
            }
        }
        // ring of sparks
        for k in 0..16 {
            let a = F::new(k) / 16;
            let (s, c) = (a.sin(), a.cos());
            self.push_spark(Spark { x: self.p.x, y: self.p.y, vx: c * 4, vy: s * 4, life: 16, max: 16, colour: SPARK_VIOLET });
        }
        self.rings.push(Ring { x: px, y: py, t: 0 });
    }

    // ------------------------------------------------------------------ stitch
    fn stitch(&mut self, ctx: &mut Ctx, poly: &[(i32, i32)]) {
        #[cfg(feature = "cheats")]
        let st0 = crate::engine::timer3();
        self.stitch_inner(ctx, poly);
        #[cfg(feature = "cheats")]
        {
            let d = crate::engine::timer3().wrapping_sub(st0) & 0xffff;
            if d > 1500 {
                agb::println!("slow stitch {}% poly {} enemies {} kills? sparks {} marks {:?}", d * 100 / 4389, poly.len(), self.enemies.len(), self.sparks.len(), self.dbg_stitch.map(|v| v * 100 / 4389));
            }
        }
    }

    fn stitch_inner(&mut self, ctx: &mut Ctx, poly: &[(i32, i32)]) {
        #[cfg(feature = "cheats")]
        let mut last = crate::engine::timer3();
        #[cfg(feature = "cheats")]
        macro_rules! smark {
            ($i:expr) => {{
                let now = crate::engine::timer3();
                self.dbg_stitch[$i] = now.wrapping_sub(last) & 0xffff;
                last = now;
            }};
        }
        #[cfg(not(feature = "cheats"))]
        macro_rules! smark {
            ($i:expr) => {};
        }
        let dmg = 3 + 2 * self.upg[U_GRAND] as i16;
        let mut caught = 0u32;
        let mut killed = 0u32;
        let mut cx = 0;
        let mut cy = 0;
        for (x, y) in poly {
            cx += x;
            cy += y;
        }
        cx /= poly.len() as i32;
        cy /= poly.len() as i32;
        let mut kill_pos: Vec<(i32, i32)> = Vec::new();
        for i in 0..self.enemies.len() {
            let e = &self.enemies[i];
            if e.dead || e.spawn > 0 {
                continue;
            }
            if point_in_poly(e.x.floor(), e.y.floor(), poly) {
                caught += 1;
                self.hurt_enemy(ctx, i, dmg);
                if self.enemies[i].hp <= 0 {
                    killed += 1;
                    kill_pos.push((self.enemies[i].x.floor(), self.enemies[i].y.floor()));
                }
            }
        }
        smark!(0);
        // shatter: stitch kills damage neighbours
        if self.upg[U_SHATTER] > 0 {
            for (kx, ky) in kill_pos.iter() {
                for i in 0..self.enemies.len() {
                    let e = &self.enemies[i];
                    if !e.dead && e.spawn == 0 && approx_dist(e.x.floor() - kx, e.y.floor() - ky) < 28 {
                        self.hurt_enemy(ctx, i, 1);
                    }
                }
            }
        }
        smark!(1);
        let before = self.bullets.len();
        self.bullets.retain(|b| !point_in_poly(b.x.floor(), b.y.floor(), poly));
        let erased = before - self.bullets.len();
        self.hazards.retain(|h| !point_in_poly(h.x, h.y, poly));

        smark!(2);
        // boss core
        let mut boss_hit = false;
        if let Some(b) = &mut self.boss {
            if b.dying == 0 && b.intro == 0 && b.invuln == 0 && point_in_poly(b.x.floor(), b.y.floor(), poly) {
                b.hp -= 1;
                b.flash = 20;
                b.invuln = 50;
                // the Knot reels: a breather before its next volley
                b.attack_t = b.attack_t.max(150);
                boss_hit = true;
            }
        }
        if boss_hit {
            #[cfg(feature = "cheats")]
            agb::println!("BOSS HIT hp now {}", self.boss.as_ref().map(|b| b.hp).unwrap_or(0));
            ctx.audio.play(Sfx::BossHit);
            self.shake = self.shake.max(12);
            self.hitstop = self.hitstop.max(10);
            let (bx, by) = {
                let b = self.boss.as_ref().unwrap();
                (b.x, b.y)
            };
            self.burst(bx, by, SPARK_MAGENTA, 14);
            let v = self.add_score(1000);
            self.popup(bx.floor(), by.floor() - 20, v, true);
            if self.boss.as_ref().unwrap().hp <= 0 {
                self.boss_defeated(ctx);
            }
        }

        smark!(3);
        // scoring, effects
        let bonus = if killed > 0 { 100 * killed * killed } else { 0 };
        if bonus > 0 {
            let v = self.add_score(bonus);
            self.popup(cx, cy, v, true);
        }
        if killed > self.best_stitch {
            self.best_stitch = killed;
        }
        ctx.save.data.stats.stitches += 1;
        if killed >= 5 && self.p.pulse < self.p.pulse_max {
            self.p.pulse += 1;
            self.hud_dirty = true;
            ctx.audio.play(Sfx::Pickup);
        }
        if caught > 0 || erased > 0 || boss_hit {
            self.achieve(ctx, ACH_FIRST);
        }
        if killed >= 5 {
            self.achieve(ctx, ACH_CRADLE);
        }
        if killed >= 8 {
            self.achieve(ctx, ACH_GRAND);
        }
        if killed >= 4 || boss_hit {
            ctx.audio.play(Sfx::StitchBig);
        } else {
            ctx.audio.play(Sfx::Stitch);
        }
        self.shake = self.shake.max(if killed >= 3 { 10 } else { 5 });
        if killed > 0 {
            self.hitstop = self.hitstop.max((4 + 2 * killed).min(14));
        }
        self.rings.push(Ring { x: cx, y: cy, t: 0 });

        smark!(4);
        // flash fill happens next frame (spreads the cost; hidden by the hit-stop)
        self.pending_fill = Some((poly.to_vec(), i32::MIN));
        self.rebuild_stage = 0;
        self.hitstop = self.hitstop.max(2);
        self.flash_t = 19;
        if self.upg[U_FIELD] > 0 {
            let dur = 90 * self.upg[U_FIELD] as u32;
            self.field = Some((poly.to_vec(), dur));
        }
        // sparkle along the outline
        for k in 0..poly.len() {
            let (x, y) = poly[k];
            self.push_spark(Spark { x: F::new(x), y: F::new(y), vx: num!(0.), vy: num!(-0.5), life: 14, max: 14, colour: SPARK_WHITE });
        }
    }

    fn update_flash(&mut self, ctx: &mut Ctx) {
        // the flash fill wipes in over a few frames to stay within the frame budget
        if let Some((poly, y)) = self.pending_fill.take() {
            let start = if y == i32::MIN {
                self.canvas.clear();
                // the stitch cleared the thread; the canvas is now clean apart from the flash
                self.thread.dirty = false;
                poly.iter().map(|p| p.1).min().unwrap_or(0)
            } else {
                y
            };
            let end = start + 40;
            self.canvas.fill_poly_rows(&poly, C_FLASH, start, end);
            let ymax = poly.iter().map(|p| p.1).max().unwrap_or(0);
            if end <= ymax {
                self.pending_fill = Some((poly, end));
                self.flash_t = self.flash_t.max(16);
            }
        }
        if self.flash_t > 0 {
            self.flash_t -= 1;
            let c = flash_colour(self.flash_t, ctx.save.data.options.flashes);
            ctx.gfx.set_background_palette_colour(crate::assets::BGPAL_THREAD as usize, C_FLASH as usize, c);
            if self.flash_t == 0 && self.field.is_none() {
                // wipe the faded flash over a few frames, then redraw the thread
                self.rebuild_stage = 1;
            }
        } else if self.rebuild_stage > 0 {
            // staged rebuild: clear the canvas in three bands, then redraw the thread a few edges per frame
            let st = self.rebuild_stage as usize;
            if st <= 3 {
                self.canvas.clear_rows((st - 1) * 6, st * 6);
                self.rebuild_stage += 1;
                self.rebuild_edge = 0;
                self.field = None;
                self.thread.pending_conn.clear();
            } else {
                match self.thread.redraw_some(&mut self.canvas, self.rebuild_edge, 2) {
                    Some(next) => self.rebuild_edge = next,
                    None => {
                        self.rebuild_stage = 0;
                        // anything that expired meanwhile gets erased now
                        self.thread.sync(&mut self.canvas, false);
                    }
                }
            }
        } else if self.thread.dirty {
            self.rebuild_canvas();
        } else {
            // while a static field is showing (it lives in the flash pixels), defer erasing old thread
            self.thread.sync(&mut self.canvas, self.field.is_some());
            let life = 240 + 60 * self.upg[U_FADE] as u32;
            self.thread.warn_oldest(&mut self.canvas, self.now, life);
        }
        // blink the expiring edge
        let on = (self.now / 4) % 2 == 0;
        let (c, g) = if on { (agb::display::Rgb15(0x7fff), agb::display::Rgb15(0x5d7f)) } else { (agb::display::Rgb15(0x3def), agb::display::Rgb15(0x1d4a)) };
        ctx.gfx.set_background_palette_colour(crate::assets::BGPAL_THREAD as usize, thread::C_WARN as usize, c);
        ctx.gfx.set_background_palette_colour(crate::assets::BGPAL_THREAD as usize, thread::C_WARN_GLOW as usize, g);
        if self.field.is_some() && self.flash_t == 0 {
            // the field is drawn with the flash pixels; pulse their colour
            let v = (self.now / 4) % 8;
            let lvl = if v < 4 { v } else { 7 - v } as u16;
            let c = agb::display::Rgb15(((2 + lvl) << 10) | ((6 + lvl * 2) << 5) | (3 + lvl));
            ctx.gfx.set_background_palette_colour(crate::assets::BGPAL_THREAD as usize, C_FLASH as usize, c);
        }
    }

    pub fn rebuild_canvas(&mut self) {
        self.canvas.clear();
        // a full rebuild wipes the field's pixels, so the field ends with it
        self.field = None;
        self.pending_fill = None;
        self.thread.redraw(&mut self.canvas);
    }

    fn update_field(&mut self) {
        let mut ended = false;
        if let Some((poly, t)) = &mut self.field {
            *t = t.saturating_sub(1);
            if *t == 0 {
                ended = true;
            } else if self.now % 20 == 0 {
                let poly = poly.clone();
                for i in 0..self.enemies.len() {
                    let e = &self.enemies[i];
                    if !e.dead && e.spawn == 0 && point_in_poly(e.x.floor(), e.y.floor(), &poly) {
                        self.enemies[i].hp -= 1;
                        self.enemies[i].flash = 4;
                    }
                }
                self.bullets.retain(|b| !point_in_poly(b.x.floor(), b.y.floor(), &poly));
            }
        }
        if ended {
            self.field = None;
            // wipe the field over a few frames rather than all at once
            self.rebuild_stage = 1;
        }
    }

    // ----------------------------------------------------------------- enemies
    pub fn hurt_enemy(&mut self, ctx: &mut Ctx, i: usize, dmg: i16) {
        let e = &mut self.enemies[i];
        if e.dead {
            return;
        }
        e.hp -= dmg;
        e.flash = 6;
        if e.hp <= 0 {
            self.kill_enemy(ctx, i);
        } else {
            ctx.audio.play(Sfx::Clank);
        }
    }

    fn kill_enemy(&mut self, ctx: &mut Ctx, i: usize) {
        let e = self.enemies[i];
        self.enemies[i].dead = true;
        let def = edef(e.kind);
        let v = self.add_score(def.score * self.combo);
        self.popup(e.x.floor(), e.y.floor() - 8, v, false);
        self.combo = (self.combo + 1).min(9);
        if self.combo > self.max_combo {
            self.max_combo = self.combo;
        }
        if self.combo >= 9 {
            self.achieve(ctx, ACH_COMBO);
        }
        self.combo_timer = 150 + 60 * self.upg[U_STEADY] as u32;
        self.kills += 1;
        self.burst(e.x, e.y, kind_spark(e.kind), 7);
        ctx.audio.play_pitched(Sfx::Pop, 230 + (self.combo as u16) * 14);
        if e.kind == Kind::Splitter {
            for k in 0..3 {
                let a = F::new(k) / 3 + F::from_raw(e.seed as i32);
                let ox = a.cos() * 8;
                let oy = a.sin() * 8;
                self.spawn_enemy(Kind::Mini, Some((e.x + ox, e.y + oy)));
                if let Some(m) = self.enemies.last_mut() {
                    m.vx = a.cos() * 2;
                    m.vy = a.sin() * 2;
                }
            }
        }
        // drops
        let roll = self.rng.range(1000);
        if roll < 25 && self.p.hp < self.p.max_hp {
            self.pickups.push(Pickup { kind: PickupKind::Heart, x: e.x, y: e.y, life: 600 });
        } else if roll < 60 && self.p.pulse < self.p.pulse_max {
            self.pickups.push(Pickup { kind: PickupKind::Orb, x: e.x, y: e.y, life: 600 });
        }
        if self.score >= 100_000 {
            self.achieve(ctx, ACH_SCORE);
        }
    }

    fn update_combo(&mut self) {
        if self.combo_timer > 0 {
            self.combo_timer -= 1;
            if self.combo_timer == 0 && self.combo > 1 {
                self.combo = 1;
                self.hud_dirty = true;
            }
        }
    }

    fn update_enemies(&mut self, ctx: &mut Ctx) {
        let px = self.p.x;
        let py = self.p.y;
        let wave_scale = F::new(100 + (self.wave as i32 * 3).min(40)) / 100;
        let diff_scale = match self.cfg.difficulty {
            0 => num!(0.8),
            2 => num!(1.1),
            _ => num!(1.0),
        };
        let speed_scale = wave_scale * diff_scale;
        let burn_rate = if self.upg[U_HOT] > 0 { 30 / (1 + self.upg[U_HOT] as u8) } else { 30 };
        let player_hittable = self.p.invuln == 0 && self.p.dash_t == 0 && self.p.hp > 0;
        let mut hurt_player = false;
        let now = self.now;

        let mut i = 0;
        while i < self.enemies.len() {
            let mut e = self.enemies[i];
            if e.dead {
                self.enemies.swap_remove(i);
                continue;
            }
            if e.flash > 0 {
                e.flash -= 1;
            }
            if e.spawn > 0 {
                e.spawn -= 1;
                self.enemies[i] = e;
                i += 1;
                continue;
            }
            e.t += 1;
            let slow_mul = if e.slow > 0 {
                e.slow -= 1;
                num!(0.5)
            } else {
                num!(1.0)
            };
            let dx = px - e.x;
            let dy = py - e.y;
            let dist = approx_dist(dx.floor(), dy.floor());
            match e.kind {
                Kind::Drifter | Kind::Mini | Kind::Bulwark | Kind::Splitter => {
                    let base = match e.kind {
                        Kind::Drifter => num!(0.62),
                        Kind::Mini => num!(0.95),
                        Kind::Bulwark => num!(0.36),
                        _ => num!(0.5),
                    };
                    // aim at a point offset around the player so packs spread out
                    let a = F::from_raw(e.seed as i32) + F::new(e.t as i32) / 600;
                    let off = if dist > 30 { F::new(14) } else { F::new(0) };
                    let tx = dx + a.cos() * off;
                    let ty = dy + a.sin() * off;
                    let (wx, wy) = toward(tx, ty, base * speed_scale);
                    e.vx += (wx - e.vx) / 16;
                    e.vy += (wy - e.vy) / 16;
                }
                Kind::Spitter => {
                    let (ax, ay) = toward(dx, dy, num!(0.45) * speed_scale);
                    let near_wall = e.x < F::new(ARENA_L + 20) || e.x > F::new(ARENA_R - 20) || e.y < F::new(ARENA_T + 20) || e.y > F::new(ARENA_B - 20);
                    let (wx, wy) = if dist > 96 {
                        (ax, ay)
                    } else if dist < 64 && !near_wall {
                        (-ax, -ay)
                    } else if dist < 40 && near_wall {
                        // cornered: slip past the player toward open space
                        let s = if e.seed & 1 == 0 { 1 } else { -1 };
                        (-ay * s * 2, ax * s * 2)
                    } else {
                        let s = if e.seed & 1 == 0 { 1 } else { -1 };
                        (-ay * s, ax * s)
                    };
                    e.vx += (wx - e.vx) / 16;
                    e.vy += (wy - e.vy) / 16;
                    let period = (110 - self.wave as i32 * 2).max(60) as u32;
                    if e.t % period == period - 18 {
                        e.state = 18; // telegraph flash
                    }
                    if e.state > 0 {
                        e.state -= 1;
                        if e.state == 0 {
                            let (bvx, bvy) = toward(dx, dy, num!(1.25) * diff_scale);
                            self.bullets.push(Bullet { x: e.x, y: e.y, vx: bvx, vy: bvy, life: 400 });
                            ctx.audio.play(Sfx::Shot);
                        }
                    }
                }
                Kind::Cutter => {
                    if e.state == 0 {
                        // aiming
                        e.vx = e.vx * 7 / 8;
                        e.vy = e.vy * 7 / 8;
                        e.angle = angle_of(dx, dy) + num!(0.25);
                        if e.t >= 50 {
                            e.state = 1;
                            e.t = 0;
                            let (cx, cy) = toward(dx, dy, num!(2.6) * diff_scale);
                            e.vx = cx;
                            e.vy = cy;
                        }
                    } else {
                        let nx = e.x + e.vx;
                        let ny = e.y + e.vy;
                        if nx < F::new(ARENA_L) || nx > F::new(ARENA_R) || ny < F::new(ARENA_T) || ny > F::new(ARENA_B) || e.t > 200 {
                            e.state = 0;
                            e.t = 0;
                            e.vx = num!(0.);
                            e.vy = num!(0.);
                        }
                        // sever thread
                        if self.thread.verts.len() >= 2 {
                            let a = (e.x.floor(), e.y.floor());
                            let b = (nx.floor(), ny.floor());
                            if let Some((sx, sy)) = self.thread.sever(a, b) {
                                ctx.audio.play(Sfx::Cut);
                                self.burst(F::new(sx), F::new(sy), SPARK_RED, 5);
                            }
                        }
                    }
                }
                Kind::Weaver => {
                    let a = F::from_raw(e.seed as i32 * 4) + F::new(e.t as i32) / 500;
                    let tx = px + a.cos() * 72 - e.x;
                    let ty = py + a.sin() * 56 - e.y;
                    let (wx, wy) = toward(tx, ty, num!(0.8) * speed_scale);
                    e.vx += (wx - e.vx) / 20;
                    e.vy += (wy - e.vy) / 20;
                    if e.t % 22 == 0 && self.hazards.len() < 24 {
                        self.hazards.push(Hazard { x: e.x.floor(), y: e.y.floor(), life: 150 });
                    }
                }
            }
            e.x = clampf(e.x + e.vx * slow_mul, ARENA_L - 2, ARENA_R + 2);
            e.y = clampf(e.y + e.vy * slow_mul, ARENA_T, ARENA_B + 2);

            // thread burn (staggered)
            let r = edef(e.kind).radius;
            let n_live = self.thread.verts.len();
            if (i as u32 + now) % 4 == 0 && n_live >= 2 {
                let ex = e.x.floor();
                let ey = e.y.floor();
                let mut touching = false;
                for k in 0..n_live - 1 {
                    let b = self.thread.verts[k + 1];
                    if !b.dash_end {
                        continue;
                    }
                    let a = self.thread.verts[k];
                    if dist2_point_seg(ex, ey, (a.x, a.y), (b.x, b.y)) < (r + 2) * (r + 2) {
                        touching = true;
                        break;
                    }
                }
                if touching {
                    e.slow = e.slow.max(12);
                    if e.burn_cd <= 4 {
                        e.burn_cd = burn_rate;
                        e.hp -= 1;
                        e.flash = 5;
                        self.push_spark(Spark { x: e.x, y: e.y, vx: num!(0.), vy: num!(-0.6), life: 12, max: 12, colour: SPARK_CYAN });
                    } else {
                        e.burn_cd -= 4;
                    }
                }
            }

            // touch player
            if player_hittable && dist < r + 3 {
                hurt_player = true;
            }
            self.enemies[i] = e;
            if e.hp <= 0 {
                self.kill_enemy(ctx, i);
            }
            i += 1;
        }

        // hazards
        for h in self.hazards.iter_mut() {
            h.life = h.life.saturating_sub(1);
            if player_hittable && approx_dist(h.x - px.floor(), h.y - py.floor()) < 5 {
                hurt_player = true;
            }
        }
        self.hazards.retain(|h| h.life > 0);

        if hurt_player {
            #[cfg(feature = "cheats")]
            agb::println!("cause: enemy/hazard");
            self.hurt_player(ctx);
        }
    }

    fn update_bullets(&mut self, ctx: &mut Ctx) {
        let px = self.p.x.floor();
        let py = self.p.y.floor();
        let hittable = self.p.invuln == 0 && self.p.dash_t == 0 && self.p.hp > 0;
        let mut hit = false;
        for b in self.bullets.iter_mut() {
            b.x += b.vx;
            b.y += b.vy;
            b.life = b.life.saturating_sub(1);
            let bx = b.x.floor();
            let by = b.y.floor();
            if bx < -8 || bx > 248 || by < 8 || by > 168 {
                b.life = 0;
            }
            if hittable && approx_dist(bx - px, by - py) < 4 {
                hit = true;
                b.life = 0;
            }
        }
        self.bullets.retain(|b| b.life > 0);
        if hit {
            #[cfg(feature = "cheats")]
            agb::println!("cause: bullet");
            self.hurt_player(ctx);
        }
    }

    pub fn hurt_player(&mut self, ctx: &mut Ctx) {
        if self.p.invuln > 0 || self.p.hp <= 0 || self.god {
            return;
        }
        #[cfg(feature = "cheats")]
        agb::println!("hurt wave {} hp {} boss {} bullets {}", self.wave, self.p.hp - 1, self.boss.is_some(), self.bullets.len());
        self.p.hp -= 1;
        self.p.invuln = 80 + 35 * self.upg[U_GLOW] as u32;
        self.p.hurt_flash = 12;
        self.damaged_wave = true;
        self.damaged_boss = true;
        self.combo = 1;
        self.combo_timer = 0;
        self.shake = self.shake.max(10);
        self.hitstop = self.hitstop.max(8);
        self.hud_dirty = true;
        ctx.audio.play(Sfx::Hurt);
        let (x, y) = (self.p.x, self.p.y);
        self.burst(x, y, SPARK_RED, 10);
        // knock away nearby bullets so recovery is fair
        let px = self.p.x.floor();
        let py = self.p.y.floor();
        self.bullets.retain(|b| approx_dist(b.x.floor() - px, b.y.floor() - py) > 28);
    }

    fn update_pickups(&mut self, ctx: &mut Ctx) {
        let px = self.p.x;
        let py = self.p.y;
        let magnet = self.upg[U_MAGNET] > 0;
        let mut i = 0;
        while i < self.pickups.len() {
            let mut pk = self.pickups[i];
            pk.life = pk.life.saturating_sub(1);
            let d = approx_dist((px - pk.x).floor(), (py - pk.y).floor());
            if magnet && d < 80 {
                let (vx, vy) = toward(px - pk.x, py - pk.y, num!(2.0));
                pk.x += vx;
                pk.y += vy;
            }
            if d < 10 && self.p.hp > 0 {
                match pk.kind {
                    PickupKind::Heart => {
                        if self.p.hp < self.p.max_hp {
                            self.p.hp += 1;
                        } else {
                            let v = self.add_score(500);
                            self.popup(pk.x.floor(), pk.y.floor(), v, true);
                        }
                        ctx.audio.play(Sfx::Heal);
                        self.burst(pk.x, pk.y, SPARK_RED, 6);
                    }
                    PickupKind::Orb => {
                        if self.p.pulse < self.p.pulse_max {
                            self.p.pulse += 1;
                        } else {
                            let v = self.add_score(300);
                            self.popup(pk.x.floor(), pk.y.floor(), v, true);
                        }
                        ctx.audio.play(Sfx::Pickup);
                        self.burst(pk.x, pk.y, SPARK_VIOLET, 6);
                    }
                }
                self.hud_dirty = true;
                self.pickups.swap_remove(i);
                continue;
            }
            if pk.life == 0 {
                self.pickups.swap_remove(i);
                continue;
            }
            self.pickups[i] = pk;
            i += 1;
        }
    }

    // ------------------------------------------------------------------- boss
    fn update_boss(&mut self, ctx: &mut Ctx) {
        let Some(b) = &mut self.boss else { return };
        b.t += 1;
        if b.flash > 0 {
            b.flash -= 1;
        }
        if b.invuln > 0 {
            b.invuln -= 1;
        }
        if b.dying > 0 {
            b.dying += 1;
            let (x, y) = (b.x, b.y);
            let d = b.dying;
            if d % 5 == 0 && d < 90 {
                let ox = F::new(self.rng.range_i(-24, 24));
                let oy = F::new(self.rng.range_i(-24, 24));
                let c = if self.rng.range(2) == 0 { SPARK_MAGENTA } else { SPARK_VIOLET };
                self.burst(x + ox, y + oy, c, 5);
                self.shake = self.shake.max(6);
                if d % 15 == 0 {
                    ctx.audio.play(Sfx::Pop);
                }
            }
            if d % 12 == 0 && d < 90 {
                let ox = self.rng.range_i(-20, 20);
                let oy = self.rng.range_i(-20, 20);
                self.rings.push(Ring { x: x.floor() + ox, y: y.floor() + oy, t: 0 });
            }
            if d == 90 {
                // final burst: a shower of every colour and an expanding star of sparks
                self.sparks.clear();
                for k in 0..40 {
                    let a = F::new(k) / 40;
                    let sp = num!(1.5) + F::new((k % 4) as i32) / 2;
                    self.push_spark(Spark { x, y, vx: a.cos() * sp, vy: a.sin() * sp, life: 30, max: 30, colour: (k % 8) as u8 });
                }
                self.rings.push(Ring { x: x.floor(), y: y.floor(), t: 0 });
                self.rings.push(Ring { x: x.floor() - 24, y: y.floor(), t: 4 });
                self.rings.push(Ring { x: x.floor() + 24, y: y.floor(), t: 4 });
                self.white_flash = 12;
                self.hitstop = 20;
                ctx.audio.play(Sfx::StitchBig);
                self.shake = 30;
            }
            if d >= 100 {
                self.boss = None;
            }
            return;
        }
        if b.intro > 0 {
            b.intro -= 1;
            b.y += num!(1.4);
            if b.y > num!(84.) {
                b.y = num!(84.);
            }
            return;
        }
        let phase = if b.hp * 2 <= b.max_hp { 1 } else { 0 };
        // hold still at an anchor, then glide to the next one
        const ANCH: [(i32, i32); 7] = [(120, 86), (74, 66), (166, 66), (166, 110), (74, 110), (120, 68), (120, 108)];
        let anchor = |i: u32| ANCH[((i * 5 + 3 + b.level) % 7) as usize];
        let hold = 200;
        let glide = 80;
        let seg = b.t / (hold + glide);
        let g = (b.t % (hold + glide)) as i32;
        let (ax, ay) = anchor(seg);
        // telegraph the next anchor shortly before gliding
        b.next_anchor = if g >= hold as i32 - 50 && g < hold as i32 { Some(anchor(seg + 1)) } else { None };
        if g < hold as i32 {
            b.x += (F::new(ax) - b.x) / 8;
            b.y += (F::new(ay) - b.y) / 8;
        } else {
            let (cx, cy) = anchor(seg + 1);
            let u = F::new(g - hold as i32) / glide as i32;
            let k = u * u * (num!(3.) - u * 2);
            b.x = F::new(ax) + (F::new(cx) - F::new(ax)) * k;
            b.y = F::new(ay) + (F::new(cy) - F::new(ay)) * k;
        }
        b.angle += F::from_raw(2 + phase * 2 + b.level as i32);
        if b.angle >= num!(1.) {
            b.angle -= num!(1.);
        }
        b.attack_t -= 1;
        let mut fire = None;
        if b.attack_t <= 0 {
            b.attack_t = (190 - 30 * phase - 10 * b.level as i32).max(90);
            let count = 8 + 4 * phase + b.level as i32;
            fire = Some((b.x, b.y, count, b.angle));
        }
        b.summon_t -= 1;
        let mut summon = None;
        if b.summon_t <= 0 {
            b.summon_t = 480 - 60 * phase;
            summon = Some((b.x, b.y));
        }
        let bx = b.x.floor();
        let by = b.y.floor();
        let plates: Vec<(i32, i32)> = (0..b.plates).map(|k| plate_pos(b, k)).collect();

        // each sector's boss has its own volley and minions
        let style = ((self.boss.as_ref().map(|b| b.level).unwrap_or(1).max(1) - 1) % 4) as i32;
        if let Some((x, y, count, ang)) = fire {
            let sp = if self.wave <= 5 { num!(0.95) } else { num!(1.1) };
            match style {
                // Knot: an even ring
                0 => {
                    for k in 0..count {
                        let a = F::new(k) / count + ang;
                        self.bullets.push(Bullet { x, y, vx: a.cos() * sp, vy: a.sin() * sp, life: 400 });
                    }
                }
                // Tangle: three short pinwheel arms
                1 => {
                    for arm in 0..3 {
                        for k in 0..4 {
                            let a = F::new(arm) / 3 + ang + F::new(k) / 40;
                            let v = sp * (num!(0.7) + F::new(k) / 6);
                            self.bullets.push(Bullet { x, y, vx: a.cos() * v, vy: a.sin() * v, life: 400 });
                        }
                    }
                }
                // Snarl: aimed fan at the player
                2 => {
                    let base = angle_of(self.p.x - x, self.p.y - y);
                    for k in -3..=3 {
                        let a = base + F::new(k) / 24;
                        self.bullets.push(Bullet { x, y, vx: a.cos() * sp, vy: a.sin() * sp, life: 400 });
                    }
                }
                // Gordian: a ring plus an aimed pair
                _ => {
                    for k in 0..count {
                        let a = F::new(k) / count + ang;
                        self.bullets.push(Bullet { x, y, vx: a.cos() * sp, vy: a.sin() * sp, life: 400 });
                    }
                    let base = angle_of(self.p.x - x, self.p.y - y);
                    for k in [-1, 1] {
                        let a = base + F::new(k) / 40;
                        self.bullets.push(Bullet { x, y, vx: a.cos() * sp * 3 / 2, vy: a.sin() * sp * 3 / 2, life: 400 });
                    }
                }
            }
            ctx.audio.play(Sfx::Shot);
        }
        if let Some((x, y)) = summon {
            if self.enemies.len() < 10 {
                let (k1, k2) = match style {
                    0 => (Kind::Drifter, Kind::Drifter),
                    1 => (Kind::Splitter, Kind::Drifter),
                    2 => (Kind::Cutter, Kind::Drifter),
                    _ => (Kind::Weaver, Kind::Cutter),
                };
                self.spawn_enemy(k1, Some((x - num!(20.), y)));
                self.spawn_enemy(k2, Some((x + num!(20.), y)));
            }
        }
        // contact damage
        let px = self.p.x.floor();
        let py = self.p.y.floor();
        if self.p.invuln == 0 && self.p.dash_t == 0 && self.p.hp > 0 {
            let mut hit = approx_dist(bx - px, by - py) < 12;
            for (x, y) in plates {
                if approx_dist(x - px, y - py) < 8 {
                    hit = true;
                }
            }
            if hit {
                #[cfg(feature = "cheats")]
                agb::println!("cause: boss body");
                self.hurt_player(ctx);
            }
        }
    }

    #[cfg(feature = "cheats")]
    pub fn boss_defeated_pub(&mut self, ctx: &mut Ctx) {
        self.boss_defeated(ctx);
    }

    fn boss_defeated(&mut self, ctx: &mut Ctx) {
        let level;
        {
            let b = self.boss.as_mut().unwrap();
            b.dying = 1;
            level = b.level;
        }
        self.knots += 1;
        let v = self.add_score(5000 * level);
        let (x, y) = {
            let b = self.boss.as_ref().unwrap();
            (b.x.floor(), b.y.floor())
        };
        self.popup(x, y, v, true);
        ctx.audio.play(Sfx::Roar);
        self.achieve(ctx, ACH_KNOT);
        if !self.damaged_boss {
            self.achieve(ctx, ACH_FLAWLESS);
        }

        // clear minions with the boss
        for i in 0..self.enemies.len() {
            if !self.enemies[i].dead {
                self.kill_enemy(ctx, i);
            }
        }
        self.spawn_queue.clear();
        self.bullets.clear();
    }

    // ---------------------------------------------------------------- effects
    pub fn push_spark(&mut self, sp: Spark) {
        if self.sparks.len() >= 30 {
            self.sparks.remove(0);
        }
        self.sparks.push(sp);
    }

    pub fn burst(&mut self, x: F, y: F, colour: u8, n: u32) {
        // unit vectors for 16 directions (raw Num<i32, 8>), avoids per-spark trig
        const DIRS: [(i32, i32); 16] = [(256, 0), (237, 98), (181, 181), (98, 237), (0, 256), (-98, 237), (-181, 181), (-237, 98), (-256, 0), (-237, -98), (-181, -181), (-98, -237), (0, -256), (98, -237), (181, -181), (237, -98)];
        // when the pool is already full, extra sparks would only evict others
        let n = if self.sparks.len() >= 24 { n.min(3) } else { n };
        for _ in 0..n {
            let (dx, dy) = DIRS[self.rng.range(16) as usize];
            let sp = num!(0.6) + self.rng.unit() * 2;
            let life = 14 + self.rng.range(10) as u8;
            self.push_spark(Spark { x, y, vx: F::from_raw(dx) * sp, vy: F::from_raw(dy) * sp, life, max: life, colour });
        }
    }

    pub fn popup(&mut self, x: i32, y: i32, value: u32, gold: bool) {
        if self.popups.len() >= 4 {
            self.popups.remove(0);
        }
        self.popups.push(Popup { x, y, value, life: 45, gold });
    }

    fn update_effects(&mut self) {
        for s in self.sparks.iter_mut() {
            s.x += s.vx;
            s.y += s.vy;
            s.vx = s.vx * 15 / 16;
            s.vy = s.vy * 15 / 16;
            s.life = s.life.saturating_sub(1);
        }
        self.sparks.retain(|s| s.life > 0);
        for p in self.popups.iter_mut() {
            p.life = p.life.saturating_sub(1);
            if p.life > 30 {
                p.y -= 1;
            }
        }
        self.popups.retain(|p| p.life > 0);
        for r in self.rings.iter_mut() {
            r.t += 1;
        }
        self.rings.retain(|r| r.t < 16);
        // thread expiry
        let life = 240 + 60 * self.upg[U_FADE] as u32;
        let max_dash = 5 + self.upg[U_SPOOL] as usize;
        let dashing = self.p.dash_t > 0;
        self.thread.expire(self.now, life, max_dash, dashing);
    }
}

pub fn plate_pos(b: &Boss, k: usize) -> (i32, i32) {
    let a = b.angle + F::new(k as i32) / b.plates as i32;
    let r = num!(29.);
    ((b.x + a.cos() * r).floor(), (b.y + a.sin() * r).floor())
}

/// Angle in turns (0..1) of a direction vector, y down.
pub fn angle_of(x: F, y: F) -> F {
    // octant-based atan2 approximation
    let ax = x.abs();
    let ay = y.abs();
    if ax == num!(0.) && ay == num!(0.) {
        return num!(0.);
    }
    let (mn, mx) = if ax < ay { (ax, ay) } else { (ay, ax) };
    let r = mn / mx; // 0..1
    // atan(r)/(2pi) approx: r * (0.125 - 0.0275*(r-1)... ) use simple polynomial
    let mut a = r * num!(0.1591) - r * (r - num!(1.)) * num!(0.0381);
    if ay > ax {
        a = num!(0.25) - a;
    }
    if x < num!(0.) {
        a = num!(0.5) - a;
    }
    if y < num!(0.) {
        a = num!(1.) - a;
    }
    if a >= num!(1.) {
        a -= num!(1.);
    }
    a
}

fn flash_colour(t: u32, flashes: bool) -> agb::display::Rgb15 {
    // t counts down from 18
    let (r, g, b) = if !flashes {
        let k = t as u16;
        (k / 3, 4 + k / 2, 8 + k / 2)
    } else if t > 14 {
        (31, 31, 31)
    } else if t > 8 {
        (16, 31, 31)
    } else {
        let k = t as u16;
        (k, 4 + k * 3, 8 + k * 2)
    };
    agb::display::Rgb15((b.min(31) << 10) | (g.min(31) << 5) | r.min(31))
}
