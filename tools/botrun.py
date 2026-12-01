#!/usr/bin/env python3
"""Run N autoplay games (bot feature build) with different seeds; summarize.
Usage: tools/botrun.py N [difficulty 0-2] [needle 0-3]"""
import os, re, subprocess, sys, tempfile
root = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
n = int(sys.argv[1]); diff = int(sys.argv[2]) if len(sys.argv) > 2 else 1
needle = int(sys.argv[3]) if len(sys.argv) > 3 else 0
endless = len(sys.argv) > 4 and sys.argv[4] == 'endless'
rom = os.path.join(root, 'game/target/thumbv4t-none-eabi/release/nova_stitch')
res = []
for i in range(n):
    sav = tempfile.mktemp(suffix='.sav')
    # unlock check: fresh save -> howto shown first
    lines = ['wait 30', 'press START', 'wait %d' % (120 + i * 7), 'press START', 'wait 30', 'press A', 'wait 40', 'press START', 'wait 40',
             'hold SELECT', 'press L', 'release', 'wait 10']
    if endless:
        # back to the menu (endless now unlocked), pick ENDLESS
        lines += ['press B', 'wait 60', 'press DOWN', 'press A', 'wait 60']
    for _ in range(needle):  # here: cell index
        lines += ['press RIGHT', 'wait 4']
    # choose the cell (A), then difficulty (LEFT/RIGHT from Standard), then start (A)
    lines += ['press A', 'wait 6']
    if needle == 8:  # custom cell: confirm name, then style
        lines += ['press A', 'wait 6', 'press A', 'wait 6']
    for _ in range(diff - 1 if diff >= 1 else 0):
        lines += ['press RIGHT', 'wait 4']
    if diff == 0:
        lines += ['press LEFT', 'wait 4']
    lines += ['press A']
    if 'god' in sys.argv:
        lines += ['wait 200', 'hold SELECT', 'press R', 'release']
    lines += ['wait 90000']
    scr = tempfile.mktemp(suffix='.txt'); open(scr, 'w').write('\n'.join(lines))
    r = subprocess.run([os.path.join(root, 'harness/target/release/gbarun'), rom, '--save', sav, '--script', scr], capture_output=True, text=True, timeout=900)
    out = r.stdout + r.stderr
    crash = re.findall(r'panicked at ([^\n]*)\n?(.*)', out)
    died = re.findall(r'DIED wave (\d+) now=(\d+) score=(\d+) boss=(\w+)', out)
    cleared = re.findall(r'wave (\d+) cleared at now=(\d+) hp=(\d+)/(\d+)', out)
    hurts = re.findall(r'hurt wave (\d+) hp (\d+) boss (\w+) bullets (\d+)', out)
    worst = max([int(x) for x in re.findall(r'worst (\d+)%', out)] or [0])
    over = len([x for x in re.findall(r'worst (\d+)%', out) if int(x) > 100])
    victory = 'wave 20 cleared' in out
    last = died[0] if died else None
    res.append((victory, last, len(cleared), len(hurts), worst, over))
    hb = sum(1 for h in hurts if h[2] == 'true')
    if crash:
        print(f'game {i}: CRASH {crash[0][0]} {crash[0][1][:120]}')
        continue
    if 'god' in sys.argv:
        last_clear = max([int(c[0]) for c in cleared] or [0])
        hits = len(re.findall(r'BOSS HIT', out))
        print(f'game {i}: god soak reached wave {last_clear + 1}, boss hits {hits}, worst frame {worst}%, >100%: {over}')
        continue
    print(f'game {i}: cleared {len(cleared)} waves, hurts {len(hurts)} (boss {hb}), ' + (f'VICTORY' if victory else f'died wave {last[0]} (boss={last[3]}) t={int(last[1])//60}s score {last[2]}' if last else 'timeout') + f', worst frame {worst}%, >100%: {over} windows')
    os.unlink(sav); os.unlink(scr)
