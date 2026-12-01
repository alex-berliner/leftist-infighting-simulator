//! Non-gameplay screens.
use agb::{
    display::{
        AffineMatrix, GraphicsFrame, Priority, Rgb15,
        object::{AffineMatrixObject, AffineMode, Object, ObjectAffine},
        tiled::{BackgroundId, RegularBackground, RegularBackgroundSize, TileEffect, TileFormat, TileSetting},
        WinIn,
    },
    fixnum::{Num, Rect, vec2},
    input::Button,
};

use crate::assets::{self as a, BGPAL_LOGO, LOGO_TILES};
use crate::audio::{Music, Sfx};
use crate::engine::{Ctx, F};
use crate::game::{self, Config, Outcome, RunResult, data::*, thread::Canvas};
use crate::res::gfx::*;
use crate::save::*;
use crate::text::{SBuf, Text};

#[derive(Clone, Copy)]
pub enum Scene {
    Splash,
    Title(bool),
    Select(usize),
    Daily,
    Play(Config),
    Results(RunResult, Config),
    Records,
    Options,
    Credits,
    HowTo(bool),
}

pub fn run(ctx: &mut Ctx, s: Scene) -> Scene {
    match s {
        Scene::Splash => splash(ctx),
        Scene::Title(skip_intro) => title(ctx, skip_intro),
        Scene::Select(mode) => select(ctx, mode),
        Scene::Daily => daily(ctx),
        Scene::Play(cfg) => match game::play(ctx, cfg) {
            Outcome::Finished(r) => Scene::Results(r, cfg),
            Outcome::Restart => {
                let mut c = cfg;
                if c.mode != MODE_DAILY {
                    c.seed = c.seed.wrapping_mul(747796405).wrapping_add(ctx.frame);
                }
                Scene::Play(c)
            }
            Outcome::Quit => Scene::Title(true),
        },
        Scene::Results(r, cfg) => results(ctx, r, cfg),
        Scene::Records => records(ctx),
        Scene::Options => options(ctx),
        Scene::Credits => credits(ctx),
        Scene::HowTo(then_play) => howto(ctx, then_play),
    }
}

/// Present one frame with a text layer, optional extra layer, and a sprite callback.
fn present(ctx: &mut Ctx, text: &mut Text, extra: Option<&RegularBackground>, sprites: impl FnOnce(&mut GraphicsFrame)) {
    text.flush_n_pub(96);
    let mut frame = ctx.gfx.frame();
    sprites(&mut frame);
    let t = text.bg.show(&mut frame);
    let e = extra.map(|b| BackgroundId::from(b.show(&mut frame)));
    let sky = ctx.sky.show(&mut frame);
    ctx.fader.apply(&mut frame, &[Some(t.into()), e, sky[0], sky[1]]);
    ctx.audio.frame(&mut ctx.mixer);
    frame.commit();
}

fn fade_out_wait(ctx: &mut Ctx, text: &mut Text, extra: Option<&RegularBackground>) {
    ctx.fader.fade_out(2);
    while !ctx.fader.done() {
        ctx.tick();
        present(ctx, text, extra, |_| {});
    }
}

fn logo_bg() -> RegularBackground {
    let mut bg = RegularBackground::new(Priority::P1, RegularBackgroundSize::Background32x32, TileFormat::FourBpp);
    for y in 0..LOGO_ROWS as i32 {
        for x in 0..30 {
            let t = LOGO_MAP[(y * 30 + x) as usize];
            if t != 0 {
                bg.set_tile((x, y), &LOGO_TILES, TileSetting::new(t, TileEffect::new(false, false, BGPAL_LOGO)));
            }
        }
    }
    bg
}

fn animate_logo_palette(ctx: &mut Ctx) {
    // a highlight glint sweeps across the chrome now and then
    let base = [LOGO_PAL.colour(1), LOGO_PAL.colour(2), LOGO_PAL.colour(3), LOGO_PAL.colour(4)];
    let shimmer = (ctx.frame / 3) % 80;
    for i in 0..4 {
        let mut c = base[i];
        if shimmer < 8 && i == (shimmer as usize / 2) {
            c = Rgb15(0x7fff);
        }
        if shimmer >= 2 && shimmer < 10 && i == 2 && (shimmer as usize / 2) == 3 {
            c = Rgb15(0x7fff);
        }
        ctx.gfx.set_background_palette_colour(BGPAL_LOGO as usize, 1 + i, c);
    }
}

// ------------------------------------------------------------------ splash
fn splash(ctx: &mut Ctx) -> Scene {
    let mut text = Text::new(Priority::P0);
    text.clear();
    text.print_center(8, "A NON-COMMERCIAL", PAL_GREY);
    text.print_center(9, "FAN PARODY", PAL_GREY);
    text.print_center(11, "MADE WITH RUST + AGB", PAL_CYAN);
    ctx.sky.show_near = false;
    ctx.fader.level = 16;
    ctx.fader.fade_in(1);
    let mut t = 0;
    loop {
        ctx.tick();
        t += 1;
        if t == 70 || ctx.confirm() {
            break;
        }
        present(ctx, &mut text, None, |_| {});
    }
    fade_out_wait(ctx, &mut text, None);
    Scene::Title(false)
}

// ------------------------------------------------------------- title/menu
const MENU: [&str; 7] = ["RUN", "ENDLESS", "SEED RUN", "HOW TO PLAY", "RECORDS", "OPTIONS", "CREDITS"];
const MENU_DESC: [&str; 7] = [
    "3 RIVAL CELLS, THEN THE ISB",
    "THE INFIGHTING NEVER ENDS",
    "ONE CODE, ONE SHARED SCHISM",
    "THE ART OF SOLIDARITY",
    "SCORES, FEATS AND GRUDGES",
    "SOUND, SHAKE AND FLASHES",
    "WHO STARTED THIS CELL",
];

