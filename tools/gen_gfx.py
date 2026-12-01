#!/usr/bin/env python3
"""Generate all Nova Stitch graphics.

Outputs:
  game/gfx/sprites/*.png        sprite strips for include_aseprite! (16x16 etc.)
  game/gfx/bg/*.bin             raw 4bpp tile data for background layers
  game/src/gen/gfx.rs           palettes, tile ids, tile maps
"""
import math
import os
import random
import struct

from PIL import Image, ImageDraw

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
GAME = os.path.join(ROOT, "game")
SPR = os.path.join(GAME, "gfx", "sprites")
BGD = os.path.join(GAME, "gfx", "bg")
GEN = os.path.join(GAME, "src", "res")
for d in (SPR, BGD, GEN):
    os.makedirs(d, exist_ok=True)


def hexc(h):
    h = h.lstrip("#")
    return (int(h[0:2], 16), int(h[2:4], 16), int(h[4:6], 16))


def rgb15(c):
    r, g, b = c[:3]
    return (r >> 3) | ((g >> 3) << 5) | ((b >> 3) << 10)


# ---------------------------------------------------------------- palette
NAVY = hexc("0a0c22")
NAVY2 = hexc("14183c")
INDIGO = hexc("262c66")
DEEP = hexc("1b2050")
WHITE = hexc("f4f6ff")
CYAN = hexc("4cf2ff")
CYAN_D = hexc("1890b8")
CYAN_DD = hexc("0c4a70")
MAGENTA = hexc("ff4fbf")
MAGENTA_D = hexc("a01870")
ORANGE = hexc("ffa040")
ORANGE_D = hexc("b05010")
LIME = hexc("a8ff50")
LIME_D = hexc("4ca018")
GOLD = hexc("ffe060")
GOLD_D = hexc("b08818")
RED = hexc("ff5060")
RED_D = hexc("a01828")
VIOLET = hexc("b080ff")
VIOLET_D = hexc("5838b0")
GREY = hexc("8890b8")
GREY_D = hexc("444a78")
SHADOW = hexc("06071a")

# ---------------------------------------------------------------- font (5x7)
FONT = {
    "A": [".###.", "#...#", "#...#", "#####", "#...#", "#...#", "#...#"],
    "B": ["####.", "#...#", "#...#", "####.", "#...#", "#...#", "####."],
    "C": [".###.", "#...#", "#....", "#....", "#....", "#...#", ".###."],
    "D": ["####.", "#...#", "#...#", "#...#", "#...#", "#...#", "####."],
    "E": ["#####", "#....", "#....", "####.", "#....", "#....", "#####"],
    "F": ["#####", "#....", "#....", "####.", "#....", "#....", "#...."],
    "G": [".###.", "#...#", "#....", "#.###", "#...#", "#...#", ".####"],
    "H": ["#...#", "#...#", "#...#", "#####", "#...#", "#...#", "#...#"],
    "I": [".###.", "..#..", "..#..", "..#..", "..#..", "..#..", ".###."],
    "J": ["..###", "...#.", "...#.", "...#.", "...#.", "#..#.", ".##.."],
    "K": ["#...#", "#..#.", "#.#..", "##...", "#.#..", "#..#.", "#...#"],
    "L": ["#....", "#....", "#....", "#....", "#....", "#....", "#####"],
    "M": ["#...#", "##.##", "#.#.#", "#.#.#", "#...#", "#...#", "#...#"],
    "N": ["#...#", "#...#", "##..#", "#.#.#", "#..##", "#...#", "#...#"],
    "O": [".###.", "#...#", "#...#", "#...#", "#...#", "#...#", ".###."],
    "P": ["####.", "#...#", "#...#", "####.", "#....", "#....", "#...."],
    "Q": [".###.", "#...#", "#...#", "#...#", "#.#.#", "#..#.", ".##.#"],
    "R": ["####.", "#...#", "#...#", "####.", "#.#..", "#..#.", "#...#"],
    "S": [".####", "#....", "#....", ".###.", "....#", "....#", "####."],
    "T": ["#####", "..#..", "..#..", "..#..", "..#..", "..#..", "..#.."],
    "U": ["#...#", "#...#", "#...#", "#...#", "#...#", "#...#", ".###."],
    "V": ["#...#", "#...#", "#...#", "#...#", "#...#", ".#.#.", "..#.."],
    "W": ["#...#", "#...#", "#...#", "#.#.#", "#.#.#", "#.#.#", ".#.#."],
    "X": ["#...#", "#...#", ".#.#.", "..#..", ".#.#.", "#...#", "#...#"],
    "Y": ["#...#", "#...#", ".#.#.", "..#..", "..#..", "..#..", "..#.."],
    "Z": ["#####", "....#", "...#.", "..#..", ".#...", "#....", "#####"],
    "0": [".###.", "#...#", "#..##", "#.#.#", "##..#", "#...#", ".###."],
    "1": ["..#..", ".##..", "..#..", "..#..", "..#..", "..#..", ".###."],
    "2": [".###.", "#...#", "....#", "...#.", "..#..", ".#...", "#####"],
    "3": ["#####", "...#.", "..#..", "...#.", "....#", "#...#", ".###."],
    "4": ["...#.", "..##.", ".#.#.", "#..#.", "#####", "...#.", "...#."],
    "5": ["#####", "#....", "####.", "....#", "....#", "#...#", ".###."],
    "6": ["..##.", ".#...", "#....", "####.", "#...#", "#...#", ".###."],
    "7": ["#####", "....#", "...#.", "..#..", ".#...", ".#...", ".#..."],
    "8": [".###.", "#...#", "#...#", ".###.", "#...#", "#...#", ".###."],
    "9": [".###.", "#...#", "#...#", ".####", "....#", "...#.", ".##.."],
    " ": ["....."] * 7,
    ".": [".....", ".....", ".....", ".....", ".....", ".##..", ".##.."],
    ",": [".....", ".....", ".....", ".....", ".##..", "..#..", ".#..."],
    "!": ["..#..", "..#..", "..#..", "..#..", "..#..", ".....", "..#.."],
    "?": [".###.", "#...#", "....#", "...#.", "..#..", ".....", "..#.."],
    ":": [".....", ".##..", ".##..", ".....", ".##..", ".##..", "....."],
    ";": [".....", ".##..", ".##..", ".....", ".##..", "..#..", ".#..."],
    "-": [".....", ".....", ".....", "#####", ".....", ".....", "....."],
    "+": [".....", "..#..", "..#..", "#####", "..#..", "..#..", "....."],
    "=": [".....", ".....", "#####", ".....", "#####", ".....", "....."],
    "/": [".....", "....#", "...#.", "..#..", ".#...", "#....", "....."],
    "'": ["..#..", "..#..", ".#...", ".....", ".....", ".....", "....."],
    '"': [".#.#.", ".#.#.", ".....", ".....", ".....", ".....", "....."],
    "(": ["...#.", "..#..", ".#...", ".#...", ".#...", "..#..", "...#."],
    ")": [".#...", "..#..", "...#.", "...#.", "...#.", "..#..", ".#..."],
    "%": ["##...", "##..#", "...#.", "..#..", ".#...", "#..##", "...##"],
    "#": [".#.#.", ".#.#.", "#####", ".#.#.", "#####", ".#.#.", ".#.#."],
    "*": [".....", "#.#.#", ".###.", "#####", ".###.", "#.#.#", "....."],
    "<": ["...#.", "..#..", ".#...", "#....", ".#...", "..#..", "...#."],
    ">": [".#...", "..#..", "...#.", "....#", "...#.", "..#..", ".#..."],
    "_": [".....", ".....", ".....", ".....", ".....", ".....", "#####"],
    "@": [".###.", "#...#", "#.###", "#.#.#", "#.###", "#....", ".###."],
    "&": [".##..", "#..#.", "#.#..", ".#...", "#.#.#", "#..#.", ".##.#"],
    "[": [".###.", ".#...", ".#...", ".#...", ".#...", ".#...", ".###."],
    "]": [".###.", "...#.", "...#.", "...#.", "...#.", "...#.", ".###."],
}

