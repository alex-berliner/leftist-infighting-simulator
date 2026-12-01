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
pub const C_WARN: u32 = 6;
pub const C_WARN_GLOW: u32 = 7;
pub const C_FIELD: u32 = 14;
pub const C_FLASH: u32 = 15;

pub const TOP: i32 = 16;
const CANVAS_TILES: usize = 30 * 18;

/// A 240x144 4bpp canvas made of dynamic tiles on its own background layer.
pub struct Canvas {
    _tiles: Vec<DynamicTile16>,
    ptrs: alloc::boxed::Box<[*mut u32; CANVAS_TILES]>,
    pub bg: RegularBackground,
    dirty: [u32; 17],
}

#[inline(always)]
fn tile_of(x: i32, y: i32) -> usize {
    (((y >> 3) - 2) * 30 + (x >> 3)) as usize
}

#[inline(always)]
fn in_bounds(x: i32, y: i32) -> bool {
    (x as u32) < 240 && ((y - TOP) as u32) < (160 - TOP) as u32
}

#[inline(always)]
unsafe fn plot_raw(ptrs: &[*mut u32; CANVAS_TILES], dirty: &mut [u32; 17], x: i32, y: i32, c: u32) {
    if !in_bounds(x, y) {
        return;
    }
    let t = tile_of(x, y);
    let shift = ((x & 7) * 4) as u32;
    unsafe {
        let p = ptrs.get_unchecked(t).add((y & 7) as usize);
        let v = p.read_volatile();
        p.write_volatile((v & !(0xf << shift)) | (c << shift));
    }
    dirty[t >> 5] |= 1 << (t & 31);
}

#[inline(always)]
unsafe fn get_raw(ptrs: &[*mut u32; CANVAS_TILES], x: i32, y: i32) -> u32 {
    if !in_bounds(x, y) {
        return 0;
    }
    let t = tile_of(x, y);
    let shift = ((x & 7) * 4) as u32;
    unsafe { (ptrs.get_unchecked(t).add((y & 7) as usize).read_volatile() >> shift) & 0xf }
}

macro_rules! px_plot {
    ($ptrs:expr, $dirty:expr, $x:expr, $y:expr, $c:expr) => {{
        let x = $x;
        let y = $y;
        if (x as u32) < 240 && ((y - TOP) as u32) < (160 - TOP) as u32 {
            let t = ((((y >> 3) - 2) * 30) + (x >> 3)) as usize;
            let shift = ((x & 7) * 4) as u32;
            unsafe {
                let p = (*$ptrs.get_unchecked(t)).add((y & 7) as usize);
                let v = p.read_volatile();
                p.write_volatile((v & !(0xf << shift)) | ($c << shift));
            }
            $dirty[t >> 5] |= 1 << (t & 31);
        }
    }};
}

macro_rules! px_get {
    ($ptrs:expr, $x:expr, $y:expr) => {{
        let x = $x;
        let y = $y;
        if (x as u32) < 240 && ((y - TOP) as u32) < (160 - TOP) as u32 {
            let t = ((((y >> 3) - 2) * 30) + (x >> 3)) as usize;
            let shift = ((x & 7) * 4) as u32;
            unsafe { ((*$ptrs.get_unchecked(t)).add((y & 7) as usize).read_volatile() >> shift) & 0xf }
        } else {
            0
        }
    }};
}

