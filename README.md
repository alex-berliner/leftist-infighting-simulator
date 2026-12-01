# Saw Gerrera's Leftist Infighting Simulator: Andor Edition

A non-commercial fan parody for the Game Boy Advance, written in Rust with [agb](https://agbrs.dev) 0.25. Based on a meme box-art.

*Play as one of eight leftist rebel cells... or start your own!* Unite the rebellion by stitching every rival cell into your coalition, whether they like it or not, then face the ISB, which has been enjoying the show.

**Play:** load `dist/leftist-infighting-simulator.gba` in any GBA emulator (mGBA recommended) or a flash cart. Saves use 32 KB SRAM.

Star Wars, Andor and all related characters belong to Lucasfilm. This is an unofficial, unaffiliated fan work, not for sale. All art, code, music and sound are original.

## Story

**Operation: Solidarity.** The rebellion's eight cells spend more ammunition on each other than on the Empire. Your handler, Kleya, relays orders from the mysterious **Axis**: bring every cell into line, by stitching them in if you have to.

- **Eight cells:** Saw Gerrera's Partisans, Luthen Rael's Network, Mon Mothma's Senate Bloc, Anto Kreegyr's cell, Vel Sartha's Aldhani crew, Bix Caleen's Ferrix, Carro Rylanz's Ghorman Front, and Kino Loy's Narkina 5. Each has its own dash style, starting perk and voice.
- **Start your own:** name your cell and pick its style.
- **Codec calls:** full-screen two-portrait transmissions open each sector and break up the middle of it, with in-arena taunts and retorts in between.
- **A mystery in four sectors:** three rival cells (drawn at random each run, each led into battle by its leader), then the ISB. Every beaten leader gives up a clue about who has been feeding the cells lies, and the answers are not comforting. Syril Karn keeps cutting in on your frequency. Dedra Meero has read your file. Your save file.
- **The opposition:** Hecklers, Hardliners (armoured), Pamphleteers (fire denunciations), Splinter Groups (split when beaten), Saboteurs (cut your thread), Agitators (leave a trail of outrage).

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
- Every 5th wave is a rival **leader** boss: armour plates deflect dashes, so stitch a loop around their core.

**Modes:** Run (20 waves, 4 sectors), Endless (unlocked by clearing a run), Seed Run (4-symbol code, same code = same run, best score kept per code).

**Difficulties:** Calm (5 hearts, slower foes), Standard, Frayed (2 hearts, x1.5 score).
**Saved:** top-5 scores per mode with initials, 12 feats, lifetime stats, options (music/SFX volume, screen shake, reduced flashes).

## Building

Needs Rust nightly with `rust-src` (pinned by `game/rust-toolchain.toml`) and Python 3 with Pillow + NumPy for asset generation.

```sh
python3 tools/gen_gfx.py     # sprites, tiles, palettes, logo -> game/gfx, game/src/res/gfx.rs
python3 tools/gen_portraits.py  # character portraits -> game/gfx/sprites/portraits.png
python3 tools/gen_sfx.py     # sound effects -> game/sfx
python3 tools/gen_music.py   # XM music -> game/music
tools/release.sh             # -> dist/leftist-infighting-simulator.gba
```

Generated assets are committed, so `tools/release.sh` alone is enough to rebuild the ROM.

## Testing

`harness/` contains `gbarun`, a headless mGBA runner (built on agb's mgba bindings) that plays scripted input, saves screenshots, captures audio, and fails on panics:

```sh
(cd harness && CARGO_TARGET_DIR=target cargo build --release -p gbarun)
harness/target/release/gbarun dist/leftist-infighting-simulator.gba --cmds "wait 60; press START; wait 30; shot title.png"
python3 tools/shoot.py SCRIPT grid.png     # run a script and tile all screenshots
```

Debug cargo features (never in release builds):

- `cheats`: Select+L clears the wave, Select+R toggles god mode, Select+Up skips to the next boss, Select+Down takes a hit. Also logs per-frame CPU use.
- `bot`: a simple autoplayer that dashes square loops around enemy clusters, for balance runs.

## Layout

```
game/src/main.rs        entry point
game/src/engine.rs      context, sky parallax, fades, RNG
game/src/text.rs        tile text with a per-frame VRAM write budget
game/src/audio.rs       SFX + XM music with volume control
game/src/save.rs        SRAM save data, achievements
game/src/scenes.rs      title, menus, select, results, records, options, credits, how-to
game/src/game/          the arena: thread canvas, stitching, enemies, bosses, waves, HUD, dialogue
game/src/game/data.rs   cells, taunts, upgrades, enemy data
game/src/game/story.rs  codec calls, clues, twists, ending
tools/                  asset generators and build scripts
DESIGN.md               original design document
```
