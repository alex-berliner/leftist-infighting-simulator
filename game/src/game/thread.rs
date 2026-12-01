//! The needle's thread: vertices, loop detection, and the pixel canvas it is drawn on.
use alloc::vec::Vec;

use agb::display::{
    Priority,
    tiled::{DynamicTile16, RegularBackground, RegularBackgroundSize, TileEffect, TileFormat},
};

use crate::assets::BGPAL_THREAD;

pub const C_CORE: u32 = 1;
pub const C_GLOW: u32 = 2;
pub const C_CONN: u32 = 3;
pub const C_FIELD: u32 = 14;
pub const C_FLASH: u32 = 15;

pub const TOP: i32 = 16;
const CANVAS_TILES: usize = 30 * 18;

/// A 240x160 4bpp canvas made of dynamic tiles on its own background layer.
pub struct Canvas {
    tiles: Vec<DynamicTile16>,
    pub bg: RegularBackground,
    dirty: [u32; 17],
}

impl Canvas {
    pub fn new() -> Self {
        let mut bg = RegularBackground::new(Priority::P2, RegularBackgroundSize::Background32x32, TileFormat::FourBpp);
        let mut tiles = Vec::with_capacity(CANVAS_TILES);
        for i in 0..CANVAS_TILES {
            let t = DynamicTile16::new().fill_with(0);
            bg.set_tile_dynamic16(((i % 30) as i32, 2 + (i / 30) as i32), &t, TileEffect::new(false, false, BGPAL_THREAD));
            tiles.push(t);
        }
        Canvas { tiles, bg, dirty: [0; 17] }
    }

    #[inline]
    fn mark(&mut self, t: usize) {
        self.dirty[t >> 5] |= 1 << (t & 31);
    }

    #[inline]
    pub fn plot(&mut self, x: i32, y: i32, c: u32) {
        if !(0..240).contains(&x) || !(TOP..160).contains(&y) {
            return;
        }
        let t = (((y >> 3) - 2) * 30 + (x >> 3)) as usize;
        let shift = ((x & 7) * 4) as u32;
        let row = (y & 7) as usize;
        let d = self.tiles[t].data_mut();
        d[row] = (d[row] & !(0xf << shift)) | (c << shift);
        self.mark(t);
    }

    #[inline]
    pub fn get(&self, x: i32, y: i32) -> u32 {
        if !(0..240).contains(&x) || !(TOP..160).contains(&y) {
            return 0;
        }
        let t = (((y >> 3) - 2) * 30 + (x >> 3)) as usize;
        let shift = ((x & 7) * 4) as u32;
        (self.tiles[t].data()[(y & 7) as usize] >> shift) & 0xf
    }

    pub fn clear(&mut self) {
        for w in 0..17 {
            let mut bits = self.dirty[w];
            while bits != 0 {
                let b = bits.trailing_zeros();
                bits &= bits - 1;
                let t = (w as u32 * 32 + b) as usize;
                if t < CANVAS_TILES {
                    for v in self.tiles[t].data_mut().iter_mut() {
                        *v = 0;
                    }
                }
            }
            self.dirty[w] = 0;
        }
    }

    /// Thick glowing line: glow cross first then core on top.
    pub fn line(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, core: u32, glow: u32) {
        if glow != 0 {
            bresenham(x0, y0, x1, y1, |x, y| {
                for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                    if self.get(x + dx, y + dy) == 0 {
                        self.plot(x + dx, y + dy, glow);
                    }
                }
            });
        }
        bresenham(x0, y0, x1, y1, |x, y| self.plot(x, y, core));
    }

    /// Dotted thin line.
    pub fn dotted(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, c: u32) {
        let mut i = 0;
        bresenham(x0, y0, x1, y1, |x, y| {
            if i % 3 != 2 && self.get(x, y) == 0 {
                self.plot(x, y, c);
            }
            i += 1;
        });
    }

    /// Scanline polygon fill.
    pub fn fill_poly(&mut self, pts: &[(i32, i32)], c: u32) {
        if pts.len() < 3 {
            return;
        }
        let ymin = pts.iter().map(|p| p.1).min().unwrap().max(TOP);
        let ymax = pts.iter().map(|p| p.1).max().unwrap().min(159);
        let mut xs: Vec<i32> = Vec::with_capacity(16);
        let word = c * 0x1111_1111;
        for y in ymin..=ymax {
            xs.clear();
            let n = pts.len();
            for i in 0..n {
                let (ax, ay) = pts[i];
                let (bx, by) = pts[(i + 1) % n];
                // half-open rule on y to avoid double counting vertices
                if (ay <= y && by > y) || (by <= y && ay > y) {
                    let x = ax + (y - ay) * (bx - ax) / (by - ay);
                    xs.push(x);
                }
            }
            xs.sort_unstable();
            let mut k = 0;
            while k + 1 < xs.len() {
                let a = xs[k].max(0);
                let b = xs[k + 1].min(239);
                let mut x = a;
                while x <= b {
                    if x & 7 == 0 && x + 7 <= b {
                        let t = (((y >> 3) - 2) * 30 + (x >> 3)) as usize;
                        self.tiles[t].data_mut()[(y & 7) as usize] = word;
                        self.mark(t);
                        x += 8;
                    } else {
                        self.plot(x, y, c);
                        x += 1;
                    }
                }
                k += 2;
            }
        }
    }
}