/// mode 0: solid core, 1: glow (4-neighbour cross, skips `protect` pixels), 2: dotted (only on empty pixels)
#[unsafe(link_section = ".iwram")]
#[instruction_set(arm::a32)]
fn raster_line(ptrs: &[*mut u32; CANVAS_TILES], dirty: &mut [u32; 17], mut x0: i32, mut y0: i32, x1: i32, y1: i32, c: u32, mode: u32, protect: u32) {
    let dx = if x1 > x0 { x1 - x0 } else { x0 - x1 };
    let dy = -(if y1 > y0 { y1 - y0 } else { y0 - y1 });
    let sx = if x0 < x1 { 1 } else { -1 };
    let sy = if y0 < y1 { 1 } else { -1 };
    let mut err = dx + dy;
    let mut i = 0u32;
    loop {
        if mode == 0 {
            px_plot!(ptrs, dirty, x0, y0, c);
        } else if mode == 1 {
            // two pixels either side of the line along the minor axis
            let (ox, oy) = if dx >= -dy { (0, 1) } else { (1, 0) };
            if px_get!(ptrs, x0 + ox, y0 + oy) != protect {
                px_plot!(ptrs, dirty, x0 + ox, y0 + oy, c);
            }
            if px_get!(ptrs, x0 - ox, y0 - oy) != protect {
                px_plot!(ptrs, dirty, x0 - ox, y0 - oy, c);
            }
        } else {
            let k = i - (i / 3) * 3;
            if k != 2 && px_get!(ptrs, x0, y0) == 0 {
                px_plot!(ptrs, dirty, x0, y0, c);
            }
        }
        i += 1;
        if (x0 == x1 && y0 == y1) || i > 600 {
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

#[unsafe(link_section = ".iwram")]
#[instruction_set(arm::a32)]
fn clear_dirty(ptrs: &[*mut u32; CANVAS_TILES], dirty: &mut [u32; 17]) {
    for w in 0..17 {
        let mut bits = dirty[w];
        while bits != 0 {
            let b = bits.trailing_zeros();
            bits &= bits - 1;
            let t = (w as u32 * 32 + b) as usize;
            if t < CANVAS_TILES {
                let p = ptrs[t];
                for r in 0..8 {
                    unsafe { p.add(r).write_volatile(0) };
                }
            }
        }
        dirty[w] = 0;
    }
}

#[unsafe(link_section = ".iwram")]
#[instruction_set(arm::a32)]
fn fill_span(ptrs: &[*mut u32; CANVAS_TILES], dirty: &mut [u32; 17], y: i32, a: i32, b: i32, c: u32) {
    let word = c * 0x1111_1111;
    let mut x = a;
    while x <= b {
        if x & 7 == 0 && x + 7 <= b {
            let t = ((((y >> 3) - 2) * 30) + (x >> 3)) as usize;
            unsafe { (*ptrs.get_unchecked(t)).add((y & 7) as usize).write_volatile(word) };
            dirty[t >> 5] |= 1 << (t & 31);
            x += 8;
        } else {
            px_plot!(ptrs, dirty, x, y, c);
            x += 1;
        }
    }
}

impl Canvas {
    pub fn new() -> Self {
        let mut bg = RegularBackground::new(Priority::P2, RegularBackgroundSize::Background32x32, TileFormat::FourBpp);
        let mut tiles = Vec::with_capacity(CANVAS_TILES);
        let mut ptrs = alloc::boxed::Box::new([core::ptr::null_mut(); CANVAS_TILES]);
        for i in 0..CANVAS_TILES {
            let mut t = DynamicTile16::new().fill_with(0);
            bg.set_tile_dynamic16(((i % 30) as i32, 2 + (i / 30) as i32), &t, TileEffect::new(false, false, BGPAL_THREAD));
            ptrs[i] = t.data_mut().as_mut_ptr();
            tiles.push(t);
        }
        Canvas { _tiles: tiles, ptrs, bg, dirty: [0; 17] }
    }

    #[inline]
    pub fn plot(&mut self, x: i32, y: i32, c: u32) {
        unsafe { plot_raw(&self.ptrs, &mut self.dirty, x, y, c) }
    }

    #[inline]
    pub fn get(&self, x: i32, y: i32) -> u32 {
        unsafe { get_raw(&self.ptrs, x, y) }
    }

    pub fn clear(&mut self) {
        clear_dirty(&self.ptrs, &mut self.dirty);
    }

    /// Clear only dirty tiles whose tile row is in [r0, r1) (rows counted from the canvas top).
    pub fn clear_rows(&mut self, r0: usize, r1: usize) {
        for t in r0 * 30..(r1 * 30).min(CANVAS_TILES) {
            if self.dirty[t >> 5] & (1 << (t & 31)) != 0 {
                let p = self.ptrs[t];
                for r in 0..8 {
                    unsafe { p.add(r).write_volatile(0) };
                }
                self.dirty[t >> 5] &= !(1 << (t & 31));
            }
        }
    }

    /// Thick glowing line: glow cross first then core on top.
    pub fn line(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, core: u32, glow: u32) {
        if glow != 0 {
            raster_line(&self.ptrs, &mut self.dirty, x0, y0, x1, y1, glow, 1, core);
        }
        raster_line(&self.ptrs, &mut self.dirty, x0, y0, x1, y1, core, 0, 0);
    }

    pub fn glow_only(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, glow: u32, protect: u32) {
        raster_line(&self.ptrs, &mut self.dirty, x0, y0, x1, y1, glow, 1, protect);
    }

    pub fn core_only(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, core: u32) {
        raster_line(&self.ptrs, &mut self.dirty, x0, y0, x1, y1, core, 0, 0);
    }

    /// Dotted thin line.
    pub fn dotted(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, c: u32) {
        raster_line(&self.ptrs, &mut self.dirty, x0, y0, x1, y1, c, 2, 0);
    }

    /// Scanline polygon fill.
    pub fn fill_poly(&mut self, pts: &[(i32, i32)], c: u32) {
        self.fill_poly_rows(pts, c, i32::MIN, i32::MAX);
    }

    /// Fill only scanlines in [y0, y1).
    pub fn fill_poly_rows(&mut self, pts: &[(i32, i32)], c: u32, y0: i32, y1: i32) {
        if pts.len() < 3 || pts.len() > 48 {
            return;
        }
        // edge table: (y_top, y_bottom, x at y_top in 16.16, slope in 16.16)
        let mut edges = [(0i32, 0i32, 0i32, 0i32); 48];
        let mut ne = 0;
        let n = pts.len();
        for i in 0..n {
            let (ax, ay) = pts[i];
            let (bx, by) = pts[(i + 1) % n];
            if ay == by {
                continue;
            }
            let (x0, y0, x1, y1) = if ay < by { (ax, ay, bx, by) } else { (bx, by, ax, ay) };
            let slope = ((x1 - x0) << 16) / (y1 - y0);
            edges[ne] = (y0, y1, (x0 << 16) + (1 << 15), slope);
            ne += 1;
        }
        fill_edges(&self.ptrs, &mut self.dirty, &edges[..ne], c, y0, y1);
    }
}

#[unsafe(link_section = ".iwram")]
#[instruction_set(arm::a32)]
fn fill_edges(ptrs: &[*mut u32; CANVAS_TILES], dirty: &mut [u32; 17], edges: &[(i32, i32, i32, i32)], c: u32, y0: i32, y1: i32) {
    let mut ymin = i32::MAX;
    let mut ymax = i32::MIN;
    for e in edges {
        ymin = ymin.min(e.0);
        ymax = ymax.max(e.1);
    }
    let ymin = ymin.max(TOP).max(y0);
    let ymax = ymax.min(160).min(y1);
    let word = c * 0x1111_1111;
    let mut xs = [0i32; 48];
    let mut y = ymin;
    while y < ymax {
        let mut k = 0;
        for e in edges {
            // half-open [y_top, y_bottom)
            if y >= e.0 && y < e.1 {
                let x = (e.2 + (y - e.0) * e.3) >> 16;
                // insertion sort
                let mut j = k;
                while j > 0 && xs[j - 1] > x {
                    xs[j] = xs[j - 1];
                    j -= 1;
                }
                xs[j] = x;
                k += 1;
            }
        }
        let mut i = 0;
        while i + 1 < k {
            let a = if xs[i] < 0 { 0 } else { xs[i] };
            let b = if xs[i + 1] > 239 { 239 } else { xs[i + 1] };
            let mut x = a;
            while x <= b {
                if x & 7 == 0 && x + 7 <= b {
                    let t = ((((y >> 3) - 2) * 30) + (x >> 3)) as usize;
                    unsafe { (*ptrs.get_unchecked(t)).add((y & 7) as usize).write_volatile(word) };
                    dirty[t >> 5] |= 1 << (t & 31);
                    x += 8;
                } else {
                    px_plot!(ptrs, dirty, x, y, c);
                    x += 1;
                }
            }
            i += 2;
        }
        y += 1;
    }
}

impl Canvas {
    #[allow(dead_code)]
    fn _unused(&self) {}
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
    /// A full redraw is needed.
    pub dirty: bool,
    /// Edges removed since the last sync, to be erased from the canvas.
    pub erased: Vec<(Vertex, Vertex)>,
    /// Connector edges added since the last sync.
    pub pending_conn: Vec<((i32, i32), (i32, i32))>,
    /// Birth time of the oldest vertex whose edge was repainted as 'about to expire'.
    pub warned: Option<(i32, i32, u32)>,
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
            // px < xi + (py - yi) * (xj - xi) / (yj - yi), without the division
            let dy = yj - yi;
            let lhs = (px - xi) * dy;
            let rhs = (py - yi) * (xj - xi);
            if (dy > 0 && lhs < rhs) || (dy < 0 && lhs > rhs) {
                inside = !inside;
            }
        }
        j = i;
    }
    inside
}

impl Thread {
    pub fn new() -> Self {
        Thread { verts: Vec::with_capacity(32), dirty: false, erased: Vec::new(), pending_conn: Vec::new(), warned: None, live_from: None }
    }

    pub fn clear(&mut self) {
        self.verts.clear();
        self.live_from = None;
        self.erased.clear();
        self.pending_conn.clear();
        self.dirty = true;
    }

    pub fn dash_edges(&self) -> usize {
        self.verts.iter().filter(|v| v.dash_end).count()
    }

    pub fn start_dash(&mut self, x: i32, y: i32, now: u32) {
        if let Some(p) = self.verts.last() {
            self.pending_conn.push(((p.x, p.y), (x, y)));
        }
        self.verts.push(Vertex { x, y, born: now, dash_end: false });
        self.live_from = Some((x, y));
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
                if n >= 2 {
                    self.erased.push((self.verts[0], self.verts[1]));
                }
                self.verts.remove(0);
                changed = true;
            } else {
                break;
            }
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
                for i in 0..=k {
                    if i + 1 < n {
                        self.erased.push((self.verts[i], self.verts[i + 1]));
                    }
                }
                self.verts.drain(0..=k);
                return Some(x);
            }
        }
        None
    }

    /// Apply incremental changes: draw new connectors, erase removed edges and repair neighbours.
    pub fn sync(&mut self, canvas: &mut Canvas, defer_erase: bool) {
        for (a, b) in core::mem::take(&mut self.pending_conn) {
            canvas.dotted(a.0, a.1, b.0, b.1, C_CONN);
        }
        if self.erased.is_empty() || defer_erase {
            return;
        }
        // one removed edge per frame keeps the cost bounded
        let (a, b) = self.erased.remove(0);
        canvas.glow_only(a.x, a.y, b.x, b.y, 0, 99);
        canvas.core_only(a.x, a.y, b.x, b.y, 0);
        let (x0, y0, x1, y1) = (a.x.min(b.x) - 2, a.y.min(b.y) - 2, a.x.max(b.x) + 2, a.y.max(b.y) + 2);
        let n = self.verts.len();
        let overlaps = |p: (i32, i32), q: (i32, i32)| p.0.max(q.0) >= x0 && p.0.min(q.0) <= x1 && p.1.max(q.1) >= y0 && p.1.min(q.1) <= y1;
        let mut repair: Vec<((i32, i32), (i32, i32), bool)> = Vec::new();
        for i in 0..n.saturating_sub(1) {
            let p = (self.verts[i].x, self.verts[i].y);
            let q = (self.verts[i + 1].x, self.verts[i + 1].y);
            if overlaps(p, q) {
                repair.push((p, q, self.verts[i + 1].dash_end));
            }
        }
        if let (Some(l), Some(v)) = (self.live_from, self.verts.last()) {
            if overlaps((v.x, v.y), l) {
                repair.push(((v.x, v.y), l, true));
            }
        }
        for (p, q, dash) in repair.iter() {
            if *dash {
                canvas.glow_only(p.0, p.1, q.0, q.1, C_GLOW, C_CORE);
            }
        }
        for (p, q, dash) in repair.iter() {
            if *dash {
                canvas.core_only(p.0, p.1, q.0, q.1, C_CORE);
            } else {
                canvas.dotted(p.0, p.1, q.0, q.1, C_CONN);
            }
        }
        // a repaired warning edge loses its warning colours; let it be re-marked
        self.warned = None;
    }

    /// Repaint the oldest dash edge in warning colours when it is about to expire.
    pub fn warn_oldest(&mut self, canvas: &mut Canvas, now: u32, life: u32) {
        if self.verts.len() < 2 || !self.verts[1].dash_end {
            return;
        }
        let v = self.verts[0];
        let key = (v.x, v.y, v.born);
        if self.warned == Some(key) || now.wrapping_sub(v.born) + 50 < life {
            return;
        }
        self.warned = Some(key);
        let b = self.verts[1];
        canvas.glow_only(v.x, v.y, b.x, b.y, C_WARN_GLOW, C_CORE);
        canvas.core_only(v.x, v.y, b.x, b.y, C_WARN);
    }

    /// Draw edges [from, from + count) without clearing; returns the next edge index,
    /// or None once every edge (and the live dash) has been drawn.
    pub fn redraw_some(&mut self, canvas: &mut Canvas, from: usize, count: usize) -> Option<usize> {
        let n = self.verts.len();
        let end = (from + count).min(n.saturating_sub(1));
        for i in from..end {
            let a = self.verts[i];
            let b = self.verts[i + 1];
            if b.dash_end {
                canvas.glow_only(a.x, a.y, b.x, b.y, C_GLOW, C_CORE);
                canvas.core_only(a.x, a.y, b.x, b.y, C_CORE);
            } else {
                canvas.dotted(a.x, a.y, b.x, b.y, C_CONN);
            }
        }
        if end + 1 >= n {
            if let (Some(l), Some(a)) = (self.live_from, self.verts.last()) {
                canvas.glow_only(a.x, a.y, l.0, l.1, C_GLOW, C_CORE);
                canvas.core_only(a.x, a.y, l.0, l.1, C_CORE);
            }
            self.warned = None;
            self.dirty = false;
            None
        } else {
            Some(end)
        }
    }

    /// Redraw all edges onto a cleared canvas.
    pub fn redraw(&mut self, canvas: &mut Canvas) {
        canvas.clear();
        self.erased.clear();
        self.pending_conn.clear();
        self.warned = None;
        let n = self.verts.len();
        let live = match (self.live_from, self.verts.last()) {
            (Some(l), Some(a)) => Some(((a.x, a.y), l)),
            _ => None,
        };
        let edges = || {
            (0..n.saturating_sub(1))
                .filter(|&i| self.verts[i + 1].dash_end)
                .map(|i| ((self.verts[i].x, self.verts[i].y), (self.verts[i + 1].x, self.verts[i + 1].y)))
                .chain(live)
        };
        for (a, b) in edges() {
            canvas.glow_only(a.0, a.1, b.0, b.1, C_GLOW, C_CORE);
        }
        for (a, b) in edges() {
            canvas.core_only(a.0, a.1, b.0, b.1, C_CORE);
        }
        for i in 0..n.saturating_sub(1) {
            let a = self.verts[i];
            let b = self.verts[i + 1];
            if !b.dash_end {
                canvas.dotted(a.x, a.y, b.x, b.y, C_CONN);
            }
        }
        self.dirty = false;
    }
}