# Special glyphs (8x8, '1' main colour, '2' shadow, '3' accent). Placed at codes 128+
SPECIAL = {
    "HEART": ["........", ".11.11..", "1111111.", "1111111.", ".11111..", "..111...", "...1....", "........"],
    "HEART_E": ["........", ".33.33..", "3..3..3.", "3.....3.", ".3...3..", "..3.3...", "...3....", "........"],
    "STAR": ["...1....", "...1....", "1111111.", ".11111..", "..111...", ".11.11..", ".1...1..", "........"],
    "ARROW_R": ["........", ".1......", ".11.....", ".111....", ".1111...", ".111....", ".11.....", ".1......"],
    "ARROW_L": ["........", "....1...", "...11...", "..111...", ".1111...", "..111...", "...11...", "....1..."],
    "ARROW_U": ["........", "...1....", "..111...", ".11111..", "1111111.", "........", "........", "........"],
    "ARROW_D": ["........", "........", "1111111.", ".11111..", "..111...", "...1....", "........", "........"],
    "TIMES": ["........", "........", ".1...1..", "..1.1...", "...1....", "..1.1...", ".1...1..", "........"],
    "BTN_A": [".11111..", "1113111.", "1131311.", "1133311.", "1131311.", "1131311.", ".11111..", "........"],
    "BTN_B": [".11111..", "1133111.", "1131311.", "1133111.", "1131311.", "1133111.", ".11111..", "........"],
    "DIAMOND": ["........", "...1....", "..111...", ".11111..", "..111...", "...1....", "........", "........"],
    "PULSE": ["..111...", ".1...1..", "1..1..1.", "1.111.1.", "1..1..1.", ".1...1..", "..111...", "........"],
    "LOCK": ["..111...", ".1...1..", ".1...1..", "1111111.", "111.111.", "111.111.", "1111111.", "........"],
    "CHECK": ["........", "......1.", ".....11.", "1...11..", "11.11...", ".111....", "..1.....", "........"],
    "DOT": ["........", "........", "........", "...11...", "...11...", "........", "........", "........"],
    "BAR_FULL": ["........", "11111111", "11111111", "11111111", "11111111", "11111111", "........", "........"],
    "BAR_EMPTY": ["........", "33333333", "3......3", "3......3", "3......3", "33333333", "........", "........"],
    "HUDLINE": ["11111111", "22222222", "........", "........", "........", "........", "........", "........"],
    "BAR_HALF": ["........", "11113333", "1111...3", "1111...3", "1111...3", "11113333", "........", "........"],
}
SPECIAL_ORDER = list(SPECIAL.keys())

# Panel 9-slice tiles. colours: 1 border bright, 2 border dark, 3 fill
PANEL = {
    "TL": ["...11111", "..122222", ".1233333", "11233333", "12333333", "12333333", "12333333", "12333333"],
    "T": ["11111111", "22222222", "33333333", "33333333", "33333333", "33333333", "33333333", "33333333"],
    "L": ["12333333"] * 8,
    "C": ["33333333"] * 8,
}


def glyph_tile(rows5x7):
    """Return 8x8 index grid: 1 = glyph, 2 = shadow."""
    t = [[0] * 8 for _ in range(8)]
    for y, row in enumerate(rows5x7):
        for x, ch in enumerate(row):
            if ch == "#":
                t[y][x + 1] = 1
    for y in range(8):
        for x in range(8):
            if t[y][x] == 1:
                for dx, dy in ((1, 0), (0, 1), (1, 1)):
                    xx, yy = x + dx, y + dy
                    if xx < 8 and yy < 8 and t[yy][xx] == 0:
                        t[yy][xx] = 2
    return t


def pattern_tile(rows):
    return [[int(c) if c.isdigit() else 0 for c in r] for r in rows]


def flip_h(t):
    return [list(reversed(r)) for r in t]


def flip_v(t):
    return list(reversed(t))


def pack_tile(t):
    out = b""
    for row in t:
        v = 0
        for x in range(8):
            v |= (row[x] & 0xF) << (4 * x)
        out += struct.pack("<I", v)
    return out


# ------------------------------------------------------------- UI tileset
ui_tiles = []
ui_tiles.append([[0] * 8 for _ in range(8)])  # 0 blank
# ASCII 32..95 at index 1 + (c - 32)
for c in range(32, 96):
    ch = chr(c)
    rows = FONT.get(ch, FONT["?"])
    ui_tiles.append(glyph_tile(rows))
SPECIAL_BASE = len(ui_tiles)
for k in SPECIAL_ORDER:
    t = pattern_tile(SPECIAL[k])
    # add shadow (2) for '1' pixels where empty
    t2 = [r[:] for r in t]
    for y in range(8):
        for x in range(8):
            if t[y][x] in (1, 3):
                for dx, dy in ((1, 1),):
                    xx, yy = x + dx, y + dy
                    if xx < 8 and yy < 8 and t2[yy][xx] == 0:
                        t2[yy][xx] = 2
    ui_tiles.append(t2)