fn title(ctx: &mut Ctx, skip_intro: bool) -> Scene {
    let mut text = Text::new(Priority::P0);
    text.clear();
    let logo = logo_bg();
    ctx.set_sector_palette(0);
    ctx.sky.show_near = true;
    ctx.audio.music(Music::Title);
    ctx.fader.fade_in(1);
    let mut reveal: i32 = if skip_intro { 240 } else { -16 };
    let mut menu_open = skip_intro;
    let mut sel: usize = ctx.menu_sel;
    let mut rep = 0;
    let mut t: u32 = 0;
    let endless_unlocked = ctx.save.data.cleared_run;
    let mut sparks: [(i32, i32, u8); 12] = [(0, 0, 0); 12];
    let mut sp_i = 0;
    let mut menu_dirty = true;
    let mut locked_msg = 0;

    loop {
        ctx.tick();
        t += 1;
        animate_logo_palette(ctx);
        if reveal < 240 {
            reveal += 4;
            if t % 2 == 0 {
                sparks[sp_i % 12] = (reveal, 12 + ((t * 7) % 52) as i32, 20);
                sp_i += 1;
            }
            if ctx.confirm() {
                reveal = 240;
            }
        }
        for s in sparks.iter_mut() {
            if s.2 > 0 {
                s.2 -= 1;
                s.1 += 1;
            }
        }
        if !menu_open {
            if reveal >= 240 {
                if (t / 30) % 2 == 0 {
                    text.print_center(13, "PRESS START", PAL_WHITE);
                } else {
                    text.clear_rect(0, 13, 30, 1);
                }
                text.print_center(16, "PLAY AS ONE OF EIGHT", PAL_GREY);
                text.print_center(17, "LEFTIST REBEL CELLS...", PAL_GREY);
                text.print_center(18, "OR START YOUR OWN!", PAL_GOLD);
                if ctx.confirm() {
                    ctx.audio.play(Sfx::MenuOk);
                    menu_open = true;
                    menu_dirty = true;
                    text.clear_rect(0, 11, 30, 9);
                }
            }
        } else {
            let d = ctx.nav_y(&mut rep);
            if d != 0 {
                sel = ((sel as i32 + d + MENU.len() as i32) % MENU.len() as i32) as usize;
                ctx.audio.play(Sfx::MenuMove);
                menu_dirty = true;
                locked_msg = 0;
            }
            if ctx.pressed(Button::A) || ctx.pressed(Button::Start) {
                if sel == 1 && !endless_unlocked {
                    ctx.audio.play(Sfx::MenuBack);
                    locked_msg = 120;
                    menu_dirty = true;
                } else {
                    ctx.audio.play(Sfx::MenuOk);
                    ctx.menu_sel = sel;
                    fade_out_wait(ctx, &mut text, Some(&logo));
                    return match sel {
                        0 => {
                            if ctx.save.data.seen_howto {
                                Scene::Select(MODE_RUN)
                            } else {
                                Scene::HowTo(true)
                            }
                        }
                        1 => Scene::Select(MODE_ENDLESS),
                        2 => Scene::Daily,
                        3 => Scene::HowTo(false),
                        4 => Scene::Records,
                        5 => Scene::Options,
                        _ => Scene::Credits,
                    };
                }
            }
            if locked_msg > 0 {
                locked_msg -= 1;
                if locked_msg == 0 {
                    menu_dirty = true;
                }
            }
            if menu_dirty {
                menu_dirty = false;
                text.clear_rect(0, 11, 30, 9);
                for (i, m) in MENU.iter().enumerate() {
                    let y = 11 + i as i32;
                    let locked = i == 1 && !endless_unlocked;
                    let pal = if i == sel { PAL_CYAN } else if locked { PAL_GREY } else { PAL_WHITE };
                    let x = 11;
                    text.print(x, y, m, pal);
                    if locked {
                        text.put(x + m.len() as i32 + 1, y, T_LOCK, PAL_GREY);
                    }
                }
                text.clear_rect(0, 19, 30, 1);
                if locked_msg > 0 || (sel == 1 && !endless_unlocked) {
                    text.print_center(19, "CLEAR A RUN TO UNLOCK", if locked_msg > 0 { PAL_RED } else { PAL_GREY });
                } else {
                    text.print_center(19, MENU_DESC[sel], PAL_GREY);
                }
            }
        }

        text.flush_n_pub(96);
        let mut frame = ctx.gfx.frame();
        // needle sweeping during reveal
        if reveal < 240 {
            let m = AffineMatrixObject::new(AffineMatrix::from_rotation(F::new(0)));
            ObjectAffine::new(a::NEEDLE.sprite(1), m, AffineMode::Affine)
                .set_pos((reveal - 8, 8 + 4 * 8 - 8 + ((t as i32 * 3) % 40) - 20))
                .set_priority(Priority::P0)
                .show(&mut frame);
        }
        for s in sparks.iter() {
            if s.2 > 0 {
                Object::new(a::SPARK_CYAN.sprite(((20 - s.2) / 5).min(3) as usize))
                    .set_pos((s.0 - 4, s.1))
                    .set_priority(Priority::P0)
                    .show(&mut frame);
            }
        }
        if menu_open {
            let bob = ((t / 6) % 3) as i32;
            Object::new(a::CURSOR.sprite(0))
                .set_pos((11 * 8 - 20 + bob, (11 + sel as i32) * 8))
                .set_priority(Priority::P0)
                .show(&mut frame);
        }
        let tid = text.bg.show(&mut frame);
        let lid = logo.show(&mut frame);
        let sky = ctx.sky.show(&mut frame);
        if reveal < 240 {
            let wins = frame.windows();
            wins.win_in(WinIn::Win0)
                .enable_background(lid)
                .enable_background(tid)
                .enable_objects()
                .set_pos(Rect::new(vec2(0, 0), vec2(reveal.max(0), 160)));
            let out = wins.win_out();
            out.enable_background(tid).enable_objects();
            for b in sky.iter().flatten() {
                out.enable_background(*b);
            }
            for b in sky.iter().flatten() {
                wins.win_in(WinIn::Win0).enable_background(*b);
            }
        }
        ctx.fader.apply(&mut frame, &[Some(tid.into()), Some(lid.into()), sky[0], sky[1]]);
        ctx.audio.frame(&mut ctx.mixer);
        frame.commit();
    }
}

// -------------------------------------------------------------- cell select
fn slot_pos(i: usize) -> (i32, i32) {
    if i < 5 { (6 * i as i32, 3) } else { (3 + 6 * (i as i32 - 5), 8) }
}

