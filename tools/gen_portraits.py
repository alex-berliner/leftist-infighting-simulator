#!/usr/bin/env python3
"""Pixel-art 32x32 character portraits (2 frames: mouth closed / open) -> game/gfx/sprites/portraits.png"""
import math, os
from PIL import Image

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
OUT = os.path.join(ROOT, "game", "gfx", "sprites", "portraits.png")


def hx(h):
    h = h.lstrip("#")
    return tuple(int(h[i:i + 2], 16) for i in (0, 2, 4))


def dark(c, k=0.72):
    return tuple(max(0, int(v * k)) for v in c)


def light(c, k=1.25):
    return tuple(min(255, int(v * k + 12)) for v in c)


OUTLINE = hx("0a0a18")
EYE = hx("140c0c")
WHITE = hx("f4f4f4")
LIP = hx("8a3a3a")


def ell(cx, cy, rx, ry, x, y):
    return ((x + 0.5 - cx) / rx) ** 2 + ((y + 0.5 - cy) / ry) ** 2 <= 1.0


def portrait(p, mouth_open):
    W = H = 32
    img = [[None] * W for _ in range(H)]

    def put(x, y, c):
        if 0 <= x < W and 0 <= y < H:
            img[y][x] = c

    skin = hx(p["skin"])
    skin_d = dark(skin, 0.8)
    hair = hx(p.get("hair", "000000"))
    hair_d = dark(hair)
    cloth = hx(p["cloth"])
    cloth_d = dark(cloth)
    cloth_l = light(cloth, 1.15)
    style = p.get("style", "short")

    # --- hair behind the head
    if style == "wild":
        for y in range(H):
            for x in range(W):
                jag = 1.0 + 0.12 * math.sin(x * 1.7 + y * 0.9)
                if ell(16, 10, 11.5 * jag, 9, x, y) and y < 18:
                    put(x, y, hair if (x + y) % 3 else hair_d)
    elif style == "bob":
        for y in range(H):
            for x in range(W):
                if ell(16, 12, 9.5, 10.5, x, y) and y < 21:
                    put(x, y, hair if x < 20 else hair_d)
    elif style == "bun":
        for y in range(H):
            for x in range(W):
                if ell(16, 4, 4.5, 3.5, x, y):
                    put(x, y, hair_d if (x + y) % 4 == 0 else hair)
    elif style == "curly":
        for y in range(H):
            for x in range(W):
                if ell(16, 9, 10, 8, x, y) and y < 15:
                    put(x, y, hair if (x * 3 + y * 5) % 7 else hair_d)
    elif style == "hood":
        for y in range(H):
            for x in range(W):
                if ell(16, 13, 11, 13, x, y) and y < 26:
                    put(x, y, cloth_d if x > 18 else cloth)

    # --- clothes / shoulders
    for y in range(22, H):
        for x in range(W):
            if ell(16, 33, 15, 11, x, y):
                put(x, y, cloth_d if x > 22 else cloth)
    cs = p.get("clothes", "plain")
    if cs == "armor":
        for x in range(3, 29):
            put(x, 26, light(cloth, 1.3))
            if x % 5 == 0:
                for y in range(26, 32):
                    put(x, y, cloth_d)
        for y in range(22, 28):
            put(9, y, hx("9aa4ae"))
            put(22, y, hx("9aa4ae"))
    elif cs == "collar":
        for y in range(19, 27):
            for x in range(11, 21):
                if abs(x - 15.5) > 2.4 - (y - 19) * 0.15:
                    put(x, y, cloth_l if x < 16 else cloth)
    elif cs == "pattern":
        for y in range(23, 32):
            for x in range(2, 30):
                if img[y][x] and (x * 7 + y * 3) % 5 == 0:
                    put(x, y, hx("d8dcf0"))
        for y in range(22, 27):
            put(14, y, skin_d)
            put(17, y, skin_d)
    elif cs == "jacket":
        for y in range(23, 32):
            put(15 - (y - 23) // 2, y, cloth_l)
            put(16 + (y - 23) // 2, y, cloth_d)
    elif cs == "prison":
        for x in range(2, 30):
            if img[28][x]:
                put(x, 28, hx("e8a020"))
    elif cs == "uniform":
        for y in range(20, 25):
            for x in range(12, 20):
                put(x, y, hx("101014"))
        for x in range(6, 10):
            put(x, 27, hx("c03030"))
            put(x, 28, hx("3060c0"))
    elif cs == "scarf":
        for y in range(21, 25):
            for x in range(10, 22):
                if ell(16, 23, 6.5, 2.4, x, y):
                    put(x, y, hx("b03a30") if (x + y) % 3 else hx("801e18"))

    # --- neck
    for y in range(18, 23):
        for x in range(13, 19):
            if img[y][x] is None or y < 21:
                put(x, y, skin_d if x > 16 else skin)
    if cs == "collar":
        for y in range(20, 25):
            for x in range(12, 20):
                if abs(x - 15.5) > 2.6:
                    put(x, y, cloth_l if x < 16 else cloth)

    # --- head
    for y in range(H):
        for x in range(W):
            if ell(16, 12.5, 7.2, 8.8, x, y):
                put(x, y, skin_d if x >= 21 else skin)
    # ears
    put(8, 12, skin_d)
    put(8, 13, skin_d)
    put(23, 12, skin_d)
    put(23, 13, skin_d)

    # --- beard
    bc = p.get("beard")
    if bc:
        b = hx(bc)
        for y in range(14, 23):
            for x in range(W):
                if ell(16, 13.5, 7.4, 9.4, x, y) and y >= 15 + (abs(x - 16) < 3 and y < 17):
                    put(x, y, b if (x + y) % 4 else dark(b, 0.85))

    # --- front hair / caps
    if style in ("short", "bob", "bun", "tied", "curly", "cropped"):
        for y in range(H):
            for x in range(W):
                if ell(16, 9.5, 7.8, 6.4, x, y) and y <= 7 + (abs(x - 16) > 5) * 3:
                    put(x, y, hair if x < 20 else hair_d)
        if style == "tied":
            for y in range(8, 14):
                put(24, y, hair_d)
                put(25, y + 1, hair_d)
        if style == "cropped":
            for y in range(3, 6):
                for x in range(10, 23):
                    if img[y][x] == hair:
                        put(x, y, dark(hair, 0.9))
    elif style == "wild":
        for x in range(9, 24):
            for y in range(3, 7 + (x % 3)):
                if ell(16, 9, 8.5, 6.5, x, y):
                    put(x, y, hair if (x + y) % 3 else hair_d)
    elif style == "bald":
        put(13, 6, light(skin, 1.15))
        put(14, 6, light(skin, 1.15))

    # --- face
    if style == "hood":
        for x in (13, 19):
            put(x, 13, hx("ff4040"))
            put(x + 1, 13, hx("ff8080"))
        for y in range(H):
            for x in range(W):
                if img[y][x] in (skin, skin_d):
                    put(x, y, hx("101018"))
    else:
        brow = hx(p.get("brow", p.get("hair", "2a1a10")))
        for x in (12, 13, 19, 20):
            put(x, 10, dark(brow, 0.8))
        for x in (12, 19):
            put(x, 12, EYE)
            put(x + 1, 12, EYE if p.get("narrow") else WHITE)
        put(16, 14, skin_d)
        put(17, 15, skin_d)
        if mouth_open:
            for x in range(14, 19):
                put(x, 18, LIP)
            for x in range(15, 18):
                put(x, 19, hx("2a0a0a"))
        else:
            for x in range(14, 19):
                put(x, 18, LIP if not bc else dark(LIP, 0.8))
        if p.get("scar"):
            for k in range(4):
                put(19 + k // 2, 7 + k, hx("c87a6a"))

    # --- outline
    out = [[c for c in row] for row in img]
    for y in range(H):
        for x in range(W):
            if img[y][x] is None:
                for dx, dy in ((1, 0), (-1, 0), (0, 1), (0, -1)):
                    xx, yy = x + dx, y + dy
                    if 0 <= xx < W and 0 <= yy < H and img[yy][xx] is not None:
                        out[y][x] = OUTLINE
                        break
    im = Image.new("RGBA", (W, H), (0, 0, 0, 0))
    for y in range(H):
        for x in range(W):
            if out[y][x] is not None:
                im.putpixel((x, y), out[y][x] + (255,))
    return im


CHARS = [
    # 0 Saw Gerrera: dark skin, wild grey hair and beard, battered armour
    dict(skin="6a4632", hair="a8a8a8", style="wild", beard="b4b4b4", cloth="5e666e", clothes="armor", scar=True, narrow=True),
    # 1 Luthen Rael: fair, short sandy-grey hair, patterned blue shirt
    dict(skin="e6b496", hair="c8b48c", style="cropped", cloth="34428a", clothes="pattern", narrow=True),
    # 2 Mon Mothma: pale, auburn bob, white high collar
    dict(skin="f0c8b0", hair="b4522c", style="bob", cloth="e8e2d6", clothes="collar"),
    # 3 Anto Kreegyr: brown skin, bald, black beard, green fatigues
    dict(skin="8a5a3a", hair="1a1210", style="bald", beard="201612", cloth="4a5a30", clothes="jacket", brow="1a1210"),
    # 4 Vel Sartha: light skin, dark hair tied back, charcoal jacket
    dict(skin="e8bc9c", hair="2a1a14", style="tied", cloth="3a3a44", clothes="jacket"),
    # 5 Bix Caleen (Ferrix): warm skin, dark curls, rust jacket
    dict(skin="c08a64", hair="2a1810", style="curly", cloth="a04a22", clothes="jacket"),
    # 6 Carro Rylanz (Ghorman Front): older, white hair and beard, brown coat, red scarf
    dict(skin="dca88a", hair="e8e8e0", style="short", beard="e0e0d8", cloth="6a4a2a", clothes="scarf", brow="c8c8c0"),
    # 7 Kino Loy (Narkina 5): bald, prison whites
    dict(skin="e0ae8c", hair="d8d8d8", style="bald", cloth="e4eaee", clothes="prison", brow="a09080"),
    # 8 Dedra Meero (ISB): pale, red-orange bun, grey-white uniform with black collar
    dict(skin="f4d4c2", hair="d8642a", style="bun", cloth="cfd3d8", clothes="uniform"),
    # 9 Start your own: hooded unknown
    dict(skin="000000", style="hood", cloth="2c3048", clothes="plain"),
    # 10 Syril Karn: pale, neat brown side part, grey tunic
    dict(skin="f0cdb8", hair="6a4a30", style="short", cloth="8a8e96", clothes="plain", narrow=True),
    # 11 Kleya Marki: fair, long dark-auburn hair, dark green coat with high collar
    dict(skin="eec2a4", hair="5a2a1c", style="bob", cloth="2e4a3a", clothes="collar", narrow=True),
]

frames = []
for c in CHARS:
    frames.append(portrait(c, False))
    frames.append(portrait(c, True))

# Share palettes: quantize groups of portraits to 15 colours each so the sprite
# palette optimiser can pack them into three 16-colour palettes.
GROUPS = [[0, 3, 5, 6], [1, 2, 4, 8], [7, 9, 10, 11]]
for g in GROUPS:
    idx = [i * 2 + k for i in g for k in (0, 1)]
    sheet = Image.new("RGB", (32 * len(idx), 32), (0, 0, 0))
    mask = Image.new("L", (32 * len(idx), 32), 0)
    for j, fi in enumerate(idx):
        sheet.paste(frames[fi].convert("RGB"), (j * 32, 0))
        mask.paste(frames[fi].split()[3], (j * 32, 0))
    # only opaque pixels count: copy a known opaque colour into transparent pixels
    q = sheet.quantize(colors=15, method=Image.Quantize.MEDIANCUT, dither=Image.Dither.NONE).convert("RGB")
    for j, fi in enumerate(idx):
        f = Image.new("RGBA", (32, 32), (0, 0, 0, 0))
        crop = q.crop((j * 32, 0, j * 32 + 32, 32))
        m = mask.crop((j * 32, 0, j * 32 + 32, 32))
        for y in range(32):
            for x in range(32):
                if m.getpixel((x, y)) > 0:
                    f.putpixel((x, y), crop.getpixel((x, y)) + (255,))
        frames[fi] = f
    cols = set()
    for fi in idx:
        cols |= {frames[fi].getpixel((x, y))[:3] for y in range(32) for x in range(32) if frames[fi].getpixel((x, y))[3]}
    print("group", g, "colours", len(cols))
strip = Image.new("RGBA", (32 * len(frames), 32), (0, 0, 0, 0))
for i, f in enumerate(frames):
    strip.paste(f, (i * 32, 0))
strip.save(OUT)
prev = Image.new("RGBA", (32 * len(CHARS), 32), (10, 12, 34, 255))
for i in range(len(CHARS)):
    prev.alpha_composite(frames[i * 2], (i * 32, 0))
prev.resize((32 * len(CHARS) * 3, 96), Image.NEAREST).save(os.path.join(ROOT, "tools", "preview_portraits.png"))
print("portraits", len(CHARS))
