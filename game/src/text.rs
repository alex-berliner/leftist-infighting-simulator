//! Tile-based text and UI drawing on a regular background.
use agb::display::{
    Priority,
    tiled::{RegularBackground, RegularBackgroundSize, TileEffect, TileFormat, TileSetting},
};

use crate::assets::UI_TILES;
use crate::res::gfx::*;

pub struct Text {
    pub bg: RegularBackground,
    /// Shadow of what is on each cell (0 = blank, else tile | pal << 12 | 1 << 16) to skip redundant writes.
    cells: alloc::boxed::Box<[u32; 1024]>,
    /// Desired cell contents; differences are written by `flush` within a per-frame budget.
    want: alloc::boxed::Box<[u32; 1024]>,
    queued: alloc::boxed::Box<[bool; 1024]>,
    queue: alloc::vec::Vec<u16>,
    pub budget: usize,
    /// Draw text with an opaque panel-coloured background (for text on panels).
    pub opaque: bool,
}

#[inline]
pub fn setting(tile: u16, pal: u8) -> TileSetting {
    TileSetting::new(tile, TileEffect::new(false, false, pal))
}

pub fn char_tile(c: u8) -> u16 {
    let c = c.to_ascii_uppercase();
    if (32..96).contains(&c) { 1 + (c - 32) as u16 } else { 1 + (b'?' - 32) as u16 }
}

impl Text {
    pub fn new(priority: Priority) -> Self {
        let bg = RegularBackground::new(priority, RegularBackgroundSize::Background32x32, TileFormat::FourBpp);
        Text {
            bg,
            cells: alloc::boxed::Box::new([0; 1024]),
            want: alloc::boxed::Box::new([0; 1024]),
            queued: alloc::boxed::Box::new([false; 1024]),
            queue: alloc::vec::Vec::with_capacity(256),
            budget: 48,
            opaque: false,
        }
    }

    #[inline]
    fn set(&mut self, i: usize, v: u32) {
        self.want[i] = v;
        if !self.queued[i] && self.cells[i] != v {
            self.queued[i] = true;
            self.queue.push(i as u16);
        }
    }

    /// Write pending cells, HUD rows (0..=2) first. Call once per frame.
    pub fn flush(&mut self) {
        self.flush_n(self.budget);
    }

    pub fn flush_all(&mut self) {
        self.flush_n(usize::MAX);
    }

    pub fn flush_n_pub(&mut self, n: usize) {
        self.flush_n(n);
    }

    pub fn pending_count(&self) -> usize {
        self.queue.len()
    }

    pub fn pending(&self) -> bool {
        !self.queue.is_empty()
    }

    fn flush_n(&mut self, mut budget: usize) {
        if self.queue.is_empty() {
            return;
        }
        // HUD rows first, then everything else in the order it was requested
        for pass in 0..2 {
            let mut j = 0;
            while j < self.queue.len() && budget > 0 {
                let i = self.queue[j] as usize;
                if i >= 1024 || (pass == 0) != (i < 96) {
                    j += 1;
                    continue;
                }
                self.queue[j] = u16::MAX;
                self.queued[i] = false;
                let v = self.want[i];
                if self.cells[i] != v {
                    self.cells[i] = v;
                    let pos = ((i % 32) as i32, (i / 32) as i32);
                    if v == 0 {
                        self.bg.set_tile(pos, &UI_TILES, TileSetting::BLANK);
                    } else {
                        self.bg.set_tile(pos, &UI_TILES, setting((v & 0xfff) as u16, ((v >> 12) & 0xf) as u8));
                    }
                    budget -= 1;
                }
                j += 1;
            }
        }
        self.queue.retain(|&i| i != u16::MAX);
    }

    #[inline]
    fn idx(x: i32, y: i32) -> usize {
        ((y.rem_euclid(32)) * 32 + x.rem_euclid(32)) as usize
    }

    #[inline]
    pub fn blank(&mut self, x: i32, y: i32) {
        let i = Self::idx(x, y);
        self.set(i, 0);
    }

    pub fn clear(&mut self) {
        self.clear_rect(0, 0, 32, 32);
    }

    pub fn clear_rect(&mut self, x: i32, y: i32, w: i32, h: i32) {
        for yy in y..y + h {
            for xx in x..x + w {
                self.blank(xx, yy);
            }
        }
    }

    #[inline]
    pub fn put(&mut self, x: i32, y: i32, tile: u16, pal: u8) {
        let v = tile as u32 | (pal as u32) << 12 | 1 << 16;
        let i = Self::idx(x, y);
        self.set(i, v);
    }

    pub fn print(&mut self, x: i32, y: i32, s: &str, pal: u8) -> i32 {
        let mut cx = x;
        for &c in s.as_bytes() {
            if self.opaque {
                if c == b' ' {
                    self.put(cx, y, PANEL_BASE + 4, pal);
                } else {
                    self.put(cx, y, char_tile(c) - 1 + OPAQUE_BASE, pal);
                }
            } else if c == b' ' {
                self.blank(cx, y);
            } else {
                self.put(cx, y, char_tile(c), pal);
            }
            cx += 1;
        }
        cx
    }

