# Nova Stitch

A Game Boy Advance arena action roguelite, written in Rust with [agb](https://agbrs.dev) 0.25.

You are a needle of light. Dash through the dark, trail a glowing thread, and close loops to detonate everything inside.

**Play:** load `dist/nova-stitch.gba` in any GBA emulator (mGBA recommended) or a flash cart. Saves use 32 KB SRAM.

## Controls

| Button | Action |
|---|---|
| D-pad | Move (8 directions) |
| A | Dash: fast, invulnerable, damages foes, lays thread |
| B | Pulse: clears nearby shots, knocks foes back (limited charges) |
| Start | Pause (resume / restart / quit) |
| Select | Quick retry from the results screen |

## How it plays

- Each dash lays a bright thread segment. The gaps between dashes become dotted connector thread.
- Dash across your own thread to close a loop. Every foe inside is **stitched** for heavy damage, and shots inside are erased.
- Bigger loops pay more: 100 x (kills)². Kills build a combo up to x9.
- Bright thread burns and slows foes that touch it. The oldest segment blinks shortly before it fades.
- After each wave you choose 1 of 3 **threads** (upgrades) from a pool of 19.
- Every 5th wave is a **Knot** boss: armour plates deflect dashes, so stitch a loop around its core.

**Modes:** Run (20 waves, 4 sectors), Endless (unlocked by clearing a run), Daily Seed (4-symbol code, same code = same run).

**Needles:** Lumen, Swift (reach sector 2), Heavy (untie 3 Knots), Twin (clear a run).
**Difficulties:** Calm (5 hearts, slower foes), Standard, Frayed (2 hearts, x1.5 score).
**Saved:** top-5 scores per mode with initials, 12 feats, lifetime stats, options (music/SFX volume, screen shake, reduced flashes).

## Building

Needs Rust nightly with `rust-src` (pinned by `game/rust-toolchain.toml`) and Python 3 with Pillow + NumPy for asset generation.

```sh
python3 tools/gen_gfx.py     # sprites, tiles, palettes -> game/gfx, game/src/res/gfx.rs
python3 tools/gen_sfx.py     # sound effects -> game/sfx
python3 tools/gen_music.py   # XM music -> game/music
tools/release.sh             # -> dist/nova-stitch.gba
```

Generated assets are committed, so `tools/release.sh` alone is enough to rebuild the ROM.

## Testing

`harness/` contains `gbarun`, a headless mGBA runner (built on agb's mgba bindings) that plays scripted input, saves screenshots, captures audio, and fails on panics:

```sh
(cd harness && CARGO_TARGET_DIR=target cargo build --release -p gbarun)
harness/target/release/gbarun dist/nova-stitch.gba --cmds "wait 60; press START; wait 30; shot title.png"
python3 tools/shoot.py SCRIPT grid.png     # run a script and tile all screenshots
```

Debug cargo features (never in release builds):

- `cheats`: Select+L clears the wave, Select+R toggles god mode, Select+Up skips to the next Knot, Select+Down takes a hit. Also logs per-frame CPU use.
- `bot`: a simple autoplayer that dashes square loops around enemy clusters, for balance runs.

## Layout

```
game/src/main.rs        entry point
game/src/engine.rs      context, sky parallax, fades, RNG
game/src/text.rs        tile text with a per-frame VRAM write budget
game/src/audio.rs       SFX + XM music with volume control
game/src/save.rs        SRAM save data, achievements
game/src/scenes.rs      title, menus, select, results, records, options, credits, how-to
game/src/game/          the arena: thread canvas, stitching, enemies, boss, waves, HUD
tools/                  asset generators and build scripts
DESIGN.md               original design document
```