fn select(ctx: &mut Ctx, mode: usize) -> Scene {
    let mut text = Text::new(Priority::P0);
    text.clear();
    ctx.fader.fade_in(2);
    let mut sel = ctx.save.data.last_cell as usize % 9;
    let mut diff = ctx.save.data.last_difficulty as usize % 3;
    let mut style = ctx.save.data.custom_style as usize % 4;
    let mut name = ctx.save.data.custom_name;
    let mut step = 0; // 0 = choose cell, 1 = custom name, 2 = custom style, 3 = difficulty
    let mut npos = 0usize;
    let mut rep_x = 0;
    let mut rep_y = 0;
    let mut dirty = true;
    let mut t: u32 = 0;
    const SYMS: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789 '-.!";
    loop {
        ctx.tick();
        t += 1;
        #[cfg(feature = "cheats")]
        if ctx.input.is_pressed(Button::Select) && ctx.pressed(Button::L) {
            ctx.save.data.cleared_run = true;
        }
        let dx = ctx.nav_x(&mut rep_x);
        let dy = ctx.nav_y(&mut rep_y);
        let a = ctx.pressed(Button::A) || ctx.pressed(Button::Start);
        let b = ctx.back();
        if dx != 0 || dy != 0 || a || b {
            dirty = true;
        }
        match step {
            0 => {
                if dx != 0 {
                    sel = ((sel as i32 + dx + 9) % 9) as usize;
                    ctx.audio.play(Sfx::MenuMove);
                }
                if dy != 0 {
                    sel = if sel < 5 { (sel.min(3)) + 5 } else { sel - 5 };
                    ctx.audio.play(Sfx::MenuMove);
                }
                if b {
                    ctx.audio.play(Sfx::MenuBack);
                    fade_out_wait(ctx, &mut text, None);
                    return Scene::Title(true);
                }
                if a {
                    ctx.audio.play(Sfx::MenuOk);
                    step = if sel == CUSTOM_CELL { 1 } else { 3 };
                }
            }
            1 => {
                if dx != 0 {
                    npos = ((npos as i32 + dx + 12) % 12) as usize;
                    ctx.audio.play(Sfx::MenuMove);
                }
                if dy != 0 {
                    let i = SYMS.iter().position(|&c| c == name[npos]).unwrap_or(0) as i32;
                    name[npos] = SYMS[((i - dy + SYMS.len() as i32) % SYMS.len() as i32) as usize];
                    ctx.audio.play(Sfx::MenuMove);
                }
                if a {
                    ctx.audio.play(Sfx::MenuOk);
                    step = 2;
                } else if b {
                    ctx.audio.play(Sfx::MenuBack);
                    step = 0;
                }
            }
            2 => {
                if dx != 0 {
                    style = ((style as i32 + dx + 4) % 4) as usize;
                    ctx.audio.play(Sfx::MenuMove);
                }
                if a {
                    ctx.audio.play(Sfx::MenuOk);
                    step = 3;
                } else if b {
                    ctx.audio.play(Sfx::MenuBack);
                    step = 1;
                }
            }
            _ => {
                if dx != 0 {
                    diff = ((diff as i32 + dx + 3) % 3) as usize;
                    ctx.audio.play(Sfx::MenuMove);
                }
                if b {
                    ctx.audio.play(Sfx::MenuBack);
                    step = if sel == CUSTOM_CELL { 2 } else { 0 };
                } else if a {
                    ctx.audio.play(Sfx::MenuOk);
                    let sv = &mut ctx.save.data;
                    sv.last_cell = sel as u8;
                    sv.last_difficulty = diff as u8;
                    sv.custom_name = name;
                    sv.custom_style = style as u8;
                    sv.cells_played |= 1 << sel;
                    ctx.save.write();
                    fade_out_wait(ctx, &mut text, None);
                    ctx.audio.music(Music::None);
                    let seed = ctx.frame.wrapping_mul(2654435761) ^ 0x9e37_79b9;
                    let needle = if sel == CUSTOM_CELL { style } else { CELLS[sel].style };
                    return Scene::Play(Config { mode, needle, cell: sel, difficulty: diff, seed });
                }
            }
        }
        if dirty {
            dirty = false;
            text.print_center(1, if mode == MODE_ENDLESS { "  ENDLESS: CHOOSE A CELL  " } else { "  CHOOSE YOUR REBEL CELL  " }, PAL_GOLD);
            for i in 0..9 {
                let (x, y) = slot_pos(i);
                text.panel(x, y, 5, 5, if i == sel { PAL_SEL } else { PAL_WHITE });
            }
            text.panel(0, 13, 30, 6, PAL_WHITE);
            text.opaque = true;
            let c = &CELLS[sel];
            for y in 14..18 {
                text.print(1, y, "                            ", PAL_WHITE);
            }
            match step {
                0 => {
                    let nm = if sel == CUSTOM_CELL { core::str::from_utf8(&name).unwrap_or("").trim_end() } else { c.name };
                    text.print(2, 14, nm, PAL_GOLD);
                    if sel != CUSTOM_CELL {
                        text.print(28 - c.leader.len() as i32, 14, c.leader, PAL_CYAN);
                    }
                    text.print(2, 15, c.motto, PAL_WHITE);
                    text.print(2, 17, c.perk, PAL_LIME);
                }
                1 | 2 => {
                    text.print(2, 14, "NAME", if step == 1 { PAL_CYAN } else { PAL_GREY });
                    for (i, &ch) in name.iter().enumerate() {
                        let st = [ch];
                        let pal = if step == 1 && i == npos { PAL_CYAN } else { PAL_WHITE };
                        text.print(8 + i as i32, 14, core::str::from_utf8(&st).unwrap_or("?"), pal);
                    }
                    text.print(2, 16, "STYLE", if step == 2 { PAL_CYAN } else { PAL_GREY });
                    let nd = &NEEDLES[style];
                    let mut s = SBuf::new();
                    s.s("< ").s(nd.name).s(" >");
                    text.print(8, 16, s.as_str(), if step == 2 { PAL_GOLD } else { PAL_WHITE });
                    text.print(8, 17, nd.desc1, PAL_GREY);
                }
                _ => {
                    let (dn, dd, hp) = DIFFICULTIES[diff];
                    let nd = &NEEDLES[if sel == CUSTOM_CELL { style } else { c.style }];
                    let hearts = (hp + nd.hearts + c.hearts).max(1);
                    text.print(2, 14, "DIFFICULTY", PAL_GREY);
                    let mut s = SBuf::new();
                    s.s("< ").s(dn).s(" >");
                    text.print(14, 14, s.as_str(), if diff == 2 { PAL_RED } else if diff == 0 { PAL_LIME } else { PAL_GOLD });
                    text.print(2, 15, dd, PAL_WHITE);
                    text.print(2, 17, "HEARTS", PAL_GREY);
                    for k in 0..hearts.min(8) {
                        text.put(9 + k, 17, T_HEART, PAL_RED);
                    }
                }
            }
            text.opaque = false;
            let hint = match step {
                0 => "  A: CHOOSE   B: BACK  ",
                1 => "UP/DOWN: LETTER  A: NEXT",
                2 => " LEFT/RIGHT: STYLE  A: OK",
                _ => "  A: START    B: BACK  ",
            };
            text.clear_rect(0, 19, 30, 1);
            text.print_center(19, hint, PAL_GREY);
        }
        let sel_now = sel;
        present(ctx, &mut text, None, |frame| {
            for i in 0..9 {
                let (x, y) = slot_pos(i);
                let talking = i == sel_now && (t / 6) % 4 == 0;
                let f = CELLS[i].portrait as usize * 2 + talking as usize;
                let bob = if i == sel_now { ((t / 10) % 2) as i32 } else { 0 };
                Object::new(a::PORTRAITS.sprite(f)).set_pos((x * 8 + 4, y * 8 + 4 - bob)).set_priority(Priority::P0).show(frame);
            }
        });
    }
}

