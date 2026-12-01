#!/usr/bin/env python3
"""Nova Stitch music generator.

Synthesizes small 8-bit instrument samples, composes every track
programmatically and writes FastTracker II .xm modules that agb_tracker 0.25
(`agb_tracker::include_xm!`) can play through agb's software mixer.

    python3 tools/gen_music.py               # writes game/music/*.xm
    python3 tools/gen_music.py --mixer-hz 32768

agb-specific facts this file relies on (from tracker/agb-xm-core and
tracker/agb-tracker in agb 0.25):

* Playback speed is computed relative to a 32768 Hz mixer. The game runs the
  mixer at 18157 Hz, so every sample's relative-note/finetune is shifted here
  to keep the music in tune. If the game changes mixer frequency, regenerate
  with --mixer-hz.
* A note row only (re)triggers when it carries an instrument number, and
  panning resets to centre on every trigger, so panning is written as an 8xx
  effect on each note.
* agb's mixer quantises per-side channel gain to 1/16. A centred channel at
  volume v gets v/2 per side, so useful volume steps are multiples of 1/8.
* Supported effects used here: volume column (set volume), 4xy vibrato,
  8xx panning, ECx note cut, EDx note delay, key-off (with volume envelope
  sustain + fadeout). Nothing else is needed.
* Songs never end in agb_tracker: after the last order entry playback jumps to
  the restart position. The jingle ends on a silent pattern that is the
  restart position, so it plays once and then stays silent.
* agb looks up the instrument keymap with the 1-based note number
  (keymap[note]), one higher than FT2; keymaps here follow agb.
"""

import argparse
import math
import os
import struct

import numpy as np

# --------------------------------------------------------------------------
# Global settings
# --------------------------------------------------------------------------

MIXER_HZ = 18157          # agb Frequency::Hz18157 (overridable with --mixer-hz)
TRACKER_BASE_HZ = 32768   # agb-xm-core computes speeds relative to this
MAX_PARTIAL_HZ = 7600     # keep partials below the 18157 Hz mixer's Nyquist
MASTER_LEVEL = 0.72      # global sample amplitude: leaves headroom for SFX in the shared mixer
GBA_FPS = 59.7275
ROWS_PER_BAR = 16         # speed 6: one row = one 16th note at the song BPM

OUT_DIR = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "game", "music")


def hz(midi):
    return 440.0 * 2.0 ** ((midi - 69) / 12.0)


def xm_from_midi(midi):
    # XM note 49 = C-4 = MIDI 60
    n = int(midi) - 11
    assert 1 <= n <= 96, midi
    return n


C4_HZ = hz(60)


def tuning_for_rate(rate_at_c4, typical_speed=None):
    """(relative_note, finetune) so XM note C-4 plays `rate_at_c4` source samples/s.

    agb truncates every note's playback speed to 1/256, which makes notes flat by up
    to 1/(256*speed). `typical_speed` (the mixer speed of the sample's usual notes)
    lets us aim half a step high so the error is centred instead of always flat."""
    if typical_speed:
        rate_at_c4 *= 1.0 + 0.5 / (256.0 * typical_speed)
    f_xm = rate_at_c4 * TRACKER_BASE_HZ / MIXER_HZ
    semis = 12.0 * math.log2(f_xm / 8363.0)
    rel = int(round(semis))
    # xmrs reads finetune/127 and agb multiplies by 128 again
    ft = int(round((semis - rel) * 128.0 * 127.0 / 128.0))
    assert -128 <= rel <= 127 and -128 <= ft <= 127
    return rel, ft


# --------------------------------------------------------------------------
# Samples and instruments
# --------------------------------------------------------------------------


class Sample:
    def __init__(self, name, data, rate_at_c4, loop_start=None, loop_len=0, level=1.0,
                 typical_hz=None):
        data = np.asarray(data, dtype=np.float64)
        peak = np.max(np.abs(data)) or 1.0
        data = data / peak * level * MASTER_LEVEL
        self.name = name
        self.pcm = np.clip(np.round(data * 127.0), -128, 127).astype(np.int8)
        speed = None
        if typical_hz:
            # source samples per cycle * cycles per second / mixer rate
            speed = rate_at_c4 / C4_HZ * typical_hz / MIXER_HZ
        self.rel, self.ft = tuning_for_rate(rate_at_c4, speed)
        self.loop_start = 0 if loop_start is None else int(loop_start)
        self.loop_len = int(loop_len) if loop_start is not None else 0


class Instrument:
    def __init__(self, name, samples, keymap=None, env=None, sustain=None, release=None, bpm=120):
        """env: list of (seconds, level 0..1); sustain: env point index; release: seconds
        for a full-volume note to fade out after key-off."""
        self.name = name
        self.samples = samples
        self.keymap = keymap if keymap is not None else [0] * 96
        self.env = env
        self.sustain = sustain
        self.fadeout = 0
        if release:
            # agb subtracts fadeout/32760 from the 0..1 volume every frame
            self.fadeout = int(min(4095, max(1, round(32760.0 / (release * 60.0)))))
        self.bpm = bpm

    def env_points(self):
        if not self.env:
            return []
        pts = []
        last_x = -1
        for sec, lvl in self.env:
            # agb: gba_frames = x * 250 / bpm
            x = int(round(sec * 60.0 * self.bpm / 250.0))
            if x <= last_x:
                x = last_x + 1
            pts.append((x, int(round(max(0.0, min(1.0, lvl)) * 64))))
            last_x = x
        assert 2 <= len(pts) <= 12
        return pts


# --- waveform helpers -----------------------------------------------------


def lp(f, fc, order=1):
    return 1.0 / np.sqrt(1.0 + (np.asarray(f, dtype=float) / fc) ** (2 * order))


def harmonic_cycle(N, amps, phases=None):
    n = np.arange(N) / N
    out = np.zeros(N)
    for k, a in enumerate(amps, 1):
        if a:
            ph = 0.0 if phases is None else phases[k - 1]
            out += a * np.sin(2 * np.pi * k * n + ph)
    return out


def saw_coef(k):
    return 1.0 / k