pub fn bresenham(mut x0: i32, mut y0: i32, x1: i32, y1: i32, mut f: impl FnMut(i32, i32)) {
    let dx = (x1 - x0).abs();
    let dy = -(y1 - y0).abs();
    let sx = if x0 < x1 { 1 } else { -1 };
    let sy = if y0 < y1 { 1 } else { -1 };
    let mut err = dx + dy;
    let mut guard = 0;
    loop {
        f(x0, y0);
        if x0 == x1 && y0 == y1 {
            break;
        }
        guard += 1;
        if guard > 600 {
            break;
        }
        let e2 = 2 * err;
        if e2 >= dy {
            err += dy;
            x0 += sx;
        }
        if e2 <= dx {
            err += dx;
            y0 += sy;
        }
    }
}

#[derive(Clone, Copy)]
pub struct Vertex {
    pub x: i32,
    pub y: i32,
    pub born: u32,
    /// The edge ending at this vertex was laid by a dash (bright, burns) rather than a connector.
    pub dash_end: bool,
}

pub struct Thread {
    pub verts: Vec<Vertex>,
    pub dirty: bool,
    /// Last point drawn for the live dash edge.
    pub live_from: Option<(i32, i32)>,
}

/// Segment intersection. Returns the intersection point if segments (p1,p2) and (p3,p4) properly cross.
pub fn seg_intersect(p1: (i32, i32), p2: (i32, i32), p3: (i32, i32), p4: (i32, i32)) -> Option<(i32, i32)> {
    let d1 = (p2.0 - p1.0, p2.1 - p1.1);
    let d2 = (p4.0 - p3.0, p4.1 - p3.1);
    let den = d1.0 * d2.1 - d1.1 * d2.0;
    if den == 0 {
        return None;
    }
    let e = (p3.0 - p1.0, p3.1 - p1.1);
    let t_num = e.0 * d2.1 - e.1 * d2.0;
    let u_num = e.0 * d1.1 - e.1 * d1.0;
    let (t_num, u_num, den) = if den < 0 { (-t_num, -u_num, -den) } else { (t_num, u_num, den) };
    if t_num < 0 || t_num > den || u_num < 0 || u_num > den {
        return None;
    }
    Some((p1.0 + d1.0 * t_num / den, p1.1 + d1.1 * t_num / den))
}

/// Squared distance from point to segment.
pub fn dist2_point_seg(px: i32, py: i32, a: (i32, i32), b: (i32, i32)) -> i32 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let len2 = dx * dx + dy * dy;
    let (cx, cy) = if len2 == 0 {
        a
    } else {
        let t = ((px - a.0) * dx + (py - a.1) * dy).clamp(0, len2);
        (a.0 + dx * t / len2, a.1 + dy * t / len2)
    };
    (px - cx) * (px - cx) + (py - cy) * (py - cy)
}

pub fn point_in_poly(px: i32, py: i32, pts: &[(i32, i32)]) -> bool {
    let n = pts.len();
    let mut inside = false;
    let mut j = n - 1;
    for i in 0..n {
        let (xi, yi) = pts[i];
        let (xj, yj) = pts[j];
        if (yi > py) != (yj > py) {
            let xint = xi + (py - yi) * (xj - xi) / (yj - yi);
            if px < xint {
                inside = !inside;
            }
        }
        j = i;
    }
    inside
}

impl Thread {
    pub fn new() -> Self {
        Thread { verts: Vec::with_capacity(32), dirty: false, live_from: None }
    }