// ---------------------------------------------------------------- daily seed
fn daily(ctx: &mut Ctx) -> Scene {
    let mut text = Text::new(Priority::P0);
    ctx.fader.fade_in(2);
    const SYMS: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789";
    let mut code = ctx.save.data.daily_code;
    let mut pos = 0usize;
    let mut rep_x = 0;
    let mut rep_y = 0;
    let mut dirty = true;
    loop {
        ctx.tick();
        let dx = ctx.nav_x(&mut rep_x);
        if dx != 0 {
            pos = ((pos as i32 + dx + 4) % 4) as usize;
            ctx.audio.play(Sfx::MenuMove);
            dirty = true;
        }
        let dy = ctx.nav_y(&mut rep_y);
        if dy != 0 {
            let i = SYMS.iter().position(|&c| c == code[pos]).unwrap_or(0) as i32;
            code[pos] = SYMS[((i - dy + SYMS.len() as i32) % SYMS.len() as i32) as usize];
            ctx.audio.play(Sfx::MenuMove);
            dirty = true;
        }
        if ctx.back() {
            ctx.audio.play(Sfx::MenuBack);
            fade_out_wait(ctx, &mut text, None);
            return Scene::Title(true);
        }
        if ctx.pressed(Button::A) || ctx.pressed(Button::Start) {
            ctx.audio.play(Sfx::MenuOk);
            ctx.save.data.daily_code = code;
            ctx.save.write();
            let mut seed: u32 = 2166136261;
            for c in code {
                seed = (seed ^ c as u32).wrapping_mul(16777619);
            }
            fade_out_wait(ctx, &mut text, None);
            ctx.audio.music(Music::None);
            return Scene::Play(Config { mode: MODE_DAILY, needle: CELLS[5].style, cell: 5, difficulty: 1, seed });
        }
        if dirty {
            dirty = false;
            text.clear();
            text.print_center(2, "SEED RUN", PAL_GOLD);
            text.print_center(4, "SHARE A CODE WITH FRIENDS", PAL_GREY);
            text.print_center(5, "SAME CODE, SAME RUN", PAL_GREY);
            text.panel(8, 7, 14, 6, PAL_SEL);
            for i in 0..4 {
                let s = [code[i]];
                let st = core::str::from_utf8(&s).unwrap_or("?");
                text.big(10 + 3 * i as i32, 9, st, if i == pos { PAL_CYAN } else { PAL_WHITE });
                if i == pos {
                    text.put(10 + 3 * i as i32 + 1, 8, T_ARROW_U, PAL_CYAN);
                    text.put(10 + 3 * i as i32 + 1, 11, T_ARROW_D, PAL_CYAN);
                }
            }
            text.print_center(15, "AS FERRIX, STANDARD", PAL_WHITE);
            let best = ctx.save.seed_best(code);
            let mut s = SBuf::new();
            s.s("BEST FOR THIS CODE ").n(best);
            text.print_center(16, s.as_str(), PAL_GOLD);
            text.print_center(18, "A: START   B: BACK", PAL_GREY);
        }
        present(ctx, &mut text, None, |_| {});
    }
}