def tri_coef(k):
    return 0.0 if k % 2 == 0 else ((-1) ** ((k - 1) // 2)) / (k * k)


def square_coef(k):
    return 0.0 if k % 2 == 0 else 1.0 / k


def pulse_coef(duty):
    # sine-series coefficients for a pulse (phase shifted so the series is pure sine)
    return lambda k: (2.0 / (math.pi * k)) * math.sin(math.pi * k * duty)


# Note bands for keymapped, band-limited tonal instruments: (lo, hi XM note, samples/cycle).
# Cycle lengths keep the mixer speed near or above 1 at each band's low end, where
# agb's 1/256 speed truncation costs at most ~3 cents (E1 at 512 samples: ~4 cents).
BANDS = [(1, 36, 512), (37, 48, 256), (49, 60, 128), (61, 72, 64), (73, 96, 32)]


def xm_note_hz(n):
    return hz(n + 11)


def tonal(name, coef, level, bpm, env=None, sustain=None, release=None,
          cutoff_hz=None, bands=BANDS, mix_sub=0.0):
    """One looped single-cycle sample per note band, band-limited for that band."""
    samples, keymap = [], [0] * 96
    for i, (lo, hi, N) in enumerate(bands):
        f_top = xm_note_hz(hi)
        f_mid = xm_note_hz((lo + hi) / 2.0)
        H = max(1, min(N // 2 - 1, int(MAX_PARTIAL_HZ / f_top)))
        amps = []
        for k in range(1, H + 1):
            a = coef(k)
            if cutoff_hz:
                a *= float(lp(k * f_mid, cutoff_hz, 2))
            amps.append(a)
        if mix_sub:
            amps[0] += mix_sub
        cyc = harmonic_cycle(N, amps)
        samples.append(Sample(f"{name}{i}", cyc, C4_HZ * N, 0, N, level, typical_hz=f_mid))
        for n in range(lo, hi + 1):
            if n < 96:
                keymap[n] = i
    return Instrument(name, samples, keymap, env, sustain, release, bpm)


def evolving(N, K, H, amp_fn, phases=None):
    """K cycles whose harmonic amplitudes evolve with t in [0,1], then one looped cycle."""
    total = (K + 1) * N
    t = np.arange(total) / N
    tn = np.clip(t / K, 0.0, 1.0)
    out = np.zeros(total)
    for k in range(1, H + 1):
        a = amp_fn(k, tn)
        ph = 0.0 if phases is None else phases[k - 1]
        out += a * np.sin(2 * np.pi * k * t + ph)
    return out, K * N, N


def bell(name, level, bpm, K=80, tail=1.4):
    samples, keymap = [], [0] * 96
    # (lo, hi, samples/cycle, max partial, cycles of baked decay)
    bands = [(1, 60, 64, 6, K), (61, 72, 32, 6, int(K * 1.2)), (73, 96, 16, 4, int(K * 1.6))]
    for i, (lo, hi, N, H, K) in enumerate(bands):
        H = max(1, min(H, int(MAX_PARTIAL_HZ / xm_note_hz(min(hi, 86)))))
        def amp(k, tn):
            base = {1: (1.0, 1.0), 2: (0.45, 3.2), 3: (0.22, 6.0), 4: (0.28, 11.0),
                    5: (0.08, 14.0), 6: (0.12, 18.0)}[k]
            a0, d = base
            attack = np.minimum(1.0, tn * K / 1.5)
            return a0 * np.exp(-d * tn) * attack
        data, ls, ll = evolving(N, K, H, amp)
        samples.append(Sample(f"{name}{i}", data, C4_HZ * N, ls, ll, level,
                              typical_hz=xm_note_hz((lo + hi) / 2.0 if lo > 1 else 55)))
        for n in range(lo, hi + 1):
            if n < 96:
                keymap[n] = i
    env = [(0.0, 1.0), (0.25, 0.85), (tail, 0.0)]
    return Instrument(name, samples, keymap, env, None, 0.35, bpm)


def pluck_bass(name, level, bpm, bright=18.0, dark=4.0, K=16, N=384, sub=0.6, env=None,
               sustain=None, release=0.15):
    H = min(N // 2 - 1, int(MAX_PARTIAL_HZ / hz(m("A3"))))  # bass notes stay below A3

    def amp(k, tn):
        fc = bright * (dark / bright) ** tn          # cutoff in harmonics, sweeping down
        a = (1.0 / k) / np.sqrt(1.0 + (k / fc) ** 4)
        if k == 1:
            a = a + sub
        return a

    rng = np.random.default_rng(7)
    phases = np.concatenate([[0.0], rng.uniform(0, 2 * np.pi, H - 1)])
    data, ls, ll = evolving(N, K, H, amp, phases)
    s = Sample(name, data, C4_HZ * N, ls, ll, level, typical_hz=hz(m("A1")) * 1.5)
    if env is None:
        env = [(0.0, 1.0), (0.12, 0.75), (0.5, 0.62)]
        sustain = 2
    return Instrument(name, [s], None, env, sustain, release, bpm)


def chord_pad(name, quality, level, bpm, N=64, env=None, sustain=None, release=0.8):
    """Just-intonation triad with +-1 cycle detuned partners, looping seamlessly."""
    root_cycles = 120
    ratios = {"min": [10, 12, 15], "maj": [4, 5, 6]}[quality]
    L = root_cycles * N
    tones = [root_cycles * r // ratios[0] for r in ratios]
    rng = np.random.default_rng(11 if quality == "min" else 13)
    t = np.arange(L) / L
    out = np.zeros(L)
    for ti, c in enumerate(tones):
        tone_gain = [1.0, 0.8, 0.85][ti]
        for dc, g in ((-1, 0.55), (0, 1.0), (1, 0.55)):
            cc = c + dc
            for h in range(1, 11):
                if cc * h / L >= 0.45:
                    break
                a = g * tone_gain * (1.0 / h) / (1.0 + (h / 3.5) ** 2)
                out += a * np.sin(2 * np.pi * cc * h * t + rng.uniform(0, 2 * np.pi))
    s = Sample(name, out, C4_HZ * N, 0, L, level, typical_hz=hz(m("F3")))
    if env is None:
        env = [(0.0, 0.0), (0.35, 1.0), (0.6, 0.9)]
        sustain = 2
    return Instrument(name, [s], None, env, sustain, release, bpm)


# --- drums ----------------------------------------------------------------


def fft_filter(x, rate, gain_fn):
    X = np.fft.rfft(x)
    f = np.fft.rfftfreq(len(x), 1.0 / rate)
    return np.fft.irfft(X * gain_fn(f), len(x))


def fade_tail(x, n):
    x = x.copy()
    n = min(n, len(x))
    x[-n:] *= np.linspace(1, 0, n)
    return x


def kick(level, bpm, R=12000, dur=0.24, end_hz=46.0):
    t = np.arange(int(R * dur)) / R
    f = end_hz + 120 * np.exp(-t / 0.032)   # pitch sweep settles on the song's key
    ph = 2 * np.pi * np.cumsum(f) / R
    body = np.sin(ph) * np.exp(-t / 0.13) * (1 - np.exp(-t / 0.0007))
    rng = np.random.default_rng(1)
    click = rng.uniform(-1, 1, len(t)) * np.exp(-t / 0.0025) * 0.35
    click = fft_filter(click, R, lambda fr: lp(fr, 3500, 2))
    x = np.tanh(1.8 * (body + click)) / np.tanh(1.8)
    x = fade_tail(x, int(0.02 * R))
    return Instrument("kick", [Sample("kick", x, R, level=level)], None, None, None, None, bpm)


def snare(level, bpm, R=16000, dur=0.2):
    t = np.arange(int(R * dur)) / R
    rng = np.random.default_rng(2)
    noise = rng.uniform(-1, 1, len(t))
    noise = fft_filter(noise, R, lambda fr: lp(fr, 7000, 2) * (1 - lp(fr, 1200, 1)))
    noise = noise / np.max(np.abs(noise)) * np.exp(-t / 0.055)
    tone = (np.sin(2 * np.pi * 185 * t) * np.exp(-t / 0.045) * 0.7
            + np.sin(2 * np.pi * 330 * t) * np.exp(-t / 0.025) * 0.3)
    x = np.tanh(1.4 * (0.75 * noise + 0.6 * tone))
    x *= 1 - np.exp(-t / 0.0006)
    x = fade_tail(x, int(0.03 * R))
    return Instrument("snare", [Sample("snare", x, R, level=level)], None, None, None, None, bpm)


def hat(name, level, bpm, dur, decay, R=MIXER_HZ, seed=3):
    t = np.arange(int(R * dur)) / R
    rng = np.random.default_rng(seed)
    noise = rng.uniform(-1, 1, len(t))
    # a little metallic ring from a few inharmonic square partials
    metal = sum(np.sign(np.sin(2 * np.pi * f0 * t)) for f0 in (3150, 4270, 5340, 6110)) / 4.0
    x = fft_filter(0.8 * noise + 0.35 * metal, R,
                   lambda fr: (1 - lp(fr, 5200, 3)) * lp(fr, 8600, 2))
    x = x / np.max(np.abs(x)) * np.exp(-t / decay) * (1 - np.exp(-t / 0.0004))
    x = fade_tail(x, int(0.01 * R))
    return Instrument(name, [Sample(name, x, R, level=level)], None, None, None, None, bpm)


# --------------------------------------------------------------------------
# Theory
# --------------------------------------------------------------------------

PC = {"C": 0, "D": 2, "E": 4, "F": 5, "G": 7, "A": 9, "B": 11}

QUALITIES = {
    "": [0, 4, 7], "m": [0, 3, 7], "7": [0, 4, 7, 10], "m7": [0, 3, 7, 10],
    "maj7": [0, 4, 7, 11], "maj9": [0, 4, 7, 11, 14], "m9": [0, 3, 7, 10, 14],
    "6": [0, 4, 7, 9], "add9": [0, 4, 7, 14], "sus4": [0, 5, 7], "sus2": [0, 2, 7],
    "dim": [0, 3, 6],
}


def m(name):
    """'C#5' -> MIDI note number."""
    pc = PC[name[0]]
    i = 1
    while i < len(name) and name[i] in "#b":
        pc += 1 if name[i] == "#" else -1
        i += 1
    return 12 * (int(name[i:]) + 1) + pc


def parse_chord(sym):
    pc = PC[sym[0]]
    i = 1
    if i < len(sym) and sym[i] in "#b":
        pc += 1 if sym[i] == "#" else -1
        i += 1
    q = sym[i:]
    return pc % 12, QUALITIES[q]


def pad_quality(sym):
    _, iv = parse_chord(sym)
    return "min" if 3 in iv else "maj"


def place(pc, low):
    """Lowest MIDI note >= low with pitch class pc."""
    return low + ((pc - low) % 12)


def chord_tones_from(sym, low, count):
    root, iv = parse_chord(sym)
    pcs = {(root + i) % 12 for i in iv}
    out, n = [], low
    while len(out) < count:
        if n % 12 in pcs:
            out.append(n)
        n += 1
    return out


# --------------------------------------------------------------------------
# Pattern grid
# --------------------------------------------------------------------------

KEY_OFF = 97
FX_VIB, FX_PAN, FX_EXT = 0x4, 0x8, 0xE


class Grid:
    def __init__(self, nch, rows, seed):
        self.nch = nch
        self.rows = rows
        self.cells = [[None] * nch for _ in range(rows)]
        self.rng = np.random.default_rng(seed)

    def _cell(self, ch, row):
        c = self.cells[row][ch]
        if c is None:
            c = [0, 0, 0, 0, 0]
            self.cells[row][ch] = c
        return c

    def vel(self, v, human=0.04):
        v = v * (1.0 + self.rng.normal(0.0, human)) if human else v
        return max(0.0, min(1.0, v))

    def note(self, ch, row, midi, inst, vel=1.0, human=0.04, pan=None, fx=None):
        if row >= self.rows:
            return
        c = self._cell(ch, row)
        c[0] = xm_from_midi(midi)
        c[1] = inst
        c[2] = 0x10 + int(round(self.vel(vel, human) * 64))
        if pan is not None:
            c[3], c[4] = FX_PAN, max(0, min(255, int(round((pan + 1.0) * 127.5))))
        if fx is not None:
            c[3], c[4] = fx

    def off(self, ch, row):
        if row < self.rows:
            c = self._cell(ch, row)
            if c[0] == 0:
                c[0] = KEY_OFF

    def effect(self, ch, row, fx, param, overwrite=False):
        if row >= self.rows:
            return
        c = self._cell(ch, row)
        if c[3] == 0 and c[4] == 0 or overwrite:
            c[3], c[4] = fx, param

    def is_free(self, ch, row):
        return row < self.rows and self.cells[row][ch] is None

    def copy_echo(self, src, dst, delay, scale, pan, wrap=True):
        for r in range(self.rows):
            c = self.cells[r][src]
            if c and 1 <= c[0] <= 96:
                rr = r + delay
                if rr >= self.rows:
                    if not wrap:
                        continue
                    rr -= self.rows
                v = (c[2] - 0x10) / 64.0 * scale
                self.cells[rr][dst] = [c[0], c[1], 0x10 + int(round(v * 64)),
                                       FX_PAN, int(round((pan + 1.0) * 127.5))]


def melody(grid, ch, bar0, bars, inst, vel=0.8, transpose=0, vib=0x42, pan=None,
           vib_delay=4, human=0.05):
    """bars: list of strings 'A4:0:3 C5:3:3 ...' (note:start_row:length_rows), one per bar."""
    events = []
    for bi, line in enumerate(bars):
        for tok in line.split():
            nm, st, ln = tok.split(":")
            events.append(((bar0 + bi) * ROWS_PER_BAR + int(st), m(nm) + transpose, int(ln)))
    starts = {e[0] for e in events}
    for row, note, ln in events:
        accent = 1.0 if (row % 4 == 0) else 0.92
        grid.note(ch, row, note, inst, vel * accent, human, pan=pan)
        for r in range(row + vib_delay, row + ln):
            if r in starts:
                break
            grid.effect(ch, r, FX_VIB, vib)
        end = row + ln
        if end not in starts:
            grid.off(ch, end)


# --------------------------------------------------------------------------
# XM writer
# --------------------------------------------------------------------------


class Song:
    def __init__(self, name, title, bpm, speed=6, nch=5):
        self.name, self.title, self.bpm, self.speed, self.nch = name, title, bpm, speed, nch
        self.instruments = []
        self.patterns = []   # list of row lists
        self.order = []
        self.restart = 0
        self.notes = ""

    def add(self, inst):
        self.instruments.append(inst)
        return len(self.instruments)

    def set_grid(self, grid, rows_per_pattern=64, restart_row=0, tail_patterns=()):
        """Chop a grid into patterns (deduplicated) and build the order list."""
        assert restart_row % rows_per_pattern == 0
        seen = {}
        for start in range(0, grid.rows, rows_per_pattern):
            rows = grid.cells[start:start + rows_per_pattern]
            key = repr(rows)
            if key not in seen:
                seen[key] = len(self.patterns)
                self.patterns.append(rows)
            self.order.append(seen[key])
        self.restart = restart_row // rows_per_pattern
        for rows in tail_patterns:
            self.patterns.append(rows)
            self.order.append(len(self.patterns) - 1)

    # --- timing as agb plays it ---
    def frames_per_row(self):
        fpt = math.floor(150 * 256 / self.bpm) / 256.0   # Num<u32, 8>
        return fpt * self.speed

    def seconds(self, order_slice):
        rows = sum(len(self.patterns[p]) for p in order_slice)
        return rows * self.frames_per_row() / GBA_FPS

    def write(self, path):
        out = bytearray()
        out += b"Extended Module: "
        out += self.title.encode()[:20].ljust(20, b" ")
        out += b"\x1a"
        out += b"nova-stitch genmusic"[:20].ljust(20, b" ")
        out += struct.pack("<H", 0x0104)
        out += struct.pack("<IHHHHHHHH", 276, len(self.order), self.restart, self.nch,
                           len(self.patterns), len(self.instruments), 1, self.speed, self.bpm)
        out += bytes(self.order).ljust(256, b"\x00")

        for rows in self.patterns:
            data = bytearray()
            for row in rows:
                for c in row:
                    if c is None or not any(c):
                        data.append(0x80)
                        continue
                    mask = 0x80
                    fields = bytearray()
                    for bit, v in enumerate(c):
                        if v:
                            mask |= 1 << bit
                            fields.append(v)
                    data.append(mask)
                    data += fields
            out += struct.pack("<IBHH", 9, 0, len(rows), len(data))
            out += data

        for inst in self.instruments:
            pts = inst.env_points()
            vol_env = bytearray()
            for x, y in pts:
                vol_env += struct.pack("<HH", x, y)
            vol_env = vol_env.ljust(48, b"\x00")
            vflags = (1 if pts else 0) | (2 if (pts and inst.sustain is not None) else 0)
            hdr = bytearray()
            hdr += inst.name.encode()[:22].ljust(22, b"\x00")
            hdr += b"\x00"
            hdr += struct.pack("<H", len(inst.samples))
            hdr += struct.pack("<I", 40)
            hdr += bytes(inst.keymap)
            hdr += vol_env
            hdr += bytes(48)
            hdr += bytes([len(pts), 0, inst.sustain or 0, 0, 0, 0, 0, 0, vflags, 0, 0, 0, 0, 0])
            hdr += struct.pack("<H", inst.fadeout)
            hdr += bytes(22)
            out += struct.pack("<I", 4 + len(hdr))
            assert 4 + len(hdr) == 263
            out += hdr
            for s in inst.samples:
                looptype = 1 if s.loop_len > 0 else 0
                out += struct.pack("<IIIBbBBbB", len(s.pcm), s.loop_start, s.loop_len, 64,
                                   s.ft, looptype, 128, s.rel, 0)
                out += s.name.encode()[:22].ljust(22, b"\x00")
            for s in inst.samples:
                pcm = s.pcm.astype(np.int16)
                delta = np.diff(np.concatenate([[0], pcm])) & 0xFF
                out += delta.astype(np.uint8).tobytes()

        with open(path, "wb") as f:
            f.write(out)
        return len(out)


# --------------------------------------------------------------------------
# Shared part writers
# --------------------------------------------------------------------------


def bar_chords(prog):
    """Expand 'A|B' half-bar splits -> list of (bar, start_row, length_rows, chord)."""
    out = []
    for b, sym in enumerate(prog):
        parts = sym.split("|")
        ln = ROWS_PER_BAR // len(parts)
        for i, p in enumerate(parts):
            out.append((b, i * ln, ln, p))
    return out


def pad_part(g, ch, bar0, prog, insts, low, vel=0.7, gate=None, pan=None):
    """Sustained chord pads (insts = {'maj': n, 'min': n}); gate: rows pattern for gated pads."""
    for b, st, ln, sym in bar_chords(prog):
        root, _ = parse_chord(sym)
        note = place(root, low)
        r0 = (bar0 + b) * ROWS_PER_BAR + st
        inst = insts[pad_quality(sym)]
        if gate is None:
            g.note(ch, r0, note, inst, vel, 0.02, pan=pan)
        else:
            for gr, gv, cut in gate:
                if gr < ln:
                    g.note(ch, r0 + gr, note, inst, vel * gv, 0.03, fx=(FX_EXT, 0xC0 | cut))


def arp_part(g, ch, bar0, prog, inst, low, idx, step=1, vel=0.6, pans=(-0.35, 0.35),
             count=6, accent_every=4, human=0.06, skip=()):
    for b, st, ln, sym in bar_chords(prog):
        tones = chord_tones_from(sym, low, count)
        r0 = (bar0 + b) * ROWS_PER_BAR + st
        for j, r in enumerate(range(0, ln, step)):
            if (st + r) in skip:
                continue
            k = idx[((st // step) + j) % len(idx)]
            acc = 1.0 if (st + r) % accent_every == 0 else 0.8
            g.note(ch, r0 + r, tones[k % len(tones)] + 12 * (k // len(tones)), inst,
                   vel * acc, human, pan=pans[j % len(pans)])


def bass_part(g, ch, bar0, prog, inst, low, rhythm, vel=0.85, human=0.05, offs=()):
    """rhythm: list of (row, interval_semitones, vel_scale)."""
    for b, st, ln, sym in bar_chords(prog):
        root, _ = parse_chord(sym)
        base = place(root, low)
        r0 = (bar0 + b) * ROWS_PER_BAR
        for row, iv, vs in rhythm:
            if st <= row < st + ln:
                g.note(ch, r0 + row, base + iv, inst, vel * vs, human)
        for row in offs:
            if st <= row < st + ln:
                g.off(ch, r0 + row)


def drums(g, ch_k, ch_s, bar0, bars, I, kick_rows=(0, 4, 8, 12), snare_rows=(4, 12),
          hat_rows=(2, 6, 10, 14), hat16=False, open_rows=(), fill=False, swing=0,
          kick_vel=0.95, snare_vel=0.85, hat_vel=0.55, skip_kick_first=False):
    for b in range(bars):
        r0 = (bar0 + b) * ROWS_PER_BAR
        last = (b == bars - 1)
        for r in kick_rows:
            if skip_kick_first and b == 0 and r == 0:
                continue
            g.note(ch_k, r0 + r, m("C4"), I["kick"], kick_vel * (1.0 if r % 8 == 0 else 0.92), 0.03)
        if fill and last:
            for i, r in enumerate(range(8, 16)):
                g.note(ch_s, r0 + r, m("C4"), I["snare"], snare_vel * (0.45 + 0.07 * i), 0.04)
            for r, nn in ((12, "G4"), (14, "D4")):
                g.note(ch_k, r0 + r, m(nn), I["kick"], 0.8, 0.03)
            continue
        for r in snare_rows:
            g.note(ch_s, r0 + r, m("C4"), I["snare"], snare_vel, 0.04)
        hrows = range(16) if hat16 else hat_rows
        for r in hrows:
            if r in snare_rows:
                continue
            if r in open_rows:
                g.note(ch_s, r0 + r, m("C4"), I["hat_o"], hat_vel * 0.9, 0.06)
                continue
            v = hat_vel * (1.0 if r % 4 == 2 else 0.62)
            fx = (FX_EXT, 0xD0 | swing) if (swing and r % 2 == 1) else None
            g.note(ch_s, r0 + r, m("C4"), I["hat_c"], v, 0.08, fx=fx)


# --------------------------------------------------------------------------
# Songs
# --------------------------------------------------------------------------


def song_title():
    bpm = 100
    s = Song("title", "Nova Stitch - Title", bpm)
    BELL = s.add(bell("bell", 0.62, bpm))
    PADMAJ = s.add(chord_pad("pad_maj", "maj", 0.52, bpm))
    PADMIN = s.add(chord_pad("pad_min", "min", 0.52, bpm))
    SUB = s.add(tonal("sub", tri_coef, 0.8, bpm, mix_sub=0.25,
                      env=[(0, 0), (0.06, 1.0), (0.4, 0.85)], sustain=2, release=0.5))
    LEAD = s.add(tonal("lead_soft", lambda k: saw_coef(k) * (1.0 if k % 2 else 0.45), 0.5, bpm,
                       cutoff_hz=1900, env=[(0, 0), (0.07, 1.0), (0.5, 0.8)], sustain=2,
                       release=0.45))
    pads = {"maj": PADMAJ, "min": PADMIN}
    ARP, ECHO, PAD, BASS, LD = range(5)

    progA = ["Dmaj7", "Bm7", "Gmaj7", "Aadd9", "F#m7", "Gmaj7", "Em9", "Asus4|A"]
    progB = ["Gmaj7", "A6", "F#m7", "Bm7", "Em7", "F#m7", "Gmaj7", "Asus4|A"]
    sections = [progA, progA, progB, progA]
    g = Grid(5, 32 * ROWS_PER_BAR, seed=101)

    arp_up = [0, 2, 4, 5, 3, 4, 2, 1]
    arp_alt = [0, 2, 1, 3, 2, 4, 3, 5]
    arp_down = [5, 4, 2, 3, 1, 2, 0, 2]
    for si, prog in enumerate(sections):
        bar0 = si * 8
        for bi in range(8):
            idx = [arp_up, arp_alt, arp_down, arp_up][si] if bi % 2 == 0 else arp_alt
            low = m("F#4") if si != 3 else m("A4")
            arp_part(g, ARP, bar0 + bi, [prog[bi]], BELL, low, idx, step=2, vel=0.78,
                     pans=(-0.3, -0.15), count=6, accent_every=8)
        pad_part(g, PAD, bar0, prog, pads, m("D3"), vel=0.62)
        rhythm = [(0, 0, 1.0)] if si == 0 else [(0, 0, 1.0), (10, 0, 0.8), (14, 12, 0.6)]
        bass_part(g, BASS, bar0, prog, SUB, m("D2"), rhythm, vel=0.9)

    melA = ["A4:0:4 F#5:4:8 E5:12:4", "D5:0:6 C#5:6:2 B4:8:4 A4:12:4",
            "B4:0:4 D5:4:4 F#5:8:6 G5:14:2", "E5:0:12",
            "A5:0:6 F#5:6:2 E5:8:4 C#5:12:4", "D5:0:4 B4:4:4 D5:8:4 G5:12:4",
            "F#5:0:8 E5:8:4 D5:12:4", "E5:0:6 D5:6:2 C#5:8:6"]
    melB = ["B5:0:14", "C#6:0:8 E5:8:6", "A5:0:14", "F#5:0:8 D6:8:6",
            "G5:0:14", "A5:0:8 C#6:8:6", "B5:0:8 A5:8:4 F#5:12:4", "E5:0:14"]
    melA2 = list(melA)
    melA2[3] = "E5:0:6 F#5:6:2 A5:8:6"
    melA2[7] = "E5:0:6 F#5:6:2 E5:8:2 D5:10:2 C#5:12:4"
    melody(g, LD, 8, melA, LEAD, vel=0.82, vib=0x41)
    melody(g, LD, 16, melB, LEAD, vel=0.72, vib=0x41, vib_delay=6)
    melody(g, LD, 24, melA2, LEAD, vel=0.82, vib=0x41)
    g.copy_echo(ARP, ECHO, 3, 0.42, 0.45, wrap=True)
    s.set_grid(g)
    s.notes = "loops to the start (seamless, ends on A -> D)"
    return s


def standard_drum_kit(s, bpm, kick_hz):
    return {
        "kick": s.add(kick(0.85, bpm, end_hz=kick_hz)),
        "snare": s.add(snare(0.78, bpm)),
        "hat_c": s.add(hat("hat_c", 0.42, bpm, 0.05, 0.014)),
        "hat_o": s.add(hat("hat_o", 0.36, bpm, 0.16, 0.06, seed=4)),
    }


def song_sector_a():
    bpm = 130
    s = Song("sector_a", "Nova Stitch - Sector A", bpm)
    I = standard_drum_kit(s, bpm, hz(m("A1")))
    BASS = s.add(pluck_bass("bass_pluck", 0.78, bpm))
    ARP = s.add(tonal("arp_pulse", pulse_coef(0.125), 0.42, bpm, cutoff_hz=4500,
                      env=[(0, 1.0), (0.09, 0.55), (0.3, 0.35)], sustain=None))
    LEAD = s.add(tonal("lead_pulse", pulse_coef(0.25), 0.5, bpm, cutoff_hz=3200,
                       env=[(0, 0.7), (0.03, 1.0), (0.4, 0.82)], sustain=2, release=0.25))
    pads = {"maj": s.add(chord_pad("pad_maj", "maj", 0.5, bpm)),
            "min": s.add(chord_pad("pad_min", "min", 0.5, bpm))}
    K, S, B, A, L = range(5)

    P1 = ["Am", "F", "C", "G"] * 2
    P2 = ["Dm", "Am", "F", "E"] * 2
    BR = ["F", "G", "Em7", "Am", "F", "G", "Dm", "E"]
    intro = ["Am", "Am", "F", "G"]
    bars = 4 + 8 * 5
    g = Grid(5, bars * ROWS_PER_BAR, seed=202)

    pump = [(0, 0, 1.0), (2, 0, 0.75), (4, 12, 0.85), (6, 0, 0.75),
            (8, 0, 0.95), (10, 0, 0.75), (12, 12, 0.85), (14, 7, 0.75)]
    gallop = [(0, 0, 1.0), (2, 0, 0.7), (3, 0, 0.65), (4, 12, 0.85), (6, 0, 0.7), (7, 0, 0.65),
              (8, 0, 0.95), (10, 0, 0.7), (11, 0, 0.65), (12, 12, 0.85), (14, 10, 0.7),
              (15, 7, 0.65)]
    arp3 = [0, 1, 2]
    arp4 = [0, 2, 1, 3, 2, 1]

    # intro: kick + hats + bass, arps from bar 3
    drums(g, K, S, 0, 4, I, snare_rows=(), hat_rows=(2, 6, 10, 14), swing=1)
    bass_part(g, B, 0, intro, BASS, m("A1"), pump, vel=0.85)
    arp_part(g, A, 2, intro[2:], ARP, m("A4"), arp3, vel=0.45)

    sec = [("A1", P1), ("B1", P1), ("C", P2), ("D", BR), ("B2", P1)]
    for si, (name, prog) in enumerate(sec):
        bar0 = 4 + si * 8
        if name == "D":
            drums(g, K, S, bar0, 4, I, kick_rows=(0, 10), snare_rows=(8,), hat_rows=(4, 12), hat_vel=0.4)
            drums(g, K, S, bar0 + 4, 4, I, kick_rows=(0, 4, 8, 12), snare_rows=(4, 12),
                  hat16=True, fill=True, swing=1)
            bass_part(g, B, bar0, prog, BASS, m("A1"),
                      [(0, 0, 1.0), (6, 0, 0.7), (8, 12, 0.8), (12, 0, 0.7)])
            arp_part(g, A, bar0, prog, ARP, m("E4"), arp4, vel=0.5)
            gate = [(0, 1.0, 3), (3, 0.7, 2), (6, 0.85, 3), (10, 0.7, 2), (12, 0.85, 3)]
            pad_part(g, L, bar0, prog, pads, m("C4"), vel=0.6, gate=gate)
            continue
        drums(g, K, S, bar0, 8, I, hat16=(name in ("C", "B2")), open_rows=(14,) if name != "A1" else (),
              fill=True, swing=1)
        bass_part(g, B, bar0, prog, BASS, m("A1"), gallop if name == "C" else pump, vel=0.85)
        arp_part(g, A, bar0, prog, ARP, m("A4") if name != "C" else m("D4"),
                 arp4 if name == "C" else arp3, vel=0.5)
        if name == "A1":
            pad_part(g, L, bar0, prog, pads, m("C4"), vel=0.62)

    melB1 = ["A4:0:3 C5:3:3 E5:6:4 D5:10:2 C5:12:4", "A4:0:3 C5:3:3 F5:6:6 E5:12:4",
             "G4:0:3 C5:3:3 E5:6:4 G5:10:6", "F5:0:4 E5:4:4 D5:8:8",
             "A4:0:3 C5:3:3 E5:6:4 A5:10:6", "G5:0:4 F5:4:4 E5:8:4 C5:12:4",
             "E5:0:6 D5:6:2 C5:8:4 E5:12:4", "D5:0:12 B4:12:4"]
    melC = ["F5:0:6 E5:6:2 D5:8:4 A5:12:4", "E5:0:8 C5:8:4 A4:12:4",
            "C5:0:4 F5:4:4 A5:8:4 G5:12:4", "G#5:0:6 F5:6:2 E5:8:8",
            "D6:0:6 C6:6:2 A5:8:4 F5:12:4", "E5:0:6 A5:6:2 C6:8:8",
            "A5:0:4 G5:4:4 F5:8:4 E5:12:4", "G#5:0:4 B5:4:4 D6:8:4 B5:12:4"]
    melB2 = list(melB1)
    melB2[4] = "A5:0:3 C6:3:3 E6:6:4 D6:10:2 C6:12:4"
    melB2[5] = "B5:0:4 A5:4:4 G5:8:4 E5:12:4"
    melB2[7] = "D5:0:6 E5:6:2 G5:8:4 B5:12:4"
    melody(g, L, 12, melB1, LEAD, vel=0.82)
    melody(g, L, 20, melC, LEAD, vel=0.82)
    melody(g, L, 36, melB2, LEAD, vel=0.82)
    s.set_grid(g, restart_row=4 * ROWS_PER_BAR)
    s.notes = "4-bar intro plays once, then loops from bar 5"
    return s


def song_sector_b():
    bpm = 150
    s = Song("sector_b", "Nova Stitch - Sector B", bpm)
    I = standard_drum_kit(s, bpm, hz(m("G1")))
    BASS = s.add(pluck_bass("bass_pluck", 0.8, bpm, bright=24, dark=6))
    ARP = s.add(tonal("arp_pulse", pulse_coef(0.25), 0.4, bpm, cutoff_hz=4200,
                      env=[(0, 1.0), (0.08, 0.5), (0.25, 0.3)]))
    LEAD = s.add(tonal("lead_saw", saw_coef, 0.48, bpm, cutoff_hz=2600,
                       env=[(0, 0.6), (0.02, 1.0), (0.35, 0.85)], sustain=2, release=0.22))
    pads = {"maj": s.add(chord_pad("pad_maj", "maj", 0.5, bpm)),
            "min": s.add(chord_pad("pad_min", "min", 0.5, bpm))}
    K, S, B, A, L = range(5)

    Q1 = ["Em", "C", "Am", "B"]
    Q2 = ["Em", "F", "Em", "B7"]
    Q3 = ["Am", "Em", "C", "B"] * 2
    Q4 = ["C", "D", "Bm", "Em", "C", "D", "F", "B7"]
    bars = 4 + 8 * 5
    g = Grid(5, bars * ROWS_PER_BAR, seed=303)
    roll = [(0, 0, 1.0), (2, 12, 0.8), (3, 0, 0.7), (4, 0, 0.85), (6, 12, 0.8), (7, 0, 0.7),
            (8, 0, 0.95), (10, 12, 0.8), (11, 0, 0.7), (12, 0, 0.85), (14, 12, 0.8), (15, 7, 0.6)]
    off8 = [(2, 0, 0.9), (6, 0, 0.85), (10, 0, 0.9), (14, 12, 0.85), (0, 0, 0.7)]
    a16 = [0, 1, 2, 3, 2, 1, 0, 2]
    a3 = [0, 2, 1]

    drums(g, K, S, 0, 4, I, snare_rows=(), hat16=True, hat_vel=0.45, fill=True)
    bass_part(g, B, 0, Q2, BASS, m("E1"), off8, vel=0.85)
    pad_part(g, L, 0, Q2, pads, m("B3"), vel=0.5)

    sec = [("A", Q1 + Q1), ("B", Q1 + Q2), ("C", Q3), ("D", Q4), ("B2", Q1 + Q2)]
    for si, (name, prog) in enumerate(sec):
        bar0 = 4 + si * 8
        if name == "D":
            drums(g, K, S, bar0, 4, I, kick_rows=(0, 6, 10), snare_rows=(8,), hat_rows=(2, 6, 10, 14))
            drums(g, K, S, bar0 + 4, 4, I, kick_rows=(0, 4, 8, 12), snare_rows=(4, 12), hat16=True,
                  fill=True)
            bass_part(g, B, bar0, prog, BASS, m("E1"), off8, vel=0.85)
            arp_part(g, A, bar0, prog, ARP, m("B3"), a3, vel=0.45)
            gate = [(r, 1.0 if r % 4 == 0 else 0.7, 2) for r in range(0, 16, 2)]
            pad_part(g, L, bar0, prog, pads, m("B3"), vel=0.55, gate=gate)
            continue
        drums(g, K, S, bar0, 8, I, kick_rows=(0, 4, 8, 12, 14) if name != "A" else (0, 4, 8, 12),
              hat16=True, open_rows=(6, 14), fill=True, hat_vel=0.5)
        bass_part(g, B, bar0, prog, BASS, m("E1"), roll, vel=0.85)
        arp_part(g, A, bar0, prog, ARP, m("E4") if name != "C" else m("A4"),
                 a16 if name != "A" else a3, vel=0.5)
        if name == "A":
            pad_part(g, L, bar0, prog, pads, m("B3"), vel=0.6)

    melB = ["B4:0:4 E5:4:4 G5:8:6 F#5:14:2", "E5:0:4 C5:4:4 G5:8:8",
            "A5:0:6 G5:6:2 E5:8:4 C5:12:4", "D#5:0:8 F#5:8:4 B5:12:4",
            "G5:0:4 B5:4:4 E6:8:8", "F5:0:4 A5:4:4 C6:8:6 B5:14:2",
            "B5:0:6 G5:6:2 E5:8:8", "F#5:0:4 A5:4:4 D#5:8:4 B4:12:4"]
    melC = ["C6:0:6 B5:6:2 A5:8:4 E5:12:4", "G5:0:6 F#5:6:2 E5:8:8",
            "E5:0:4 G5:4:4 C6:8:4 E6:12:4", "D#6:0:8 B5:8:8",
            "A5:0:3 C6:3:3 E6:6:4 D6:10:2 C6:12:4", "B5:0:6 G5:6:2 E5:8:4 G5:12:4",
            "C6:0:4 B5:4:4 A5:8:4 G5:12:4", "F#5:0:8 D#5:8:8"]
    melB2 = list(melB)
    melB2[0] = "E5:0:4 G5:4:4 B5:8:6 A5:14:2"
    melB2[3] = "D#5:0:4 F#5:4:4 A5:8:4 B5:12:4"
    melB2[7] = "F#5:0:4 B5:4:4 A5:8:4 F#5:12:2 D#5:14:2"
    melody(g, L, 12, melB, LEAD, vel=0.8, vib=0x52)
    melody(g, L, 20, melC, LEAD, vel=0.8, vib=0x52)
    melody(g, L, 36, melB2, LEAD, vel=0.8, vib=0x52)
    s.set_grid(g, restart_row=4 * ROWS_PER_BAR)
    s.notes = "4-bar intro plays once, then loops from bar 5"
    return s


def song_boss():
    bpm = 160
    s = Song("boss", "Nova Stitch - Boss", bpm)
    I = standard_drum_kit(s, bpm, hz(m("G1")))
    BASS = s.add(pluck_bass("bass_growl", 0.82, bpm, bright=34, dark=12, K=12, sub=0.45,
                            env=[(0, 1.0), (0.08, 0.7), (0.3, 0.6)], sustain=2, release=0.14))
    STAB_PADS = {"maj": s.add(chord_pad("stab_maj", "maj", 0.5, bpm,
                                        env=[(0, 1.0), (0.1, 0.7), (0.4, 0.6)], sustain=2,
                                        release=0.2)),
                 "min": s.add(chord_pad("stab_min", "min", 0.5, bpm,
                                        env=[(0, 1.0), (0.1, 0.7), (0.4, 0.6)], sustain=2,
                                        release=0.2))}
    LEAD = s.add(tonal("lead_sq", lambda k: square_coef(k) * 0.8 + saw_coef(k) * 0.2, 0.46, bpm,
                       cutoff_hz=3000, env=[(0, 0.8), (0.02, 1.0), (0.3, 0.85)], sustain=2,
                       release=0.18))
    K, S, B, A, L = range(5)

    P_A = ["Cm", "Cm", "Ab", "Bb", "Cm", "Db", "Bb", "G"]
    P_C = ["Ab", "Bb", "Cm", "Cm", "Ab", "Bb", "G", "G7"]
    intro = ["Cm", "Cm", "Cm", "G"]
    bars = 4 + 8 * 3
    g = Grid(5, bars * ROWS_PER_BAR, seed=404)
    sync = [(0, 0, 1.0), (3, 0, 0.8), (6, 12, 0.9), (8, 0, 0.85), (10, 10, 0.8), (11, 12, 0.75),
            (14, 0, 0.8)]
    sync_offs = [2, 5, 13]
    stab_gate = [(0, 1.0, 2), (3, 0.8, 2), (6, 0.9, 2), (10, 0.8, 2), (12, 0.7, 1), (14, 0.8, 2)]

    # intro: alarm lead + bass + driving kick
    drums(g, K, S, 0, 4, I, kick_rows=(0, 6, 10), snare_rows=(), hat_rows=(2, 6, 10, 14), fill=True)
    bass_part(g, B, 0, intro, BASS, m("C2"), sync, vel=0.85, offs=sync_offs)
    alarm = ["G5:0:2 Ab5:2:2 G5:4:2 Ab5:6:2 G5:8:2 Ab5:10:2 G5:12:2 Ab5:14:2"] * 3 + \
            ["B5:0:4 D6:4:4 F6:8:4 G6:12:4"]
    melody(g, L, 0, alarm, LEAD, vel=0.62, vib_delay=99)

    for si, (name, prog) in enumerate([("A", P_A), ("B", P_A), ("C", P_C)]):
        bar0 = 4 + si * 8
        if name == "C":
            drums(g, K, S, bar0, 8, I, kick_rows=(0, 3, 6, 8, 10, 14), snare_rows=(4, 12),
                  hat16=True, open_rows=(10,), fill=True)
        else:
            drums(g, K, S, bar0, 8, I, kick_rows=(0, 6, 10) if name == "A" else (0, 3, 6, 10, 12),
                  snare_rows=(4, 12), hat16=(name == "B"), open_rows=(14,), fill=True)
        bass_part(g, B, bar0, prog, BASS, m("C2"), sync, vel=0.85, offs=sync_offs)
        pad_part(g, A, bar0, prog, STAB_PADS, m("C4"), vel=0.6, gate=stab_gate)

    melA = ["C5:0:2 C5:3:2 Eb5:6:2 G5:8:4 F5:12:2 Eb5:14:2", "D5:0:6 Eb5:6:2 C5:8:8",
            "Ab5:0:4 G5:4:4 Eb5:8:4 C5:12:4", "D5:0:4 F5:4:4 Bb5:8:8",
            "C6:0:3 Bb5:3:3 G5:6:4 Eb5:10:6", "F5:0:3 Ab5:3:3 Db6:6:4 C6:10:6",
            "Bb5:0:4 Ab5:4:4 F5:8:4 D5:12:4", "B4:0:4 D5:4:4 F5:8:4 G5:12:4"]
    melB = [x for x in melA]
    melB[0] = "C6:0:2 C6:3:2 Eb6:6:2 G5:8:4 F5:12:2 Eb5:14:2"
    melB[4] = "Eb6:0:3 D6:3:3 C6:6:4 G5:10:6"
    melB[7] = "G5:0:2 Ab5:2:2 G5:4:2 F5:6:2 D5:8:4 B4:12:4"
    melC = ["C5:0:8 Eb5:8:8", "D5:0:8 F5:8:8", "G5:0:6 F5:6:2 Eb5:8:8", "C5:0:16",
            "Ab5:0:8 C6:8:8", "Bb5:0:8 D6:8:8", "B5:0:16", "G5:0:4 B5:4:4 D6:8:4 F6:12:4"]
    melody(g, L, 4, melA, LEAD, vel=0.78, vib=0x52)
    melody(g, L, 12, melB, LEAD, vel=0.78, vib=0x52)
    melody(g, L, 20, melC, LEAD, vel=0.72, vib=0x53, vib_delay=3)
    s.set_grid(g, restart_row=4 * ROWS_PER_BAR)
    s.notes = "4-bar alarm intro plays once, then loops from bar 5"
    return s


def song_results():
    bpm = 84
    s = Song("results", "Nova Stitch - Results", bpm)
    BELL = s.add(bell("bell", 0.6, bpm))
    PADMAJ = s.add(chord_pad("pad_maj", "maj", 0.5, bpm))
    PADMIN = s.add(chord_pad("pad_min", "min", 0.5, bpm))
    SUB = s.add(tonal("sub", tri_coef, 0.8, bpm, mix_sub=0.25,
                      env=[(0, 0), (0.06, 1.0), (0.5, 0.8)], sustain=2, release=0.6))
    LEAD = s.add(tonal("lead_soft", lambda k: saw_coef(k) * (1.0 if k % 2 else 0.4), 0.48, bpm,
                       cutoff_hz=1700, env=[(0, 0), (0.1, 1.0), (0.6, 0.8)], sustain=2,
                       release=0.6))
    pads = {"maj": PADMAJ, "min": PADMIN}
    ARP, ECHO, PAD, BASS, LD = range(5)
    prog = ["Bbmaj7", "C", "Am7", "Dm7", "Gm7", "C", "Fmaj7", "Csus4|C"]
    g = Grid(5, 8 * ROWS_PER_BAR, seed=505)
    for bi in range(8):
        arp_part(g, ARP, bi, [prog[bi]], BELL, m("F4"), [0, 2, 4, 3, 5, 4, 2, 1], step=2,
                 vel=0.72, pans=(-0.3, -0.2), count=6, accent_every=8)
    pad_part(g, PAD, 0, prog, pads, m("C3"), vel=0.6)
    bass_part(g, BASS, 0, prog, SUB, m("C2"), [(0, 0, 1.0), (12, 7, 0.6)], vel=0.88)
    mel = ["D5:0:6 C5:6:2 A4:8:7", "G4:0:4 C5:4:4 E5:8:7", "E5:0:6 D5:6:2 C5:8:4 A4:12:4",
           "F5:0:11 E5:12:4", "D5:0:6 F5:6:2 G5:8:7", "E5:0:6 D5:6:2 C5:8:7",
           "A4:0:6 C5:6:2 E5:8:7", "F5:0:8 E5:8:6"]
    melody(g, LD, 0, mel, LEAD, vel=0.8, vib=0x41, vib_delay=5)
    g.copy_echo(ARP, ECHO, 3, 0.42, 0.45, wrap=True)
    s.set_grid(g)
    s.notes = "loops to the start (Csus4 -> C resolves back to Bbmaj7)"
    return s


def song_jingle():
    bpm = 150
    s = Song("jingle_clear", "Nova Stitch - Clear", bpm, speed=3)
    BELL = s.add(bell("bell", 0.62, bpm, K=64, tail=1.9))
    PLUCK = s.add(tonal("pluck", pulse_coef(0.25), 0.45, bpm, cutoff_hz=4000,
                        env=[(0, 1.0), (0.12, 0.65), (1.8, 0.0)], release=0.4))
    SUB = s.add(tonal("sub", tri_coef, 0.8, bpm, mix_sub=0.25,
                      env=[(0, 1.0), (0.4, 0.8), (1.9, 0.0)], release=0.5))
    I = {"kick": s.add(kick(0.9, bpm, end_hz=hz(m("D2")))),
         "crash": s.add(hat("crash", 0.4, bpm, 0.2, 0.08, seed=9))}
    C0, C1, C2, BS, DR = range(5)
    rows = 56
    g = Grid(5, rows, seed=606)
    # rows are 32nd notes at 150 BPM (speed 3): 0.05 s each
    run = [("A4", 0), ("D5", 2), ("F#5", 4), ("A5", 6), ("D6", 8)]
    for i, (nn, r) in enumerate(run):
        g.note(C0, r, m(nn), BELL, 0.7 + 0.05 * i, 0.02, pan=-0.2)
        g.note(C1, r + 1, m(nn) + 12 if i < 3 else m(nn), PLUCK, 0.45, 0.02, pan=0.35)
    # final chord D(add9) at row 12, held then released
    g.note(C0, 12, m("F#6"), BELL, 0.9, 0, pan=-0.25)
    g.note(C1, 12, m("A5"), PLUCK, 0.7, 0, pan=0.3)
    g.note(C2, 12, m("E5"), BELL, 0.62, 0, pan=0.1)
    g.note(C2, 18, m("D5"), BELL, 0.55, 0, pan=0.1)
    g.note(BS, 12, m("D3"), SUB, 0.95, 0)
    g.note(DR, 0, m("C4"), I["kick"], 0.8, 0)
    g.note(DR, 12, m("C4"), I["crash"], 0.85, 0)
    # sparkle: a soft high answer while the chord rings
    g.note(DR, 22, m("A6"), BELL, 0.45, 0, pan=0.4)
    g.note(DR, 28, m("D7"), BELL, 0.35, 0, pan=-0.4)
    for ch in (C0, C1, C2, BS):
        g.off(ch, 44)
    silent = [[None] * 5 for _ in range(16)]
    s.set_grid(g, rows_per_pattern=rows, tail_patterns=[silent])
    s.restart = len(s.order) - 1   # loop the silent pattern forever
    s.notes = "plays once (~2.8 s); then loops a silent pattern"
    return s


SONGS = [song_title, song_sector_a, song_sector_b, song_boss, song_results, song_jingle]


def main():
    global MIXER_HZ
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("--mixer-hz", type=int, default=18157,
                    help="agb mixer frequency the game uses (default 18157)")
    ap.add_argument("--out", default=OUT_DIR)
    args = ap.parse_args()
    MIXER_HZ = args.mixer_hz
    os.makedirs(args.out, exist_ok=True)

    total = 0
    print(f"{'file':18} {'bytes':>7} {'bpm':>4} {'ch':>3} {'length':>7} {'loop':>7}  notes")
    for fn in SONGS:
        s = fn()
        path = os.path.join(args.out, s.name + ".xm")
        size = s.write(path)
        total += size
        full = s.seconds(s.order)
        loop = s.seconds(s.order[s.restart:])
        print(f"{s.name + '.xm':18} {size:7d} {s.bpm:4d} {s.nch:3d} {full:6.1f}s {loop:6.1f}s  {s.notes}")
    print(f"total {total} bytes")


if __name__ == "__main__":
    main()