PANEL_BASE = len(ui_tiles)
ptl = pattern_tile(PANEL["TL"])
pt = pattern_tile(PANEL["T"])
pl = pattern_tile(PANEL["L"])
pc = pattern_tile(PANEL["C"])
# order: TL T TR L C R BL B BR
for t in (ptl, pt, flip_h(ptl), pl, pc, flip_h(pl), flip_v(ptl), flip_v(pt), flip_v(flip_h(ptl))):
    ui_tiles.append(t)
# remap panel colours to palette indices 4,5,6 so they share the text palette
for i in range(PANEL_BASE, PANEL_BASE + 9):
    ui_tiles[i] = [[{0: 0, 1: 4, 2: 5, 3: 6}[v] for v in r] for r in ui_tiles[i]]
# Opaque glyph copies (background = panel fill index 6) for text drawn on panels
OPAQUE_BASE = len(ui_tiles)
for c in range(32, 96):
    t = ui_tiles[1 + (c - 32)]
    ui_tiles.append([[6 if v == 0 else v for v in r] for r in t])
# Solid fill tiles for each index 1..15 (used for bars, flashes)
SOLID_BASE = len(ui_tiles)
for i in range(16):
    ui_tiles.append([[i] * 8 for _ in range(8)])

# ---------------------------------------------------- Big font (16x16, 2x2 tiles)
# Built from the 5x7 font scaled 2x with a two-tone gradient and outline.
BIG_CHARS = "0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ!?.:-+x "
BIG_BASE = len(ui_tiles)
for ch in BIG_CHARS:
    rows = FONT.get(ch.upper() if ch != "x" else "X", FONT["?"])
    if ch == "x":
        rows = [".....", ".....", "#...#", ".#.#.", "..#..", ".#.#.", "#...#"]
    g = [[0] * 16 for _ in range(16)]
    for y, row in enumerate(rows):
        for x, c in enumerate(row):
            if c == "#":
                for dy in range(2):
                    for dx in range(2):
                        yy = 1 + y * 2 + dy
                        xx = 2 + x * 2 + dx
                        # 1 = top light, 3 = lower darker band
                        g[yy][xx] = 1 if yy < 8 else 3
    # outline/shadow (2)
    for y in range(16):
        for x in range(16):
            if g[y][x] in (1, 3):
                for dx, dy in ((1, 0), (0, 1), (1, 1), (-1, 0), (0, -1)):
                    xx, yy = x + dx, y + dy
                    if 0 <= xx < 16 and 0 <= yy < 16 and g[yy][xx] == 0:
                        g[yy][xx] = 2
    for ty in range(2):
        for tx in range(2):
            ui_tiles.append([g[ty * 8 + y][tx * 8:tx * 8 + 8] for y in range(8)])

# Opaque copies of the big font (background = panel fill index 6) for banners
BIG_OPAQUE_BASE = len(ui_tiles)
for i in range(BIG_BASE, BIG_OPAQUE_BASE):
    ui_tiles.append([[6 if v == 0 else v for v in r] for r in ui_tiles[i]])

with open(os.path.join(BGD, "ui.bin"), "wb") as f:
    for t in ui_tiles:
        f.write(pack_tile(t))

# UI palettes: index 1 main, 2 shadow, 3 accent/second tone, 4-6 panel border/dark/fill
def text_pal(main, accent):
    p = [NAVY] + [SHADOW] * 15
    p[1] = main
    p[2] = SHADOW
    p[3] = accent
    p[4] = hexc("6a78d8")
    p[5] = hexc("1a1f50")
    p[6] = hexc("10133a")
    p[7] = CYAN
    p[8] = MAGENTA
    p[9] = GOLD
    p[10] = LIME
    p[11] = ORANGE
    p[12] = WHITE
    p[13] = RED
    p[14] = GREY_D
    p[15] = INDIGO
    return p


UI_PALS = {
    "WHITE": text_pal(WHITE, GREY),
    "CYAN": text_pal(CYAN, CYAN_D),
    "GOLD": text_pal(GOLD, GOLD_D),
    "MAGENTA": text_pal(MAGENTA, MAGENTA_D),
    "GREY": text_pal(GREY, GREY_D),
    "RED": text_pal(RED, RED_D),
    "LIME": text_pal(LIME, LIME_D),
    "ORANGE": text_pal(ORANGE, ORANGE_D),
    # panel highlight variant (selected card)
    "SEL": None,
}
sel = text_pal(WHITE, GREY)
sel[4] = CYAN
sel[5] = CYAN_DD
sel[6] = hexc("102050")
UI_PALS["SEL"] = sel

# ------------------------------------------------------------- starfields
random.seed(7)