// ------------------------------------------------------------------ results
fn results(ctx: &mut Ctx, r: RunResult, cfg: Config) -> Scene {
    let mut text = Text::new(Priority::P0);
    text.clear();
    ctx.audio.music(Music::Results);
    ctx.fader.fade_in(1);
    ctx.set_sector_palette(0);

    // unlocks
    let mut new_ach = r.new_ach;
    let mut unlock_ach = |ctx: &mut Ctx, a: usize| {
        if !ctx.save.has_ach(a) {
            ctx.save.data.achievements |= 1 << a;
            new_ach |= 1 << a;
        }
    };
    let new_needle: Option<usize> = None;
    if r.cleared {
        ctx.save.data.cleared_run = true;
        unlock_ach(ctx, ACH_CLEAR);
        if r.difficulty == 2 {
            unlock_ach(ctx, ACH_FRAYED);
        }
    }
    if ctx.save.data.cells_played & 0xff == 0xff {
        unlock_ach(ctx, ACH_COLLECT);
    }
    if cfg.mode == MODE_DAILY {
        ctx.save.record_seed(ctx.save.data.daily_code, r.score);
    }
    let rank = ctx.save.qualifies(cfg.mode, r.score);
    ctx.save.write();

    let mut initials = ctx.save.data.last_initials;
    let mut ipos = 0usize;
    let mut entering = rank.is_some();
    let mut rep_x = 0;
    let mut rep_y = 0;
    let mut t: u32 = 0;
    let mut dirty = true;
    const SYMS: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789 ";

    // count-up animation for score
    let mut shown: u32 = 0;
    loop {
        ctx.tick();
        t += 1;
        if shown < r.score {
            shown = (shown + 1 + r.score / 60).min(r.score);
            text.opaque = true;
            text.number(26, 5, shown, 8, b'0', PAL_GOLD);
            text.opaque = false;
            if t % 4 == 0 {
                ctx.audio.play(Sfx::MenuMove);
            }
        }
        if entering {
            let dx = ctx.nav_x(&mut rep_x);
            if dx != 0 {
                ipos = ((ipos as i32 + dx + 3) % 3) as usize;
                dirty = true;
                ctx.audio.play(Sfx::MenuMove);
            }
            let dy = ctx.nav_y(&mut rep_y);
            if dy != 0 {
                let i = SYMS.iter().position(|&c| c == initials[ipos]).unwrap_or(0) as i32;
                initials[ipos] = SYMS[((i - dy + SYMS.len() as i32) % SYMS.len() as i32) as usize];
                dirty = true;
                ctx.audio.play(Sfx::MenuMove);
            }
            if ctx.pressed(Button::A) {
                if ipos < 2 {
                    ipos += 1;
                    dirty = true;
                    ctx.audio.play(Sfx::MenuOk);
                } else {
                    entering = false;
                    ctx.save.insert_score(cfg.mode, rank.unwrap(), ScoreEntry { score: r.score, initials, wave: r.wave.min(255) as u8, needle: cfg.cell as u8 });
                    ctx.save.data.last_initials = initials;
                    ctx.save.write();
                    ctx.audio.play(Sfx::Achieve);
                    dirty = true;
                }
            } else if ctx.pressed(Button::B) && ipos > 0 {
                ipos -= 1;
                dirty = true;
            }
        } else if t > 30 && (ctx.pressed(Button::A) || ctx.pressed(Button::Start)) {
            ctx.audio.play(Sfx::MenuOk);
            fade_out_wait(ctx, &mut text, None);
            return Scene::Title(true);
        } else if t > 30 && ctx.pressed(Button::Select) {
            // quick retry
            ctx.audio.play(Sfx::MenuOk);
            fade_out_wait(ctx, &mut text, None);
            let mut c = cfg;
            if c.mode != MODE_DAILY {
                c.seed = c.seed.wrapping_mul(747796405).wrapping_add(ctx.frame);
            }
            return Scene::Play(c);
        }
        if dirty {
            dirty = false;
            text.clear();
            text.big_center(1, if r.cleared { "UNITED!" } else { "RESULTS" }, if r.cleared { PAL_GOLD } else { PAL_CYAN });
            text.panel(3, 4, 24, 9, PAL_WHITE);
            text.opaque = true;
            text.print(5, 5, "SCORE", PAL_WHITE);
            text.number(26, 5, shown, 8, b'0', PAL_GOLD);
            let secs = r.frames / 60;
            let mut tm = SBuf::new();
            tm.n(secs / 60).s(":").n_pad(secs % 60, 2);
            let left: [(&str, u32); 3] = [("WAVE", r.wave), ("FOES", r.kills), ("COMBO", r.max_combo)];
            let right: [(&str, u32); 3] = [("TIME", 0), ("STITCH", r.best_stitch), ("LEADERS", r.knots)];
            for i in 0..3 {
                let y = 7 + 2 * i as i32;
                text.print(5, y, left[i].0, PAL_GREY);
                text.number(14, y, left[i].1, 0, b' ', PAL_WHITE);
                text.print(16, y, right[i].0, PAL_GREY);
                if i == 0 {
                    text.print(26 - tm.len as i32, y, tm.as_str(), PAL_WHITE);
                } else {
                    text.number(26, y, right[i].1, 0, b' ', PAL_WHITE);
                }
            }
            text.opaque = false;
            if entering {
                let mut s = SBuf::new();
                s.s("NEW RECORD! RANK ").n(rank.unwrap_or(0) as u32 + 1);
                text.print_center(14, s.as_str(), PAL_GOLD);
                for i in 0..3 {
                    let ch = [initials[i]];
                    let st = core::str::from_utf8(&ch).unwrap_or("?");
                    text.big(11 + 3 * i as i32, 15, st, if i == ipos { PAL_CYAN } else { PAL_WHITE });
                }
                text.print_center(18, "ENTER INITIALS", PAL_GREY);
            } else {
                // up to two lines of news, with a gap between them
                let mut lines: alloc::vec::Vec<(SBuf, u8)> = alloc::vec::Vec::new();
                if rank.is_some() {
                    let mut s = SBuf::new();
                    s.s("RECORD SAVED!");
                    lines.push((s, PAL_GOLD));
                }
                if let Some(n) = new_needle {
                    let mut s = SBuf::new();
                    s.s("NEW NEEDLE: ").s(NEEDLES[n].name);
                    lines.push((s, PAL_LIME));
                }
                for i in 0..12 {
                    if new_ach & (1 << i) != 0 {
                        let mut s = SBuf::new();
                        s.s("FEAT: ").s(ACHIEVEMENTS[i].0);
                        lines.push((s, PAL_GOLD));
                    }
                }
                let extra = lines.len().saturating_sub(2);
                for (k, (l, pal)) in lines.iter().take(2).enumerate() {
                    let y = 14 + 2 * k as i32;
                    if k == 1 && extra > 0 {
                        let mut s = SBuf::new();
                        s.s(l.as_str()).s(" +").n(extra as u32);
                        text.print_center(y, s.as_str(), *pal);
                    } else {
                        text.print_center(y, l.as_str(), *pal);
                    }
                }
                text.print_center(19, "A: MENU  SELECT: RETRY", PAL_GREY);
            }
        }
        present(ctx, &mut text, None, |frame| {
            if entering && (t / 8) % 2 == 0 {
                Object::new(a::CURSOR.sprite(0))
                    .set_pos(((11 + 3 * ipos as i32) * 8, 17 * 8 + 1))
                    .set_priority(Priority::P0)
                    .show(frame);
            }
        });
    }
}