    pub fn print_center(&mut self, y: i32, s: &str, pal: u8) {
        let x = (30 - s.len() as i32) / 2;
        self.print(x, y, s, pal);
    }

    /// Right-aligned number ending at column `x_end` (exclusive). Pads with `pad` char if width given.
    pub fn number(&mut self, x_end: i32, y: i32, n: u32, width: i32, pad: u8, pal: u8) {
        let mut buf = [0u8; 10];
        let s = fmt_u32(n, &mut buf);
        let len = s.len() as i32;
        let mut x = x_end - len.max(width);
        for _ in 0..(width - len).max(0) {
            if pad == b' ' {
                if self.opaque {
                    self.put(x, y, PANEL_BASE + 4, pal);
                } else {
                    self.blank(x, y);
                }
            } else {
                let t = if self.opaque { char_tile(pad) - 1 + OPAQUE_BASE } else { char_tile(pad) };
                self.put(x, y, t, pal);
            }
            x += 1;
        }
        for &c in s {
            let t = if self.opaque { char_tile(c) - 1 + OPAQUE_BASE } else { char_tile(c) };
            self.put(x, y, t, pal);
            x += 1;
        }
    }

    /// 16x16 big characters (2x2 tiles per char).
    pub fn big(&mut self, x: i32, y: i32, s: &str, pal: u8) {
        let mut cx = x;
        for &c in s.as_bytes() {
            let c = if c == b'x' { c } else { c.to_ascii_uppercase() };
            let idx = BIG_CHARS.iter().position(|&b| b == c).unwrap_or(BIG_CHARS.len() - 1) as u16;
            let base = if self.opaque { BIG_OPAQUE_BASE } else { BIG_BASE } + idx * 4;
            if c == b' ' && self.opaque {
                for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                    self.put(cx + dx, y + dy, PANEL_BASE + 4, pal);
                }
            } else if c == b' ' {
                for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                    self.blank(cx + dx, y + dy);
                }
            } else {
                self.put(cx, y, base, pal);
                self.put(cx + 1, y, base + 1, pal);
                self.put(cx, y + 1, base + 2, pal);
                self.put(cx + 1, y + 1, base + 3, pal);
            }
            cx += 2;
        }
    }

    pub fn big_center(&mut self, y: i32, s: &str, pal: u8) {
        let x = (30 - 2 * s.len() as i32) / 2;
        self.big(x, y, s, pal);
    }

    /// Full-width banner band (rows y0..=y1) with panel edges; text drawn on it should use `opaque`.
    pub fn band(&mut self, y0: i32, y1: i32) {
        for y in y0..=y1 {
            let t = if y == y0 { PANEL_BASE + 1 } else if y == y1 { PANEL_BASE + 7 } else { PANEL_BASE + 4 };
            for x in 0..30 {
                self.put(x, y, t, PAL_WHITE);
            }
        }
    }

    /// 9-slice panel.
    pub fn panel(&mut self, x: i32, y: i32, w: i32, h: i32, pal: u8) {
        for yy in 0..h {
            for xx in 0..w {
                let col = if xx == 0 { 0 } else if xx == w - 1 { 2 } else { 1 };
                let row = if yy == 0 { 0 } else if yy == h - 1 { 2 } else { 1 };
                self.put(x + xx, y + yy, PANEL_BASE + (row * 3 + col) as u16, pal);
            }
        }
    }

    pub fn fill(&mut self, x: i32, y: i32, w: i32, h: i32, tile: u16, pal: u8) {
        for yy in y..y + h {
            for xx in x..x + w {
                self.put(xx, yy, tile, pal);
            }
        }
    }
}

pub fn fmt_u32(mut n: u32, buf: &mut [u8; 10]) -> &[u8] {
    let mut i = buf.len();
    if n == 0 {
        i -= 1;
        buf[i] = b'0';
    }
    while n > 0 {
        i -= 1;
        buf[i] = b'0' + (n % 10) as u8;
        n /= 10;
    }
    &buf[i..]
}

/// Small helper for building strings without allocation churn.
pub struct SBuf {
    pub buf: [u8; 32],
    pub len: usize,
}

impl SBuf {
    pub fn new() -> Self {
        SBuf { buf: [b' '; 32], len: 0 }
    }
    pub fn s(&mut self, s: &str) -> &mut Self {
        for &c in s.as_bytes() {
            if self.len < 32 {
                self.buf[self.len] = c;
                self.len += 1;
            }
        }
        self
    }
    pub fn n(&mut self, n: u32) -> &mut Self {
        let mut b = [0u8; 10];
        let d = fmt_u32(n, &mut b);
        for &c in d {
            if self.len < 32 {
                self.buf[self.len] = c;
                self.len += 1;
            }
        }
        self
    }
    pub fn n_pad(&mut self, n: u32, width: usize) -> &mut Self {
        let mut b = [0u8; 10];
        let d = fmt_u32(n, &mut b);
        for _ in d.len()..width {
            self.s("0");
        }
        self.n(n)
    }
    pub fn as_str(&self) -> &str {
        core::str::from_utf8(&self.buf[..self.len]).unwrap_or("")
    }
}
