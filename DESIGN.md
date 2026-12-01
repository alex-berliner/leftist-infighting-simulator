# NOVA STITCH: design doc

(Ideated by a Fable design agent, 2026-12-01. Living document: implementation may deviate; see notes at bottom.)

## 1. Identity
- **Pitch:** You are a needle of light. Dash through the dark, trail a glowing thread, and close loops to detonate everything inside.
- **Genre:** Single-screen arena action roguelite (wave survival with draft upgrades).
- **Setting:** An abstract night-sky "loom" where hostile constellations unravel the fabric.
- **Player:** The Needle, a 16x16 elongated diamond, affine-rotated to face its heading.
- **Visual style:** Flat neon geometry on deep navy. Enemies are triangles, squares, hexes, rings with a 1px bright outline and a 2-frame pulse.
- **Palette:** Navy/indigo background, cyan player and thread, magenta/orange/lime enemies, white for flashes. Each sector palette-swaps the background hue.

## 2. Core loop and mechanics
Arena is 240x160, fixed camera, HUD in the top 16px.

- **Move:** D-pad, 8-way, 1.5 px/frame.
- **Dash (A):** 64px over 8 frames in the facing direction, invulnerable throughout, 20-frame cooldown. Kills basic enemies it passes through.
- **Thread:** Each dash lays a thread segment. Up to 5 segments persist for 180 frames each.
- **Stitch:** If a new dash crosses an older segment, the enclosed polygon detonates. Everything inside takes 3 damage, bullets inside are erased, and the thread is consumed.
- **Stitch scoring:** 100 x (enemies killed) squared.
- **Thread as wall:** Enemies touching a live thread take 1 damage per 30 frames and are slowed 50%.
- **Pulse (B):** Bomb. Clears bullets and knocks enemies back in a 48px radius. 1 charge, refilled by a 5+ enemy stitch.
- **Health:** 3 hearts, 60 frames of invulnerability after a hit. A heart drops every 4th wave.
- **Combo:** Multiplier +1 per kill, max x9, decays after 120 frames without a kill.

**Enemies:**
1. Drifter (triangle, 1 HP): homes at 0.6 px/frame.
2. Bulwark (square, 3 HP): slow, immune to dash, must be stitched or thread-burned.
3. Spitter (hex, 2 HP): keeps distance, fires an aimed bullet every 90 frames at 1.2 px/frame.
4. Splitter (ring, 2 HP): splits into 3 mini drifters.
5. Cutter (thin rhombus, 1 HP): charges in straight lines and severs thread segments it crosses.
6. Weaver (star, 4 HP): orbits and lays hazard trails that last 120 frames.
7. Boss "The Knot" (64x64 affine, every 5th wave): rotating armour plates, core only damaged by stitching it.

**Upgrades:** after each wave pick 1 of 3 from a pool of 18.

## 3. Structure
- Run: 4 sectors x 5 waves, boss on each 5th.
- Endless: unlocked after first clear.
- Daily Seed: 4-symbol seed code.
- Difficulty: Calm (5 hearts), Standard, Frayed (2 hearts, x1.5 score).
- SRAM: top 5 scores per mode with initials, 3 unlockable needles (Swift, Heavy, Twin), 12 achievements, lifetime stats, options.

## 4. Screens
Boot splash, Title, Main menu, Needle/difficulty select, In-game (wave banner, tally, upgrade draft), Pause, Results + initials, Records, Options, Credits, How to Play.

## 5. Juice
Shake, hit-stop, particles, stitch flash via blend, iris/fade transitions, 3-layer parallax, spawn telegraphs, score popups, card slide-in.
SFX: dash, thread, stitch small/big, pop, clank, shot, hurt, pulse, pickup, menu move/confirm, wave clear, boss roar.
Music: title, sectors 1-2, sectors 3-4, boss, results.

## Implementation notes (what shipped, 2026-12-01)
- Thread is continuous: gaps between dashes become dotted "connector" thread. Loops may use connectors; only bright dash thread burns foes. Thread lasts 4 s (Slow Fade +1 s each); the oldest dash segment blinks before it fades.
- Up to 5 dash segments (Long Spool +1 each). A stitch consumes the whole thread.
- Knot boss: holds at an anchor, then glides to the next one (destination telegraphed with rings). 3 + level plates orbit at 29 px, deflect dashes and hurt on contact. HP 2 + level stitches. After each stitch it pauses its volleys. Summons adds periodically.
- 19 upgrades (18 + Mend), drafted after every wave. Static Field reuses the stitch flash pixels as the field.
- Spitters strafe along walls instead of retreating into them; the arena top sits below a thin HUD line so nothing hides under the HUD.
- Not implemented from the design: shrinking arena in sector 4, grid ripple effect.
- Difficulty sanity (autoplay bot, no cheats): Standard clears waves 1-4 reliably and sometimes beats Knot 1 and 2; Calm beats Knot 1 about half the time.