// ------------------------------------------------------------------ records
fn records(ctx: &mut Ctx) -> Scene {
    let mut text = Text::new(Priority::P0);
    ctx.fader.fade_in(2);
    let mut page = 0usize;
    let pages = 6;
    let mut rep = 0;
    let mut dirty = true;
    loop {
        ctx.tick();
        let d = ctx.nav_x(&mut rep);
        if d != 0 {
            page = ((page as i32 + d + pages) % pages) as usize;
            ctx.audio.play(Sfx::MenuMove);
            dirty = true;
        }
        if ctx.back() || ctx.pressed(Button::A) {
            ctx.audio.play(Sfx::MenuBack);
            fade_out_wait(ctx, &mut text, None);
            return Scene::Title(true);
        }
        if dirty {
            dirty = false;
            text.clear();
            let titles = ["RUN SCORES", "ENDLESS SCORES", "SEED SCORES", "FEATS 1/2", "FEATS 2/2", "LIFETIME"];
            text.put(1, 1, T_ARROW_L, PAL_CYAN);
            text.put(28, 1, T_ARROW_R, PAL_CYAN);
            text.print_center(1, titles[page], PAL_GOLD);
            match page {
                0..=2 => {
                    text.print(3, 4, "RANK", PAL_GREY);
                    text.print(9, 4, "NAME", PAL_GREY);
                    text.print(15, 4, "WAVE", PAL_GREY);
                    text.print(21, 4, "SCORE", PAL_GREY);
                    for i in 0..5 {
                        let e = ctx.save.data.scores[page][i];
                        let y = 6 + 2 * i as i32;
                        let pal = if i == 0 { PAL_GOLD } else { PAL_WHITE };
                        text.number(5, y, i as u32 + 1, 0, b' ', pal);
                        if e.score > 0 {
                            let st = core::str::from_utf8(&e.initials).unwrap_or("???");
                            text.print(9, y, st, pal);
                            text.number(18, y, e.wave as u32, 0, b' ', PAL_CYAN);
                            text.number(27, y, e.score, 8, b'0', pal);
                        } else {
                            text.print(9, y, "---", PAL_GREY);
                            text.print(19, y, "--------", PAL_GREY);
                        }
                    }
                }
                3 | 4 => {
                    let base = (page - 3) * 6;
                    for k in 0..6 {
                        let i = base + k;
                        let (name, desc) = ACHIEVEMENTS[i];
                        let y = 3 + 2 * k as i32;
                        let got = ctx.save.has_ach(i);
                        text.put(2, y, if got { T_STAR } else { T_DOT }, if got { PAL_GOLD } else { PAL_GREY });
                        text.print(4, y, name, if got { PAL_GOLD } else { PAL_WHITE });
                        text.print(4, y + 1, desc, PAL_GREY);
                    }
                    let got = (0..12).filter(|&i| ctx.save.has_ach(i)).count() as u32;
                    let mut s = SBuf::new();
                    s.n(got).s("/12 UNLOCKED");
                    text.print_center(16, s.as_str(), PAL_CYAN);
                }
                _ => {
                    let st = ctx.save.data.stats;
                    let rows: [(&str, u32); 8] = [
                        ("RUNS STARTED", st.runs),
                        ("FOES UNRAVELLED", st.kills),
                        ("LOOPS STITCHED", st.stitches),
                        ("BEST STITCH", st.best_stitch),
                        ("LEADERS BEATEN", st.knots),
                        ("WAVES CLEARED", st.waves),
                        ("BEST COMBO", st.best_combo),
                        ("MINUTES PLAYED", st.frames / 3600),
                    ];
                    for (i, (l, v)) in rows.iter().enumerate() {
                        let y = 3 + 2 * i as i32;
                        text.print(3, y, l, PAL_GREY);
                        text.number(27, y, *v, 0, b' ', PAL_WHITE);
                    }
                }
            }
            text.print_center(19, "LEFT/RIGHT: PAGE  B: BACK", PAL_GREY);
        }
        present(ctx, &mut text, None, |_| {});
    }
}

