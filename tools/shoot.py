#!/usr/bin/env python3
"""Run the ROM with a harness script; tile every screenshot into one grid PNG.
Usage: tools/shoot.py SCRIPT OUT_GRID [--save FILE] [--audio WAV]
Screenshots: lines 'shot NAME' in the script are written to shots/NAME.png"""
import os, subprocess, sys
from PIL import Image
root = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
script, out = sys.argv[1], sys.argv[2]
extra = sys.argv[3:]
lines = open(script).read().splitlines()
shots = []
fixed = []
for l in lines:
    p = l.split()
    if p and p[0] == 'shot':
        path = os.path.join(root, 'shots', p[1] + '.png')
        shots.append(path)
        fixed.append('shot ' + path)
    else:
        fixed.append(l)
tmp = out + '.script'
open(tmp, 'w').write('\n'.join(fixed))
rom = os.path.join(root, 'game/target/thumbv4t-none-eabi/release/nova_stitch')
r = subprocess.run([os.path.join(root, 'harness/target/release/gbarun'), rom, '--script', tmp] + extra, capture_output=True, text=True, timeout=600)
print('\n'.join((r.stdout + r.stderr).splitlines()[-25:]))
ims = [Image.open(s) for s in shots if os.path.exists(s)]
if ims:
    cols = 3 if len(ims) > 4 else 2
    W = 240 * cols; H = 160 * ((len(ims) + cols - 1) // cols)
    g = Image.new('RGB', (W, H), (40, 0, 40))
    for i, im in enumerate(ims):
        g.paste(im, ((i % cols) * 240, (i // cols) * 160))
    scale = 2 if cols == 2 else 1.5
    g = g.resize((int(W * scale), int(H * scale)), Image.NEAREST)
    g.save(out)