def star_layer(n_stars, colours, big=False, grid=False):
    """Return (tiles list, map 32x32 of tile indices) using dedupe."""
    W = H = 256
    px = [[0] * W for _ in range(H)]
    if grid:
        # faint woven loom: diagonal lines every 32 px in index 4 with dotted weave
        for y in range(H):
            for x in range(W):
                if (x + y) % 64 == 0 and (x // 2 + y // 2) % 2 == 0:
                    px[y][x] = 4
                if (x - y) % 64 == 0 and (x // 2 + y // 2) % 2 == 1:
                    px[y][x] = 4
    for _ in range(n_stars):
        x = random.randrange(W)
        y = random.randrange(H)
        c = random.choice(colours)
        px[y][x] = c
        if big and random.random() < 0.25:
            for dx, dy in ((1, 0), (-1, 0), (0, 1), (0, -1)):
                px[(y + dy) % H][(x + dx) % W] = 3
    tiles = [[[0] * 8 for _ in range(8)]]
    index = {pack_tile(tiles[0]): 0}
    tmap = []
    for ty in range(32):
        for tx in range(32):
            t = [px[ty * 8 + y][tx * 8:tx * 8 + 8] for y in range(8)]
            k = pack_tile(t)
            if k not in index:
                index[k] = len(tiles)
                tiles.append(t)
            tmap.append(index[k])
    return tiles, tmap


pass
near_tiles, near_map = star_layer(46, [1, 2], big=True, grid=True)


def far_layer():
    """Tile-quantized nebula + stars, built from a small set of unique tiles."""
    random.seed(5)
    blobs = [(random.randrange(256), random.randrange(256), random.randrange(40, 80)) for _ in range(6)]
    bayer2 = [[0, 2], [3, 1]]

    def level_at(tx, ty):
        x, y = tx * 8 + 4, ty * 8 + 4
        v = 0.0
        for bx, by, r in blobs:
            dx = min(abs(x - bx), 256 - abs(x - bx))
            dy = min(abs(y - by), 256 - abs(y - by))
            d = math.hypot(dx, dy) / r
            if d < 1:
                v += (1 - d) ** 1.5
        return max(0, min(4, int(v * 4.5)))

    def base_tile(level):
        t = [[0] * 8 for _ in range(8)]
        for y in range(8):
            for x in range(8):
                b = bayer2[y % 2][x % 2]
                if level == 1:
                    c = 5 if b == 0 else 0
                elif level == 2:
                    c = 5 if b < 2 else 0
                elif level == 3:
                    c = 5 if b < 3 else 6
                elif level == 4:
                    c = 6 if b < 2 else 5
                else:
                    c = 0
                t[y][x] = c
        return t

    star_pats = [[]]
    for i in range(14):
        pts = []
        for _ in range(1 + (i % 3 == 0)):
            pts.append((random.randrange(8), random.randrange(8), random.choice([1, 1, 2])))
        star_pats.append(pts)
    tiles = [[[0] * 8 for _ in range(8)]]
    index = {pack_tile(tiles[0]): 0}
    tmap = []
    for ty in range(32):
        for tx in range(32):
            lvl = level_at(tx, ty)
            t = base_tile(lvl)
            sp = star_pats[random.randrange(len(star_pats))] if random.random() < 0.55 else []
            for (x, y, c) in sp:
                t[y][x] = c
            k = pack_tile(t)
            if k not in index:
                index[k] = len(tiles)
                tiles.append(t)
            tmap.append(index[k])
    return tiles, tmap


far_tiles, far_map = far_layer()

with open(os.path.join(BGD, "far.bin"), "wb") as f:
    for t in far_tiles:
        f.write(pack_tile(t))
with open(os.path.join(BGD, "near.bin"), "wb") as f:
    for t in near_tiles:
        f.write(pack_tile(t))


def sector_pal(base, star1, star2, glow, neb1, neb2, neb3):
    p = [base] + [SHADOW] * 15
    p[1] = star1
    p[2] = star2
    p[3] = glow
    p[4] = glow
    p[5] = neb1
    p[6] = neb2
    p[7] = neb3
    return p


# Four sectors: each palette swaps the hue of the sky.
SECTOR_PALS = [
    # far, near
    sector_pal(NAVY, hexc("c8d0ff"), hexc("6070c0"), hexc("1c2460"), hexc("12163a"), hexc("181e4c"), hexc("20285e")),
    sector_pal(hexc("180a26"), hexc("ffd0f0"), hexc("a06090"), hexc("3a1846"), hexc("22102e"), hexc("2e1440"), hexc("3c1a50")),
    sector_pal(hexc("061a1c"), hexc("d0fff0"), hexc("50a0a0"), hexc("0e3a3a"), hexc("0a2226"), hexc("0e2c30"), hexc("12383c")),
    sector_pal(hexc("1e0a08"), hexc("ffe0c0"), hexc("c07050"), hexc("4a1a10"), hexc("2a100c"), hexc("381410"), hexc("481a14")),
]

# Thread canvas palette: per-slot colours.
# idx 1: dash core (white-cyan), 2: dash glow, 3: connector, 4: live dash core,
# 5: live dash glow, 6..13 reserved for fade levels, 14: hazard, 15: flash
THREAD_PAL = [NAVY] * 16
THREAD_PAL[1] = hexc("d8ffff")
THREAD_PAL[2] = hexc("2ab8e0")
THREAD_PAL[3] = hexc("2a6aa0")
THREAD_PAL[4] = WHITE
THREAD_PAL[5] = CYAN
THREAD_PAL[6] = hexc("ffd0f0")
THREAD_PAL[7] = MAGENTA
THREAD_PAL[8] = hexc("ffe8a0")
THREAD_PAL[9] = GOLD
THREAD_PAL[10] = hexc("ff8080")
THREAD_PAL[11] = RED
THREAD_PAL[12] = hexc("e0ffc0")
THREAD_PAL[13] = LIME
THREAD_PAL[14] = hexc("78d040")
THREAD_PAL[15] = WHITE

# --------------------------------------------------------------- title logo
# Chunky 3x-scaled 5x7 font with gradient (cyan -> violet) and dark outline.
LOGO_ROWS = 10


def render_logo():
    """Box-art style logo: small byline, chrome italic title on three lines, red 'ANDOR EDITION' pill."""
    W, H = 240, LOGO_ROWS * 8
    px = [[0] * W for _ in range(H)]

    def put_text(text, x0, y0, scale, colour_fn, bold=True, cellw=None):
        cw = cellw if cellw else (7 if bold else 6)
        for ci, ch in enumerate(text):
            rows = FONT.get(ch, FONT["?"])
            g = [[0] * 6 for _ in range(7)]
            for y, row in enumerate(rows):
                for x, c in enumerate(row):
                    if c == "#":
                        g[y][x] = 1
                        if bold:
                            g[y][x + 1] = 1
            for y in range(7):
                for x in range(6):
                    if g[y][x]:
                        for dy in range(scale):
                            for dx in range(scale):
                                yy = y0 + y * scale + dy
                                xx = x0 + ci * cw * scale + x * scale + dx
                                if 0 <= xx < W and 0 <= yy < H:
                                    px[yy][xx] = colour_fn(y * scale + dy, 7 * scale)

    def chrome(ly, h):
        # white top, silver middle band, bright bottom edge
        k = ly * 6 // h
        return [1, 1, 2, 3, 4, 2][min(k, 5)]

    # byline
    put_text("SAW GERRERA'S", 30, 2, 1, lambda a, b: 5, bold=False)
    # title lines (scale 2, bold)
    lines = [("LEFTIST", 10), ("INFIGHTING", 26), ("SIMULATOR", 42)]
    for text, y0 in lines:
        width = len(text) * 7 * 2 - 2
        put_text(text, (W - width) // 2, y0, 2, chrome)
    # italic shear: shift rows right as they go up
    sheared = [[0] * W for _ in range(H)]
    for y in range(H):
        sh = (H - y) // 6 - 4
        for x in range(W):
            v = px[y][x]
            if v:
                xx = x + sh
                if 0 <= xx < W:
                    sheared[y][xx] = v
    px = sheared
    out = [r[:] for r in px]
    for y in range(H):
        for x in range(W):
            if px[y][x]:
                for dx, dy in ((1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (-1, -1), (1, -1), (-1, 1)):
                    xx, yy = x + dx, y + dy
                    if 0 <= xx < W and 0 <= yy < H and px[yy][xx] == 0 and out[yy][xx] == 0:
                        out[yy][xx] = 6
    for y in range(H - 1, -1, -1):
        for x in range(W - 1, -1, -1):
            if out[y][x] == 6:
                xx, yy = x + 1, y + 2
                if xx < W and yy < H and out[yy][xx] == 0:
                    out[yy][xx] = 7
    # red pill
    pw, ph = 104, 13
    px0, py0 = (W - pw) // 2 + 10, 63
    for y in range(ph):
        for x in range(pw):
            cx = min(x, pw - 1 - x)
            cy = abs(y - (ph - 1) / 2)
            # rounded ends
            r = (ph - 1) / 2
            if cx < r and (r - cx) ** 2 + cy ** 2 > r * r:
                continue
            edge = y == 0 or y == ph - 1 or ((r - cx) ** 2 + cy ** 2 > (r - 1.2) ** 2 and cx < r)
            out[py0 + y][px0 + x] = 9 if edge else 8
    label = "ANDOR EDITION"
    lw = len(label) * 6 - 1
    for ci, ch in enumerate(label):
        for y, row in enumerate(FONT[ch]):
            for x, c in enumerate(row):
                if c == "#":
                    out[py0 + 3 + y][px0 + (pw - lw) // 2 + ci * 6 + x] = 5
    return out


logo_px = render_logo()
logo_tiles = [[[0] * 8 for _ in range(8)]]
lidx = {pack_tile(logo_tiles[0]): 0}
logo_map = []
for ty in range(LOGO_ROWS):
    for tx in range(30):
        t = [logo_px[ty * 8 + y][tx * 8:tx * 8 + 8] for y in range(8)]
        k = pack_tile(t)
        if k not in lidx:
            lidx[k] = len(logo_tiles)
            logo_tiles.append(t)
        logo_map.append(lidx[k])
with open(os.path.join(BGD, "logo.bin"), "wb") as f:
    for t in logo_tiles:
        f.write(pack_tile(t))
LOGO_PAL = [NAVY] * 16
LOGO_PAL[1] = hexc("ffffff")
LOGO_PAL[2] = hexc("d8e0f0")
LOGO_PAL[3] = hexc("a0b0d0")
LOGO_PAL[4] = hexc("e8f0ff")
LOGO_PAL[5] = WHITE
LOGO_PAL[6] = hexc("0c1236")
LOGO_PAL[7] = hexc("03040e")
LOGO_PAL[8] = hexc("e03028")
LOGO_PAL[9] = hexc("8a1410")
# a debug preview of the logo
img = Image.new("RGB", (240, LOGO_ROWS * 8))
for y in range(LOGO_ROWS * 8):
    for x in range(240):
        img.putpixel((x, y), LOGO_PAL[logo_px[y][x]])
img.resize((480, LOGO_ROWS * 16), Image.NEAREST).save(os.path.join(ROOT, "tools", "preview_logo.png"))

# ----------------------------------------------------------------- sprites
TRANSPARENT = (0, 0, 0, 0)


def new(w, h):
    return Image.new("RGBA", (w, h), TRANSPARENT)


def mask_from_poly(w, h, pts, ss=4):
    """Rasterize polygon with supersampling coverage >= 0.5."""
    big = Image.new("L", (w * ss, h * ss), 0)
    d = ImageDraw.Draw(big)
    d.polygon([(x * ss, y * ss) for x, y in pts], fill=255)
    small = big.resize((w, h), Image.BOX)
    return [[small.getpixel((x, y)) >= 110 for x in range(w)] for y in range(h)]


def mask_circle(w, h, cx, cy, r, inner=0.0):
    m = [[False] * w for _ in range(h)]
    for y in range(h):
        for x in range(w):
            d = math.hypot(x + 0.5 - cx, y + 0.5 - cy)
            m[y][x] = inner <= d <= r
    return m


def shade(m, outline, fill, core=None, core_m=None, hi=None):
    """Outline bright, interior fill; optional core mask colour; optional highlight."""
    h = len(m)
    w = len(m[0])
    img = new(w, h)
    for y in range(h):
        for x in range(w):
            if not m[y][x]:
                continue
            edge = False
            for dx, dy in ((1, 0), (-1, 0), (0, 1), (0, -1)):
                xx, yy = x + dx, y + dy
                if not (0 <= xx < w and 0 <= yy < h) or not m[yy][xx]:
                    edge = True
            c = outline if edge else fill
            if core_m and core_m[y][x] and not edge:
                c = core
            img.putpixel((x, y), c + (255,))
    if hi:
        for (x, y) in hi:
            if 0 <= x < w and 0 <= y < h and m[y][x]:
                img.putpixel((x, y), WHITE + (255,))
    return img


def silhouette(img, colour=WHITE):
    out = new(*img.size)
    for y in range(img.size[1]):
        for x in range(img.size[0]):
            if img.getpixel((x, y))[3]:
                out.putpixel((x, y), colour + (255,))
    return out


def strip(frames, name):
    w, h = frames[0].size
    s = new(w * len(frames), h)
    for i, f in enumerate(frames):
        s.paste(f, (i * w, 0))
    s.save(os.path.join(SPR, name + ".png"))
    return s


def regular_poly(cx, cy, r, n, rot=0.0):
    return [(cx + r * math.cos(rot + 2 * math.pi * i / n), cy + r * math.sin(rot + 2 * math.pi * i / n)) for i in range(n)]


def star_poly(cx, cy, r1, r2, n, rot=-math.pi / 2):
    pts = []
    for i in range(n * 2):
        r = r1 if i % 2 == 0 else r2
        a = rot + math.pi * i / n
        pts.append((cx + r * math.cos(a), cy + r * math.sin(a)))
    return pts


def enemy(name, pts_fn, outline, fill, core, core_r=2.0, size=16):
    frames = []
    for f in range(2):
        grow = 0.0 if f == 0 else 0.6
        m = mask_from_poly(size, size, pts_fn(grow))
        c = size / 2
        cm = mask_circle(size, size, c, c, core_r + (0.6 if f else 0))
        frames.append(shade(m, outline if f == 0 else WHITE, fill, core, cm))
    frames.append(silhouette(frames[0]))
    strip(frames, name)


# Needle: elongated diamond pointing right (rotation applied in game).
def needle_frames(body, glow, dark, name):
    frames = []
    for f in range(3):
        img = new(16, 16)
        L = 7.4
        Wd = 2.6 if f != 1 else 3.0
        pts = [(8 + L, 8), (8, 8 - Wd), (8 - L + 1.5, 8), (8, 8 + Wd)]
        m = mask_from_poly(16, 16, pts)
        # frame 2: cooling down (dimmed)
        img = shade(m, glow, body) if f != 2 else shade(m, body, dark)
        # bright tip and eye
        for (x, y) in ((14, 7), (14, 8), (13, 7), (13, 8)):
            if img.getpixel((x, y))[3]:
                img.putpixel((x, y), WHITE + (255,))
        # tail notch darker
        for (x, y) in ((2, 7), (2, 8), (3, 7), (3, 8)):
            if img.getpixel((x, y))[3]:
                img.putpixel((x, y), dark + (255,))
        frames.append(img)
    frames.append(silhouette(frames[0]))
    strip(frames, name)


needle_frames(hexc("a8f8ff"), CYAN, CYAN_D, "needle")
needle_frames(hexc("ffe8a0"), GOLD, GOLD_D, "needle_swift")
needle_frames(hexc("ffc0e8"), MAGENTA, MAGENTA_D, "needle_heavy")
needle_frames(hexc("d8ffb0"), LIME, LIME_D, "needle_twin")

enemy("drifter", lambda g: regular_poly(8, 8.5, 6.2 + g, 3, -math.pi / 2), MAGENTA, MAGENTA_D, hexc("ffd0f0"), 1.6)
enemy("bulwark", lambda g: [(2 - g, 2 - g), (14 + g, 2 - g), (14 + g, 14 + g), (2 - g, 14 + g)], ORANGE, ORANGE_D, hexc("ffe0b0"), 2.4)
enemy("spitter", lambda g: regular_poly(8, 8, 6.6 + g, 6, 0), LIME, LIME_D, hexc("f0ffd0"), 2.2)
enemy("cutter", lambda g: [(8, 0.5 - g), (11 + g * 0.5, 8), (8, 15.5 + g), (5 - g * 0.5, 8)], RED, RED_D, hexc("ffd0d0"), 1.2)
enemy("weaver", lambda g: star_poly(8, 8.3, 7.2 + g, 3.2, 5), VIOLET, VIOLET_D, hexc("f0e0ff"), 1.8)


# Splitter: ring (circle outline thick)
def splitter():
    frames = []
    for f in range(2):
        r = 6.8 + (0.6 if f else 0)
        m = mask_circle(16, 16, 8, 8, r)
        inner = mask_circle(16, 16, 8, 8, 3.2)
        img = new(16, 16)
        for y in range(16):
            for x in range(16):
                if m[y][x]:
                    d = math.hypot(x + 0.5 - 8, y + 0.5 - 8)
                    if d > r - 1.2:
                        c = WHITE if f else GOLD
                    elif d < 3.2:
                        c = hexc("fff0b0") if d < 1.6 else GOLD_D
                    elif d < 4.4:
                        c = GOLD
                    else:
                        c = hexc("806010")
                    img.putpixel((x, y), c + (255,))
        frames.append(img)
    frames.append(silhouette(frames[0]))
    strip(frames, "splitter")


splitter()

# mini drifter 8x8
frames = []
for f in range(2):
    m = mask_from_poly(8, 8, regular_poly(4, 4.4, 3.6 + 0.4 * f, 3, -math.pi / 2))
    frames.append(shade(m, MAGENTA if f == 0 else WHITE, MAGENTA_D))
frames.append(silhouette(frames[0]))
strip(frames, "mini")

# bullet 8x8
frames = []
for f in range(2):
    img = new(8, 8)
    r = 2.6 + 0.5 * f
    for y in range(8):
        for x in range(8):
            d = math.hypot(x + 0.5 - 4, y + 0.5 - 4)
            if d <= r:
                img.putpixel((x, y), (WHITE if d < 1.2 else (hexc("ffd080") if d < 2 else ORANGE)) + (255,))
    frames.append(img)
strip(frames, "bullet")

# hazard (weaver trail) 8x8
frames = []
for f in range(2):
    img = new(8, 8)
    pts = [(1, 1), (6, 6)] if f == 0 else [(1, 6), (6, 1)]
    d = ImageDraw.Draw(img)
    d.line([(1, 1), (6, 6)], fill=VIOLET + (255,))
    d.line([(1, 6), (6, 1)], fill=VIOLET + (255,))
    img.putpixel((3, 3), WHITE + (255,))
    img.putpixel((4, 4), WHITE + (255,))
    if f:
        img.putpixel((3, 4), hexc("f0e0ff") + (255,))
        img.putpixel((4, 3), hexc("f0e0ff") + (255,))
    frames.append(img)
strip(frames, "hazard")

# sparks: 4 frames per colour
SPARK_COLS = {"cyan": (CYAN, hexc("d8ffff")), "magenta": (MAGENTA, hexc("ffd0f0")), "orange": (ORANGE, hexc("ffe0b0")),
              "lime": (LIME, hexc("f0ffd0")), "gold": (GOLD, hexc("fff6c0")), "violet": (VIOLET, hexc("f0e0ff")),
              "red": (RED, hexc("ffd0d0")), "white": (GREY, WHITE)}
for name, (c, hi) in SPARK_COLS.items():
    frames = []
    for f in range(4):
        img = new(8, 8)
        if f == 0:
            for (x, y) in ((3, 1), (3, 2), (3, 4), (3, 5), (1, 3), (2, 3), (4, 3), (5, 3), (4, 4), (4, 2), (2, 4), (2, 2)):
                img.putpixel((x, y), c + (255,))
            img.putpixel((3, 3), WHITE + (255,))
        elif f == 1:
            for (x, y) in ((3, 2), (3, 4), (2, 3), (4, 3)):
                img.putpixel((x, y), c + (255,))
            img.putpixel((3, 3), hi + (255,))
        elif f == 2:
            for (x, y) in ((3, 3), (4, 3), (3, 4), (4, 4)):
                img.putpixel((x, y), c + (255,))
        else:
            img.putpixel((3, 3), c + (255,))
        frames.append(img)
    strip(frames, "spark_" + name)

# telegraph ring 16x16 shrinking, 4 frames
frames = []
for f in range(4):
    r = 7.6 - f * 1.6
    m = mask_circle(16, 16, 8, 8, r, r - 1.3)
    img = new(16, 16)
    for y in range(16):
        for x in range(16):
            if m[y][x]:
                img.putpixel((x, y), (WHITE if f == 3 else MAGENTA) + (255,))
    # centre dot
    img.putpixel((7, 7), WHITE + (255,))
    img.putpixel((8, 8), WHITE + (255,))
    frames.append(img)
strip(frames, "telegraph")

# stitch shockwave ring 32x32, 4 frames expanding
frames = []
for f in range(4):
    r = 6 + f * 3.3
    m = mask_circle(32, 32, 16, 16, r, r - 1.6)
    img = new(32, 32)
    for y in range(32):
        for x in range(32):
            if m[y][x]:
                img.putpixel((x, y), (WHITE if f < 2 else CYAN) + (255,))
    frames.append(img)
strip(frames, "ring")

# pickups 8x8: heart (2 frames), pulse orb (2 frames), magnet star
frames = []
for f in range(2):
    img = new(8, 8)
    rows = SPECIAL["HEART"]
    for y, r in enumerate(rows):
        for x, ch in enumerate(r):
            if ch == "1":
                img.putpixel((x, y), (RED if f == 0 else hexc("ff9098")) + (255,))
    img.putpixel((2, 2), WHITE + (255,))
    frames.append(img)
strip(frames, "heart")
frames = []
for f in range(2):
    img = new(8, 8)
    for y in range(8):
        for x in range(8):
            d = math.hypot(x + 0.5 - 4, y + 0.5 - 4)
            if d <= 3.4:
                c = WHITE if d < 1.3 + f * 0.6 else (VIOLET if d < 2.6 else VIOLET_D)
                img.putpixel((x, y), c + (255,))
    frames.append(img)
strip(frames, "orb")

# small digits for score popups (8x8): 0-9, +, x
for name, col in (("digits_gold", GOLD), ("digits_white", WHITE), ("digits_cyan", CYAN)):
    frames = []
    for ch in "0123456789+X":
        img = new(8, 8)
        t = glyph_tile(FONT[ch])
        for y in range(8):
            for x in range(8):
                if t[y][x] == 1:
                    img.putpixel((x, y), col + (255,))
                elif t[y][x] == 2:
                    img.putpixel((x, y), SHADOW + (255,))
        frames.append(img)
    strip(frames, name)

# Boss core 64x64: a knot of interlocking rings
def boss_core(name, outer, outer_d, inner, inner_d, core_hi, lobes, phase):
    frames = []
    for f in range(3):
        img = new(64, 64)
        for y in range(64):
            for x in range(64):
                cx, cy = x + 0.5 - 32, y + 0.5 - 32
                d = math.hypot(cx, cy)
                a = math.atan2(cy, cx)
                c = None
                lobe = 22 + 5 * math.cos(lobes * a + phase + (0.4 if f == 1 else 0))
                if abs(d - lobe) < 2.2:
                    c = outer if abs(d - lobe) < 1.1 else outer_d
                inn = 13 + 3 * math.cos(lobes * a + math.pi + phase)
                if abs(d - inn) < 1.8:
                    c = inner if abs(d - inn) < 0.9 else inner_d
                if d < 8:
                    c = core_hi if d < 3.5 else (inner if d < 6 else inner_d)
                    if f == 2:
                        c = WHITE if d < 5 else core_hi
                if c:
                    img.putpixel((x, y), c + (255,))
        frames.append(img)
    frames.append(silhouette(frames[0]))
    strip(frames, name)


boss_core("boss_core", VIOLET, VIOLET_D, MAGENTA, MAGENTA_D, hexc("ffd0f0"), 3, 0)
boss_core("boss_core2", hexc("ff80c0"), hexc("a03060"), GOLD, GOLD_D, hexc("fff0b0"), 4, 0.3)
boss_core("boss_core3", hexc("60e0d0"), hexc("207868"), CYAN, CYAN_D, hexc("e0ffff"), 5, 0.6)
boss_core("boss_core4", ORANGE, ORANGE_D, RED, RED_D, hexc("ffe0c0"), 6, 0.2)
# armour plate 16x16
frames = []
for f in range(2):
    m = mask_from_poly(16, 16, [(3, 2), (13, 2), (15, 8), (13, 14), (3, 14), (5, 8)])
    frames.append(shade(m, hexc("d0d8ff") if f == 0 else WHITE, GREY_D, GREY, mask_circle(16, 16, 9, 8, 2)))
frames.append(silhouette(frames[0]))
strip(frames, "plate")

# Upgrade icons 16x16 (one strip, 18 frames), drawn as simple glyph art in gold/cyan
ICONS = [
    # each: list of (kind, args)
    "segment", "fardash", "quickdash", "hotthread", "field", "pulse", "magnet", "ricochet", "edge",
    "wide", "lasting", "heart", "chain", "ghost", "combo", "speed", "shards", "bounty",
]


def icon(kind):
    img = new(16, 16)
    d = ImageDraw.Draw(img)
    C = CYAN + (255,)
    G = GOLD + (255,)
    W_ = WHITE + (255,)
    M = MAGENTA + (255,)
    if kind == "segment":
        d.line([(2, 12), (6, 4), (10, 12), (14, 4)], fill=C)
        for p in ((2, 12), (6, 4), (10, 12), (14, 4)):
            d.point(p, fill=W_)
    elif kind == "fardash":
        d.line([(1, 8), (12, 8)], fill=C)
        d.polygon([(10, 4), (15, 8), (10, 12)], fill=W_)
        d.line([(1, 5), (6, 5)], fill=G)
        d.line([(1, 11), (6, 11)], fill=G)
    elif kind == "quickdash":
        d.polygon([(9, 1), (3, 9), (8, 9), (6, 15), (13, 6), (8, 6)], fill=G)
    elif kind == "hotthread":
        d.line([(1, 12), (15, 12)], fill=C)
        d.polygon([(8, 2), (12, 9), (8, 11), (4, 9)], fill=(255, 128, 64, 255))
        d.point((8, 7), fill=W_)
    elif kind == "field":
        d.ellipse([(2, 2), (13, 13)], outline=C)
        d.ellipse([(5, 5), (10, 10)], outline=W_)
    elif kind == "pulse":
        d.ellipse([(1, 1), (14, 14)], outline=(176, 128, 255, 255))
        d.ellipse([(5, 5), (10, 10)], fill=W_)
    elif kind == "magnet":
        d.arc([(3, 2), (12, 11)], 180, 360, fill=RED + (255,), width=3)
        d.rectangle([(3, 7), (5, 13)], fill=RED + (255,))
        d.rectangle([(10, 7), (12, 13)], fill=RED + (255,))
        d.rectangle([(3, 12), (5, 13)], fill=W_)
        d.rectangle([(10, 12), (12, 13)], fill=W_)
    elif kind == "ricochet":
        d.line([(1, 2), (8, 13), (15, 2)], fill=C)
        d.line([(0, 14), (15, 14)], fill=G)
        d.point((8, 13), fill=W_)
    elif kind == "edge":
        d.polygon([(2, 14), (13, 3), (14, 2), (12, 5)], fill=W_)
        d.line([(2, 14), (13, 3)], fill=C)
        d.line([(3, 9), (6, 12)], fill=G)
    elif kind == "wide":
        d.polygon([(8, 1), (15, 8), (8, 15), (1, 8)], outline=C)
        d.polygon([(8, 4), (12, 8), (8, 12), (4, 8)], fill=M)
    elif kind == "lasting":
        d.ellipse([(2, 2), (13, 13)], outline=G)
        d.line([(8, 8), (8, 4)], fill=W_)
        d.line([(8, 8), (11, 9)], fill=W_)
    elif kind == "heart":
        for y, r in enumerate(SPECIAL["HEART"]):
            for x, ch in enumerate(r):
                if ch == "1":
                    d.rectangle([(x * 2, y * 2 + 1), (x * 2 + 1, y * 2 + 2)], fill=RED + (255,))
        d.point((4, 5), fill=W_)
    elif kind == "chain":
        d.ellipse([(1, 4), (9, 11)], outline=C)
        d.ellipse([(6, 4), (14, 11)], outline=G)
    elif kind == "ghost":
        d.polygon([(8, 2), (13, 8), (8, 14), (3, 8)], outline=(200, 208, 255, 160))
        d.polygon([(10, 2), (15, 8), (10, 14), (5, 8)], outline=W_)
    elif kind == "combo":
        d.line([(3, 3), (12, 12)], fill=G)
        d.line([(3, 12), (12, 3)], fill=G)
        d.text((9, 7), "", fill=W_)
        d.rectangle([(10, 10), (14, 14)], fill=M)
    elif kind == "speed":
        d.polygon([(2, 3), (8, 8), (2, 13)], fill=C)
        d.polygon([(8, 3), (14, 8), (8, 13)], fill=W_)
    elif kind == "shards":
        for a in range(6):
            ang = a * math.pi / 3
            d.line([(8, 8), (8 + 6 * math.cos(ang), 8 + 6 * math.sin(ang))], fill=M if a % 2 else G)
        d.point((8, 8), fill=W_)
    elif kind == "bounty":
        d.polygon(star_poly(8, 8.5, 7, 3, 5), fill=G)
        d.point((8, 8), fill=W_)
    # Convert any partial alpha to full, to keep palette small
    for y in range(16):
        for x in range(16):
            p = img.getpixel((x, y))
            if 0 < p[3] < 255:
                img.putpixel((x, y), p[:3] + (255,))
    return img


strip([icon(k) for k in ICONS], "icons")

# Cursor/needle small for menus 16x16 (static right-pointing needle in white)
needle_cursor = new(16, 8)
m = mask_from_poly(16, 8, [(15, 4), (8, 1.5), (1, 4), (8, 6.5)])
needle_cursor = shade(m, CYAN, hexc("a8f8ff"))
needle_cursor.putpixel((14, 3), WHITE + (255,))
needle_cursor.putpixel((14, 4), WHITE + (255,))
strip([needle_cursor], "cursor")

# ---------------------------------------------------------------- rust out
def pal_rs(name, p):
    vals = ", ".join("Rgb15(0x%04x)" % rgb15(c) for c in p)
    return f"pub static {name}: Palette16 = Palette16::new([{vals}]);\n"


rs = []
rs.append("// @generated by tools/gen_gfx.py. Do not edit.\n")
rs.append("#![allow(dead_code)]\n")
rs.append("use agb::display::{Palette16, Rgb15};\n\n")
for i, (k, p) in enumerate(UI_PALS.items()):
    rs.append(pal_rs("UI_PAL_" + k, p))
rs.append("pub static UI_PAL_ORDER: [&Palette16; %d] = [%s];\n" % (len(UI_PALS), ", ".join("&UI_PAL_" + k for k in UI_PALS)))
for i, k in enumerate(UI_PALS):
    rs.append(f"pub const PAL_{k}: u8 = {i};\n")
for i, p in enumerate(SECTOR_PALS):
    rs.append(pal_rs(f"SECTOR_PAL_{i}", p))
rs.append("pub static SECTOR_PALS: [&Palette16; 4] = [&SECTOR_PAL_0, &SECTOR_PAL_1, &SECTOR_PAL_2, &SECTOR_PAL_3];\n")
rs.append(pal_rs("THREAD_PAL", THREAD_PAL))
rs.append(pal_rs("LOGO_PAL", LOGO_PAL))
rs.append(f"pub const SPECIAL_BASE: u16 = {SPECIAL_BASE};\n")
for i, k in enumerate(SPECIAL_ORDER):
    rs.append(f"pub const T_{k}: u16 = {SPECIAL_BASE + i};\n")
rs.append(f"pub const PANEL_BASE: u16 = {PANEL_BASE};\n")
rs.append(f"pub const SOLID_BASE: u16 = {SOLID_BASE};\n")
rs.append(f"pub const OPAQUE_BASE: u16 = {OPAQUE_BASE};\n")
rs.append(f"pub const BIG_BASE: u16 = {BIG_BASE};\n")
rs.append(f"pub const BIG_OPAQUE_BASE: u16 = {BIG_OPAQUE_BASE};\n")
rs.append(f"pub const BIG_CHARS: &[u8] = b\"{BIG_CHARS}\";\n")
rs.append(f"pub const UI_TILE_COUNT: usize = {len(ui_tiles)};\n")
rs.append(f"pub const FAR_MAP: [u16; 1024] = {far_map};\n")
rs.append(f"pub const NEAR_MAP: [u16; 1024] = {near_map};\n")
rs.append(f"pub const LOGO_ROWS: usize = {LOGO_ROWS};\n")
rs.append(f"pub const LOGO_MAP: [u16; {LOGO_ROWS * 30}] = {logo_map};\n")
rs.append(f"pub const ICON_NAMES: [&str; {len(ICONS)}] = {[k for k in ICONS]};\n".replace("'", '"'))
with open(os.path.join(GEN, "gfx.rs"), "w") as f:
    f.write("".join(rs))

print("ui tiles", len(ui_tiles), "far", len(far_tiles), "near", len(near_tiles), "logo", len(logo_tiles))