// ------------------------------------------------------------------ options
fn options(ctx: &mut Ctx) -> Scene {
    let mut text = Text::new(Priority::P0);
    ctx.fader.fade_in(2);
    let mut sel = 0usize;
    let mut rep_y = 0;
    let mut rep_x = 0;
    let mut dirty = true;
    let mut confirm_erase = 0;
    const N: usize = 6;
    loop {
        ctx.tick();
        let dy = ctx.nav_y(&mut rep_y);
        if dy != 0 {
            sel = ((sel as i32 + dy + N as i32) % N as i32) as usize;
            ctx.audio.play(Sfx::MenuMove);
            confirm_erase = 0;
            dirty = true;
        }
        let dx = ctx.nav_x(&mut rep_x);
        let o = &mut ctx.save.data.options;
        let mut changed = false;
        if dx != 0 {
            match sel {
                0 => {
                    o.music = (o.music as i32 + dx).clamp(0, 4) as u8;
                    changed = true;
                }
                1 => {
                    o.sfx = (o.sfx as i32 + dx).clamp(0, 4) as u8;
                    changed = true;
                }
                2 => {
                    o.shake = !o.shake;
                    changed = true;
                }
                3 => {
                    o.flashes = !o.flashes;
                    changed = true;
                }
                _ => {}
            }
        }
        let a_pressed = ctx.pressed(Button::A);
        if a_pressed {
            let o = &mut ctx.save.data.options;
            match sel {
                2 => {
                    o.shake = !o.shake;
                    changed = true;
                }
                3 => {
                    o.flashes = !o.flashes;
                    changed = true;
                }
                4 => {
                    confirm_erase += 1;
                    if confirm_erase >= 3 {
                        ctx.save.erase();
                        confirm_erase = 0;
                        ctx.audio.play(Sfx::Hurt);
                    } else {
                        ctx.audio.play(Sfx::MenuMove);
                    }
                    dirty = true;
                }
                _ => {}
            }
        }
        if changed {
            ctx.audio.play(Sfx::MenuOk);
            dirty = true;
        }
        if ctx.back() || (a_pressed && sel == 5) {
            ctx.audio.play(Sfx::MenuBack);
            ctx.save.write();
            fade_out_wait(ctx, &mut text, None);
            return Scene::Title(true);
        }
        if dirty {
            dirty = false;
            text.clear();
            text.print_center(2, "OPTIONS", PAL_GOLD);
            let o = ctx.save.data.options;
            let labels = ["MUSIC", "SOUND FX", "SCREEN SHAKE", "FLASHES", "ERASE SAVE", "BACK"];
            for (i, l) in labels.iter().enumerate() {
                let y = 5 + 2 * i as i32;
                let pal = if i == sel { PAL_CYAN } else { PAL_WHITE };
                text.print(4, y, l, pal);
                match i {
                    0 | 1 => {
                        let v = if i == 0 { o.music } else { o.sfx };
                        for k in 0..4 {
                            text.put(18 + k, y, if k < v as i32 { T_BAR_FULL } else { T_BAR_EMPTY }, if i == sel { PAL_CYAN } else { PAL_GREY });
                        }
                    }
                    2 => {
                        text.print(18, y, if o.shake { "ON" } else { "OFF" }, pal);
                    }
                    3 => {
                        text.print(18, y, if o.flashes { "FULL" } else { "REDUCED" }, pal);
                    }
                    4 => {
                        if confirm_erase == 1 {
                            text.print(18, y, "SURE?", PAL_RED);
                        } else if confirm_erase == 2 {
                            text.print(18, y, "REALLY?", PAL_RED);
                        }
                    }
                    _ => {}
                }
            }
            text.print_center(18, "LEFT/RIGHT: CHANGE  B: BACK", PAL_GREY);
        }
        let s = sel as i32;
        present(ctx, &mut text, None, |frame| {
            Object::new(a::CURSOR.sprite(0)).set_pos((8, (5 + 2 * s) * 8)).set_priority(Priority::P0).show(frame);
        });
    }
}

// ------------------------------------------------------------------ credits
const CREDITS: &[(&str, u8)] = &[
    ("SAW GERRERA'S", PAL_GREY),
    ("LEFTIST INFIGHTING", PAL_GOLD),
    ("SIMULATOR", PAL_GOLD),
    ("ANDOR EDITION", PAL_RED),
    ("", 0),
    ("A NON-COMMERCIAL FAN PARODY", PAL_GREY),
    ("BASED ON A MEME", PAL_GREY),
    ("", 0),
    ("", 0),
    ("GAME DESIGN", PAL_CYAN),
    ("CLAUDE FABLE", PAL_WHITE),
    ("", 0),
    ("CODE, ART, SOUND, SCHISMS", PAL_CYAN),
    ("CLAUDE", PAL_WHITE),
    ("", 0),
    ("BUILT WITH", PAL_CYAN),
    ("RUST AND AGB 0.25", PAL_WHITE),
    ("MGBA FOR TESTING", PAL_WHITE),
    ("", 0),
    ("", 0),
    ("STAR WARS AND ANDOR", PAL_GREY),
    ("AND ALL RELATED CHARACTERS", PAL_GREY),
    ("BELONG TO LUCASFILM.", PAL_GREY),
    ("THIS IS AN UNOFFICIAL,", PAL_GREY),
    ("UNAFFILIATED FAN WORK.", PAL_GREY),
    ("", 0),
    ("", 0),
    ("NO CELLS WERE UNITED", PAL_WHITE),
    ("IN THE MAKING OF THIS GAME", PAL_WHITE),
    ("", 0),
    ("", 0),
    ("ONE WAY OUT.", PAL_MAGENTA),
];

fn credits(ctx: &mut Ctx) -> Scene {
    let mut text = Text::new(Priority::P0);
    text.clear();
    ctx.fader.fade_in(2);
    let total = CREDITS.len() as i32 + 22;
    let mut scroll: i32 = 0;
    let mut written_up_to: i32 = -1;
    loop {
        ctx.tick();
        let speed = if ctx.input.is_pressed(Button::A) { 4 } else { 1 };
        if ctx.frame % 2 == 0 {
            scroll += speed;
        }
        // rows enter from the bottom; the text layer is 32 rows tall and wraps
        let bottom_row = (scroll + 160) / 8;
        while written_up_to < bottom_row {
            written_up_to += 1;
            let line = written_up_to - 20;
            let y = written_up_to.rem_euclid(32);
            text.clear_rect(0, y, 30, 1);
            if line >= 0 && (line as usize) < CREDITS.len() {
                let (s, pal) = CREDITS[line as usize];
                if !s.is_empty() {
                    text.print_center(y, s, pal);
                }
            }
        }
        text.bg.set_scroll_pos((0, scroll.rem_euclid(256)));
        if ctx.back() || ctx.pressed(Button::Start) || scroll / 8 > total + 10 {
            ctx.audio.play(Sfx::MenuBack);
            fade_out_wait(ctx, &mut text, None);
            text.bg.set_scroll_pos((0, 0));
            return Scene::Title(true);
        }
        let t = ctx.frame;
        present(ctx, &mut text, None, |frame| {
            // a needle drifting across
            let x = ((t / 2) % 300) as i32 - 30;
            let m = AffineMatrixObject::new(AffineMatrix::from_rotation(F::new(0)));
            ObjectAffine::new(a::NEEDLE.sprite(0), m, AffineMode::Affine).set_pos((x, 140)).set_priority(Priority::P1).show(frame);
        });
    }
}