    pub fn clear(&mut self) {
        self.verts.clear();
        self.live_from = None;
        self.dirty = true;
    }

    pub fn dash_edges(&self) -> usize {
        self.verts.iter().filter(|v| v.dash_end).count()
    }

    pub fn start_dash(&mut self, x: i32, y: i32, now: u32) {
        self.verts.push(Vertex { x, y, born: now, dash_end: false });
        self.live_from = Some((x, y));
        if self.verts.len() >= 2 {
            self.dirty = true; // connector needs drawing
        }
    }

    /// Adds a vertex in the middle of a dash (ricochet bounce) or at its end.
    pub fn dash_point(&mut self, x: i32, y: i32, now: u32) {
        self.verts.push(Vertex { x, y, born: now, dash_end: true });
    }

    pub fn end_dash(&mut self, x: i32, y: i32, now: u32) {
        self.dash_point(x, y, now);
        self.live_from = None;
    }

    /// Remove expired vertices and excess segments. Returns true if anything changed.
    pub fn expire(&mut self, now: u32, life: u32, max_dash: usize, dashing: bool) -> bool {
        let mut changed = false;
        loop {
            let n = self.verts.len();
            if n == 0 {
                break;
            }
            // never remove the start of the live dash
            if dashing && n == 1 {
                break;
            }
            let expired = now.wrapping_sub(self.verts[0].born) > life;
            let too_many = self.dash_edges() > max_dash;
            let lone = n == 1 && !dashing;
            if expired || too_many || (lone && now.wrapping_sub(self.verts[0].born) > 30) {
                self.verts.remove(0);
                changed = true;
            } else {
                break;
            }
        }
        if changed {
            self.dirty = true;
        }
        changed
    }

    /// Age fraction of the oldest vertex for flicker (0..=life).
    pub fn oldest_age(&self, now: u32) -> u32 {
        self.verts.first().map(|v| now.wrapping_sub(v.born)).unwrap_or(0)
    }

    /// Checks if the live dash step (a -> b) crosses an earlier edge. Returns the polygon of the loop.
    pub fn find_loop(&self, a: (i32, i32), b: (i32, i32)) -> Option<(Vec<(i32, i32)>, (i32, i32))> {
        let n = self.verts.len();
        if n < 3 {
            return None;
        }
        // last vertex is the live dash start (or last bounce point); skip the edge touching it
        for k in 0..n.saturating_sub(2) {
            let p = (self.verts[k].x, self.verts[k].y);
            let q = (self.verts[k + 1].x, self.verts[k + 1].y);
            if let Some(x) = seg_intersect(a, b, p, q) {
                let mut poly = Vec::with_capacity(n - k + 1);
                poly.push(x);
                for v in &self.verts[k + 1..n] {
                    poly.push((v.x, v.y));
                }
                // the live edge goes from verts[n-1] through a to the crossing point x
                if a != (self.verts[n - 1].x, self.verts[n - 1].y) {
                    poly.push(a);
                }
                if poly.len() >= 3 {
                    return Some((poly, x));
                }
            }
        }
        None
    }

    /// Checks a cutting path. Returns crossing point and removes everything up to the cut edge.
    pub fn sever(&mut self, a: (i32, i32), b: (i32, i32)) -> Option<(i32, i32)> {
        let n = self.verts.len();
        for k in (0..n.saturating_sub(1)).rev() {
            let p = (self.verts[k].x, self.verts[k].y);
            let q = (self.verts[k + 1].x, self.verts[k + 1].y);
            if let Some(x) = seg_intersect(a, b, p, q) {
                self.verts.drain(0..=k);
                self.dirty = true;
                return Some(x);
            }
        }
        None
    }

    /// Redraw all edges onto a cleared canvas.
    pub fn redraw(&mut self, canvas: &mut Canvas) {
        canvas.clear();
        let n = self.verts.len();
        for i in 0..n.saturating_sub(1) {
            let a = self.verts[i];
            let b = self.verts[i + 1];
            if b.dash_end {
                canvas.line(a.x, a.y, b.x, b.y, C_CORE, C_GLOW);
            } else {
                canvas.dotted(a.x, a.y, b.x, b.y, C_CONN);
            }
        }
        if let (Some(l), Some(a)) = (self.live_from, self.verts.last()) {
            canvas.line(a.x, a.y, l.0, l.1, C_CORE, C_GLOW);
        }
        self.dirty = false;
    }
}
