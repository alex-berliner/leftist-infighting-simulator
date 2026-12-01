#!/usr/bin/env python3
"""Synthesize Nova Stitch sound effects as 18157 Hz mono 8-bit WAVs."""
import os
import wave

import numpy as np

SR = 18157
ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
OUT = os.path.join(ROOT, "game", "sfx")
os.makedirs(OUT, exist_ok=True)
rng = np.random.default_rng(3)


def t(d):
    return np.arange(int(SR * d)) / SR


def env(n, a=0.005, r=None, curve=2.0):
    """Attack then exponential-ish decay to zero over n samples."""
    x = np.ones(n)
    na = max(1, int(SR * a))
    x[:na] = np.linspace(0, 1, na)
    rest = n - na
    if rest > 0:
        x[na:] = np.linspace(1, 0, rest) ** curve
    return x


def osc(freq, dur, kind="sq", duty=0.5):
    n = int(SR * dur)
    f = np.broadcast_to(np.asarray(freq, dtype=float), (n,)) if np.ndim(freq) else np.full(n, float(freq))
    ph = np.cumsum(f) / SR
    p = ph % 1.0
    if kind == "sq":
        return np.where(p < duty, 1.0, -1.0)
    if kind == "tri":
        return 4 * np.abs(p - 0.5) - 1
    if kind == "saw":
        return 2 * p - 1
    if kind == "sin":
        return np.sin(2 * np.pi * ph)
    raise ValueError(kind)


def noise(dur, lp=1.0):
    n = int(SR * dur)
    x = rng.uniform(-1, 1, n)
    if lp < 1.0:
        y = np.zeros(n)
        acc = 0.0
        for i in range(n):
            acc += lp * (x[i] - acc)
            y[i] = acc
        x = y / max(1e-6, np.max(np.abs(y)))
    return x


def sweep(f0, f1, dur, curve=1.0):
    n = int(SR * dur)
    k = np.linspace(0, 1, n) ** curve
    return f0 * (f1 / f0) ** k


def mix(*parts):
    n = max(len(p) for p in parts)
    out = np.zeros(n)
    for p in parts:
        out[: len(p)] += p
    return out


def cat(*parts):
    return np.concatenate(parts)


def write(name, x, vol=0.9):
    x = np.asarray(x, dtype=float)
    peak = np.max(np.abs(x)) or 1
    x = x / peak * vol
    # tiny fade-out to avoid clicks
    fade = min(len(x), 64)
    x[-fade:] *= np.linspace(1, 0, fade)
    data = np.clip(np.round(x * 127) + 128, 0, 255).astype(np.uint8)
    with wave.open(os.path.join(OUT, name + ".wav"), "wb") as w:
        w.setnchannels(1)
        w.setsampwidth(1)
        w.setframerate(SR)
        w.writeframes(data.tobytes())


def note(n):
    return 440.0 * 2 ** ((n - 69) / 12)


# dash: airy upward whoosh + bright zip
d = 0.16
write("dash", mix(noise(d, 0.35) * env(int(SR * d), 0.01, curve=1.5) * 0.6,
                  osc(sweep(300, 1400, d, 0.6), d, "sq", 0.25) * env(int(SR * d), 0.002, curve=3) * 0.35), 0.7)

# stitch small: sparkling chord arpeggio ping
parts = []
for i, m in enumerate([76, 83, 88]):
    seg = osc(note(m), 0.06, "sq", 0.125) * env(int(SR * 0.06), 0.001, curve=1.5)
    parts.append(seg)
s = cat(*parts)
tail = osc(note(95), 0.25, "tri") * env(int(SR * 0.25), 0.001, curve=2.5)
write("stitch", cat(s, tail) + 0, 0.85)

# stitch big: boom + shimmering rising chord
d = 0.7
boom = osc(sweep(160, 40, d, 0.5), d, "sin") * env(int(SR * d), 0.002, curve=2.5)
nz = noise(d, 0.15) * env(int(SR * d), 0.002, curve=4) * 0.8
chord = sum(osc(note(m) * (1 + 0.003 * k), d, "sq", 0.25) for k, m in enumerate([72, 79, 84, 91])) / 4
chord *= env(int(SR * d), 0.03, curve=2) * 0.6
write("stitch_big", mix(boom, nz, chord), 0.95)

# pop: enemy destroyed, short noisy blip with pitch drop
d = 0.14
write("pop", mix(osc(sweep(900, 120, d, 0.5), d, "sq", 0.5) * env(int(SR * d), 0.001, curve=2) * 0.6,
                 noise(d, 0.5) * env(int(SR * d), 0.001, curve=3) * 0.5), 0.75)

# clank: metallic hit on bulwark
d = 0.18
cl = sum(osc(f, d, "sq", 0.5) for f in (523, 787, 1120)) / 3
write("clank", cl * env(int(SR * d), 0.001, curve=4) + noise(d) * env(int(SR * d), 0.001, curve=8) * 0.4, 0.7)

# shot: spitter fires
d = 0.12
write("shot", osc(sweep(1200, 500, d), d, "sq", 0.25) * env(int(SR * d), 0.001, curve=1.5), 0.45)

# hurt: crunchy descending buzz
d = 0.4
hurt = osc(sweep(500, 70, d, 0.7), d, "saw") * env(int(SR * d), 0.001, curve=1.5)
hurt += noise(d, 0.3) * env(int(SR * d), 0.001, curve=3) * 0.7
write("hurt", hurt, 0.9)