// ------------------------------------------------------------------- how to
fn howto(ctx: &mut Ctx, then_play: bool) -> Scene {
    let mut text = Text::new(Priority::P0);
    let mut canvas = Canvas::new();
    ctx.fader.fade_in(2);
    let mut page = 0usize;
    const PAGES: usize = 4;
    let mut t: u32 = 0;
    let mut dirty = true;
    // demo loop points
    let loop_pts: [(i32, i32); 5] = [(70, 40), (140, 32), (170, 72), (120, 100), (60, 86)];
    loop {
        ctx.tick();
        t += 1;
        let mut rep = 0;
        let mut next = ctx.pressed(Button::A) || ctx.pressed(Button::Right);
        let prev = ctx.pressed(Button::Left) || ctx.pressed(Button::B);
        let _ = &mut rep;
        if ctx.pressed(Button::Start) {
            next = true;
            page = PAGES - 1;
        }
        if next {
            ctx.audio.play(Sfx::MenuMove);
            if page + 1 >= PAGES {
                ctx.save.data.seen_howto = true;
                ctx.save.write();
                fade_out_wait(ctx, &mut text, Some(&canvas.bg));
                return if then_play { Scene::Select(MODE_RUN) } else { Scene::Title(true) };
            }
            page += 1;
            t = 0;
            dirty = true;
        } else if prev {
            if page == 0 {
                fade_out_wait(ctx, &mut text, Some(&canvas.bg));
                return Scene::Title(true);
            }
            page -= 1;
            t = 0;
            dirty = true;
            ctx.audio.play(Sfx::MenuMove);
        }
        if dirty {
            dirty = false;
            text.clear();
            canvas.clear();
            let mut s = SBuf::new();
            s.s("HOW TO PLAY  ").n(page as u32 + 1).s("/").n(PAGES as u32);
            text.print_center(1, s.as_str(), PAL_GOLD);
            let lines: [&str; 4] = match page {
                0 => ["MOVE WITH THE D-PAD.", "PRESS A TO DASH. DASHING", "MAKES YOU INVULNERABLE", "AND CUTS THROUGH FOES."],
                1 => ["EVERY DASH LAYS THREAD.", "CROSS YOUR OWN THREAD", "TO CLOSE A LOOP. RIVALS", "INSIDE ARE STITCHED UP!"],
                2 => ["BIG LOOPS SCORE BIG.", "THREAD BURNS FOES THAT", "TOUCH IT. B FIRES A PULSE", "THAT CLEARS SHOTS."],
                _ => ["CLEAR WAVES TO CHOOSE", "NEW THREADS (UPGRADES).", "EVERY 5TH WAVE, A RIVAL", "LEADER. LOOP THEIR CORE."],
            };
            for (i, l) in lines.iter().enumerate() {
                text.print_center(14 + i as i32, l, if i == 0 { PAL_CYAN } else { PAL_WHITE });
            }
            text.print_center(19, "A: NEXT  B: BACK  START: SKIP", PAL_GREY);
        }
        // animate demo
        let mut sprites: [(u8, i32, i32, usize); 8] = [(0, 0, 0, 0); 8];
        let mut ns = 0;
        match page {
            0 => {
                let cyc = t % 120;
                let x = if cyc < 60 { 60 + cyc as i32 } else if cyc < 68 { 120 + (cyc as i32 - 60) * 8 } else { 184 };
                sprites[ns] = (0, x, 70, if (60..68).contains(&cyc) { 1 } else { 0 });
                ns += 1;
                if cyc < 64 {
                    sprites[ns] = (1, 170, 70, ((t / 16) % 2) as usize);
                    ns += 1;
                }
                if cyc == 0 {
                    canvas.clear();
                }
                if (60..68).contains(&cyc) {
                    let x0 = 120 + (cyc as i32 - 60) * 8;
                    canvas.line(x0, 70, x0 + 8, 70, 1, 2);
                }
            }
            1 | 2 => {
                let cyc = t % 200;
                let seg = (cyc / 25) as usize;
                if cyc == 0 {
                    canvas.clear();
                }
                if seg < 5 && cyc % 25 == 0 {
                    let a = loop_pts[seg];
                    let b = loop_pts[(seg + 1) % 5];
                    canvas.line(a.0, a.1, b.0, b.1, 1, 2);
                }
                if cyc == 125 {
                    canvas.fill_poly(&loop_pts, 15);
                    ctx.audio.play(Sfx::Stitch);
                }
                if cyc == 140 {
                    canvas.clear();
                }
                let pos = loop_pts[seg.min(4)];
                sprites[ns] = (0, pos.0, pos.1, 0);
                ns += 1;
                if cyc < 125 {
                    sprites[ns] = (1, 110, 62, ((t / 16) % 2) as usize);
                    ns += 1;
                    sprites[ns] = (2, 135, 68, ((t / 16) % 2) as usize);
                    ns += 1;
                    if page == 2 {
                        sprites[ns] = (3, 95, 78, ((t / 16) % 2) as usize);
                        ns += 1;
                    }
                }
            }
            _ => {
                sprites[ns] = (4, 120, 80, ((t / 12) % 2) as usize);
                ns += 1;
            }
        }
        let flash_c = if t % 200 > 125 && t % 200 < 140 { 0x7fff } else { 0x0c00 };
        ctx.gfx.set_background_palette_colour(crate::assets::BGPAL_THREAD as usize, 15, Rgb15(flash_c));
        present(ctx, &mut text, Some(&canvas.bg), |frame| {
            for &(k, x, y, f) in sprites[..ns].iter() {
                match k {
                    0 => {
                        let m = AffineMatrixObject::new(AffineMatrix::from_rotation(F::new(0)));
                        ObjectAffine::new(a::NEEDLE.sprite(f), m, AffineMode::Affine).set_pos((x - 8, y - 8)).set_priority(Priority::P1).show(frame);
                    }
                    1 => Object::new(a::DRIFTER.sprite(f)).set_pos((x - 8, y - 8)).set_priority(Priority::P1).show(frame),
                    2 => Object::new(a::SPITTER.sprite(f)).set_pos((x - 8, y - 8)).set_priority(Priority::P1).show(frame),
                    3 => Object::new(a::BULWARK.sprite(f)).set_pos((x - 8, y - 8)).set_priority(Priority::P1).show(frame),
                    _ => {
                        let m = AffineMatrixObject::new(AffineMatrix::from_rotation(F::new(t as i32) / 300));
                        ObjectAffine::new(a::BOSS_CORE.sprite(f), m, AffineMode::AffineDouble).set_pos((x - 64, y - 64)).set_priority(Priority::P1).show(frame);
                    }
                };
            }
        });
    }
}

#[allow(dead_code)]
fn unused(_: Num<i32, 8>) {}