# pulse: deep whomp + reverse shimmer
d = 0.6
wh = osc(sweep(60, 200, d, 0.3), d, "sin") * env(int(SR * d), 0.002, curve=1.8)
sh = osc(sweep(2000, 300, d, 0.5), d, "tri") * env(int(SR * d), 0.002, curve=2) * 0.4
write("pulse", mix(wh, sh, noise(d, 0.08) * env(int(SR * d), 0.002, curve=2) * 0.6), 0.95)

# pickup: bright two-note arp up
write("pickup", cat(osc(note(84), 0.05, "sq", 0.25) * env(int(SR * 0.05), 0.001, curve=1),
                    osc(note(91), 0.12, "sq", 0.25) * env(int(SR * 0.12), 0.001, curve=1.5)), 0.6)

# heal: three-note major arp
write("heal", cat(*[osc(note(m), 0.07, "tri") * env(int(SR * 0.07), 0.001, curve=1) for m in (72, 76, 79)],
                  osc(note(84), 0.25, "tri") * env(int(SR * 0.25), 0.001, curve=2)), 0.8)

# menu move: soft tick
write("menu_move", osc(note(88), 0.035, "sq", 0.125) * env(int(SR * 0.035), 0.001, curve=2), 0.4)
# menu ok: confirm chirp
write("menu_ok", cat(osc(note(79), 0.04, "sq", 0.25) * env(int(SR * 0.04), 0.001, curve=1),
                     osc(note(86), 0.09, "sq", 0.25) * env(int(SR * 0.09), 0.001, curve=2)), 0.55)
# menu back
write("menu_back", cat(osc(note(81), 0.04, "sq", 0.25) * env(int(SR * 0.04), 0.001, curve=1),
                       osc(note(74), 0.08, "sq", 0.25) * env(int(SR * 0.08), 0.001, curve=2)), 0.5)

# spawn telegraph: rising wobble
d = 0.3
write("spawn", osc(sweep(200, 600, d) * (1 + 0.05 * np.sin(2 * np.pi * 30 * t(d))), d, "tri") * env(int(SR * d), 0.05, curve=1.2), 0.35)

# boss roar: low growl with tremolo
d = 1.2
f = sweep(110, 45, d, 0.8)
roar = osc(f, d, "saw") * (0.6 + 0.4 * np.sin(2 * np.pi * 18 * t(d))) + osc(f * 1.01, d, "sq") * 0.5
roar += noise(d, 0.1) * 0.6
write("roar", roar * env(int(SR * d), 0.08, curve=1.2), 0.95)

# boss hit: heavy impact
d = 0.35
write("boss_hit", mix(osc(sweep(200, 50, d, 0.4), d, "sq") * env(int(SR * d), 0.001, curve=2),
                      noise(d, 0.4) * env(int(SR * d), 0.001, curve=3)), 0.95)

# thread cut: snap
d = 0.12
write("cut", mix(noise(d) * env(int(SR * d), 0.001, curve=5),
                 osc(sweep(2400, 800, d), d, "sq", 0.125) * env(int(SR * d), 0.001, curve=3) * 0.6), 0.6)

# card: whoosh-in for upgrade cards
d = 0.12
write("card", noise(d, 0.25) * env(int(SR * d), 0.03, curve=1.5), 0.45)

# select upgrade: power-up rising arpeggio
write("powerup", cat(*[osc(note(m), 0.045, "sq", 0.25) * env(int(SR * 0.045), 0.001, curve=1) for m in (67, 71, 74, 79, 83, 86)],
                     osc(note(91), 0.2, "sq", 0.25) * env(int(SR * 0.2), 0.001, curve=2)), 0.55)

# countdown beep / wave start
write("beep", osc(note(81), 0.09, "sq", 0.5) * env(int(SR * 0.09), 0.001, curve=0.6), 0.4)
write("go", osc(note(93), 0.25, "sq", 0.5) * env(int(SR * 0.25), 0.001, curve=1.2), 0.45)

# game over: sad descending
write("gameover", cat(*[osc(note(m), 0.18, "tri") * env(int(SR * 0.18), 0.005, curve=1) for m in (72, 67, 63)],
                      osc(note(60), 0.7, "tri") * env(int(SR * 0.7), 0.005, curve=2)), 0.8)

# combo tick: pitch handled in game via playback speed
write("combo", osc(note(84), 0.05, "sq", 0.125) * env(int(SR * 0.05), 0.001, curve=2), 0.4)

# graze/shield: dash through bulwark immune
d = 0.08
write("deflect", osc(sweep(1600, 1000, d), d, "tri") * env(int(SR * d), 0.001, curve=2), 0.5)

# achievement unlock: sparkle fanfare
write("achieve", cat(*[osc(note(m), 0.06, "sq", 0.25) * env(int(SR * 0.06), 0.001, curve=1) for m in (79, 84, 88)],
                     mix(osc(note(91), 0.4, "sq", 0.25), osc(note(95), 0.4, "tri") * 0.5) * env(int(SR * 0.4), 0.001, curve=2)), 0.6)

# wave clear fanfare: bright major arpeggio with a held top note
write("clear", cat(*[mix(osc(note(m), 0.07, "sq", 0.25), osc(note(m + 12), 0.07, "tri") * 0.4) * env(int(SR * 0.07), 0.001, curve=0.8) for m in (72, 76, 79, 84)],
                   mix(osc(note(88), 0.45, "sq", 0.25), osc(note(91), 0.45, "tri") * 0.5) * env(int(SR * 0.45), 0.002, curve=1.6)), 0.6)

print("wrote", sorted(os.listdir(OUT)))
