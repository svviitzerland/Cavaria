#!/usr/bin/env python3
"""Cuts, filters and layers the CC0 recordings listed in assets/CREDITS.md into assets/sounds/*.wav (IMA ADPCM, mono).

Usage: build-sounds.py <folder with the unpacked packs>. Needs numpy and ffmpeg.
       build-sounds.py --fire   makes only amb_fire.wav, which is no recording: `fire` works it out.

Folders in that source tree, and the OpenGameArt pack each holds (authors and licences in assets/CREDITS.md):
  sfx1/ 100 CC0 SFX, sfx2/ 100 CC0 SFX 2, brk/ 75 CC0 breaking/falling/hit sfx, rpg80/ 80 CC0 RPG SFX,
  water/ 40 CC0 water/splash/slime SFX, steps/ Different steps on wood, stone, leaves, gravel and mud,
  snow/ 42 Snow and Gravel Footsteps, rustle/ 20 Rustles of dry leaves, crickets/ Crickets Ambient Noise,
  wind/ Wind, single/ one-file packs named after their file (dig_underground_1.mp3 is CC-BY 4.0, not CC0).
The game levels each group again on load (src/audio/bank.rs), so the levels here only need to be close.
"""
import subprocess, sys, glob, os
import numpy as np
R = 44100
SRC = sys.argv[1]
OUT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "../assets/sounds")

def load(name, a=0.0, b=None):
    f = glob.glob(os.path.join(SRC, name))[0]
    p = subprocess.run(["ffmpeg", "-v", "error", "-i", f, "-ac", "1", "-ar", str(R), "-f", "f32le", "-"], capture_output=True, check=True)
    s = np.frombuffer(p.stdout, np.float32).astype(np.float64)
    return s[int(a * R): None if b is None else int(b * R)].copy()
def trim(s):
    """Starts right at the attack so a blow lands on the frame it is seen."""
    e = np.abs(s); on = np.argmax(e > e.max() * 0.06)
    return s[max(0, on - 60):]
def band(s, lo=0, hi=R):
    S = np.fft.rfft(s); f = np.fft.rfftfreq(len(s), 1 / R)
    g = 1 / np.sqrt(1 + (f / hi) ** 6)
    if lo: g = g * (1 - 1 / np.sqrt(1 + (f / lo) ** 4))
    return np.fft.irfft(S * g, len(s))
def speed(s, k):
    n = int(len(s) / k); return np.interp(np.arange(n) * k, np.arange(len(s)), s)
def fade(s, secs, out=0.04):
    s = s[: int(secs * R)].copy(); n = min(len(s), int(out * R)); s[-n:] *= np.linspace(1, 0, n) ** 1.5
    return s
def norm(s, v=1.0): return s / (np.abs(s).max() + 1e-9) * v
def mix(*parts):
    n = max(int(t * R) + len(s) for s, _, t in parts); o = np.zeros(n)
    for s, v, t in parts: i = int(t * R); o[i:i + len(s)] += norm(s) * v
    return o
def save(name, s, level=0.2, rate=R):
    """Levels by the loudest 50 ms, which is close to how loud a short sound seems."""
    w = int(0.05 * R); p = np.convolve(s ** 2, np.ones(w) / w, "same").max() ** 0.5
    s = s * level / (p + 1e-9); pk = np.abs(s).max()
    if pk > 0.97: s = np.tanh(s / pk * 1.6) / np.tanh(1.6) * 0.97
    f = os.path.join(OUT, name + ".wav")
    subprocess.run(["ffmpeg", "-v", "error", "-y", "-f", "f32le", "-ar", str(R), "-ac", "1", "-i", "-", "-ar", str(rate), "-ac", "1",
                    "-map_metadata", "-1", "-c:a", "adpcm_ima_wav", f], input=s.astype(np.float32).tobytes(), check=True)
def loop(name, s, level, cross=2.0, rate=22050):
    n = int(cross * R); a = np.linspace(0, 1, n)
    s[:n] = s[:n] * np.sqrt(a) + s[-n:] * np.sqrt(1 - a); s = s[:-n]
    s = s * level / (np.sqrt((s ** 2).mean()) + 1e-9)
    save(name, np.clip(s, -0.95, 0.95), np.sqrt(np.convolve(np.clip(s, -0.95, 0.95) ** 2, np.ones(2205) / 2205, "same").max()), rate)

def fire(secs=16.0):
    """A small wood fire: the air it draws, which flutters, the embers, and the cells of the wood that burst. Most bursts are tiny, a few are deep, and one often sets off others."""
    rnd = np.random.default_rng(11); n = int(secs * R)
    def slow(hz):
        s = band(rnd.standard_normal(n), 0, hz); return s / s.std()
    air = norm(band(rnd.standard_normal(n), 60, 230) * np.clip(1 + .4 * slow(4) + .25 * slow(.6), .15, None))
    embers = norm(band(rnd.standard_normal(n), 500, 1500) * np.clip(1 + .6 * slow(7), .1, None))
    wood, at, lively = np.zeros(n + R), 0.0, slow(.35)
    def burst(at, size):
        u = np.arange(int(R * .12)) / R; hz = rnd.uniform(700, 2200) * (1 - .72 * size); die = .0022 + .009 * size * rnd.uniform(.6, 1.4)
        tone = np.sin(2 * np.pi * hz * u) + .5 * size * np.sin(2 * np.pi * hz * .43 * u) * np.exp(-u / .02)
        i = int(at * R); wood[i:i + len(u)] += size ** .8 * np.exp(-u / die) * (tone + 2 * rnd.standard_normal(len(u))) * np.minimum(1, u / .0003)
    while (at := at + rnd.exponential(1 / (26 + 14 * np.clip(lively[min(n - 1, int(at * R))], -1.4, 2)))) < secs - .2:
        size = min(1.0, .03 * (1 + rnd.pareto(1.2))); burst(at, size); then = at
        for _ in range(rnd.integers(2, 7) if rnd.random() < .4 else 0):
            then += rnd.exponential(.018); burst(then, size * rnd.uniform(.2, .8))
    return air * .25 + embers * .12 + norm(band(wood[:n], 180, 4200)) * .9

os.makedirs(OUT, exist_ok=True)
if SRC == "--fire":
    loop("amb_fire", fire(), .04)
    sys.exit()
[os.remove(f) for f in glob.glob(OUT + "/*.wav")]
dig = load("single/dig_underground_1.mp3")
thud = trim(load("sfx1/x/hit_03.ogg"))
shovel = trim(load("single/shovel.ogg"))
gravel = load("steps/x/gravel.ogg")
rf = lambda i: trim(load(f"brk/x/bfh1_rock_falling_0{i}.ogg"))
# Earth: a dull push, then crumbs.
for i, t in enumerate([0.12, 0.34, 0.62, 0.84]):
    body = band(dig[int(t * R): int((t + 0.2) * R)], 90, 2200 + i * 250)
    save(f"dirt_hit_{i}", fade(mix((speed(band(thud, 50, 420), 0.8 + i * .06), .8, 0), (trim(body), .75, 0), (band(shovel, 500, 4200), .14, .01)), .22, .1))
for i, t in enumerate([0.40, 0.94, 0.70]):
    body = band(dig[int(t * R): int((t + 0.45) * R)], 80, 3000)
    save(f"dirt_break_{i}", fade(mix((speed(band(thud, 45, 380), .7 + i * .07), 1, 0), (body, .8, 0), (band(rf(i + 3), 300, 2600), .22, .09)), .5, .25))
for i in range(3):
    save(f"sand_{i}", fade(mix((band(shovel, 900, 6500), .6, 0), (band(load("steps/x/leaves01.ogg"), 1500, 7000), .4, .01 + i * .02), (band(thud, 60, 300), .35, 0)), .26, .16), .12)
# Stone: hard, dry and bright, with the ring of the pick underneath.
tink = band(trim(load("brk/x/bfh1_metal_hit_06.ogg")), 1800, 7000)
for i, f in enumerate(["brk/x/bfh1_rock_hit_01.ogg", "rpg80/x/stones_04.ogg", "brk/x/bfh1_rock_falling_04.ogg", "brk/x/bfh1_rock_falling_08.ogg", "rpg80/x/stones_01.ogg"]):
    s = trim(load(f))
    save(f"stone_hit_{i}", fade(mix((band(s, 150, 8500), 1, 0), (speed(thud, 1.25 + i * .05), .5, 0), (fade(tink, .06), .12, 0)), .2, .1))
for i, f in enumerate(["brk/x/bfh1_rock_breaking_01.ogg", "brk/x/bfh1_rock_breaking_02.ogg", "rpg80/x/stones_02.ogg", "brk/x/bfh1_rock_falling_03.ogg"]):
    save(f"stone_break_{i}", fade(mix((band(trim(load(f)), 120, 8000), 1, 0), (speed(thud, .8), .7, 0), (band(rf(i + 1), 200, 6000), .3, .1)), .75, .35), .22)
for i in range(2):
    save(f"metal_hit_{i}", fade(mix((band(trim(load("brk/x/bfh1_rock_hit_01.ogg")), 150, 8000), .8, 0), (speed(trim(load(f"brk/x/bfh1_metal_hit_0{[4, 2][i]}.ogg")), 1.15), .55, 0)), .38, .2))
# Wood: the first blow of a real felled tree, then variations of it.
tree = load("single/chop-tree-fall.ogg")
chop = trim(band(tree[: int(.42 * R)], 60, 7000))
w = lambda f: trim(load(f))
for i, (k, extra) in enumerate([(1, "brk/x/bfh1_wood_breaking_02.ogg"), (1.09, "brk/x/bfh1_wood_breaking_04.ogg"), (.93, "rpg80/x/wood_02.ogg"), (1.04, "rpg80/x/wood_05.ogg")]):
    save(f"chop_{i}", fade(mix((speed(chop, k), 1, 0), (band(w(extra), 300, 6000), .28, .004)), .32, .16), .22)
for i, f in enumerate(["sfx2/x/sfx100v2_wood_hit_03.ogg", "brk/x/bfh1_wood_hit_03.ogg", "rpg80/x/wood_03.ogg"]): save(f"wood_hit_{i}", fade(band(w(f), 60, 6500), .25, .12))
for i, f in enumerate(["brk/x/bfh1_wood_breaking_03.ogg", "brk/x/bfh1_wood_breaking_04.ogg", "brk/x/bfh1_wood_falling_01.ogg"]): save(f"wood_break_{i}", fade(mix((band(w(f), 120, 7500), 1, 0), (speed(chop, .9), .6, 0)), .5, .2))
creak = load("single/tree_creak.ogg")
rus = [load(f"rustle/x/rustle/rustle{i:02}.flac") for i in (2, 5, 9, 13, 17, 20)]
save("tree_crack", fade(mix((w("brk/x/bfh1_wood_breaking_03.ogg"), 1, 0), (w("brk/x/bfh1_breaking_01.ogg"), .7, .16), (creak[: int(1.9 * R)], .8, .1), (band(rus[0], 400, 8000), .25, .5)), 1.9, .5), .2)
save("tree_fall", fade(mix((tree[int(1.6 * R): int(2.4 * R)], 1, .04), (speed(band(thud, 40, 300), .55), 1, 0), (w("brk/x/bfh1_wood_falling_01.ogg"), .5, .05), (w("brk/x/bfh1_wood_breaking_01.ogg"), .35, .1), *[(band(r, 500, 8500), .32, k * .07) for k, r in enumerate(rus)], (w("brk/x/bfh1_wood_falling_02.ogg"), .25, .38)), 1.7, .6), .3)
for i, r in enumerate(rus[:4]): save(f"leaves_{i}", fade(trim(band(r, 500, 9000)), .4, .2), .1)
glass = [w(f"brk/x/bfh1_glass_hit_0{i}.ogg") for i in (1, 2)]
for i, g in enumerate(glass): save(f"glass_hit_{i}", fade(mix((band(g, 400, 9000), 1, 0), (band(w("brk/x/bfh1_rock_hit_01.ogg"), 200, 6000), .5, 0)), .3, .15), .15)
for i in (2, 4): save(f"glass_break_{i // 2 - 1}", fade(band(w(f"brk/x/bfh1_glass_breaking_0{i}.ogg"), 300, 9000), .8, .3), .16)
# Feet.
snow = sorted(glob.glob(SRC + "/snow/x/*/*gravel_0*.flac"))
def step(n, sounds, lo, hi, lv, secs=.22):
    for i, s in enumerate(sounds): save(f"step_{n}_{i}", fade(trim(band(s, lo, hi)), secs, .12), lv)
step("grass", [load("steps/x/leaves01.ogg"), load("steps/x/leaves02.ogg"), load("steps/x/mud02.ogg")], 150, 5000, .05)
step("dirt", [load("steps/x/mud02.ogg"), load("sfx2/x/sfx100v2_footstep_01.ogg"), speed(load("steps/x/mud02.ogg"), .88)], 90, 2600, .055)
step("stone", [load("steps/x/stone01.ogg"), load("sfx2/x/sfx100v2_footstep_02.ogg"), speed(load("steps/x/stone01.ogg"), 1.12)], 90, 5000, .06)
step("wood", [load(f"sfx2/x/sfx100v2_footstep_wood_0{i}.ogg") for i in (1, 3, 4)], 60, 4000, .06)
step("snow", [load(os.path.relpath(f, SRC)) for f in snow[:3]], 150, 7000, .06, .3)
# Things.
save("land", fade(mix((speed(band(thud, 45, 500), .7), 1, 0), (band(load("steps/x/mud02.ogg"), 100, 3000), .4, 0)), .25, .12), .12)
save("splash_0", fade(w("water/x/splash_05.ogg"), .9, .3), .13); save("splash_1", fade(w("water/x/splash_09.ogg"), .9, .3), .13)
save("door", fade(w("sfx1/x/door_close_02.ogg"), .5, .2), .13)
save("craft", fade(mix((w("sfx1/x/tools_02.ogg"), .7, 0), (w("brk/x/bfh1_wood_hit_03.ogg"), 1, .05), (w("rpg80/x/wood_05.ogg"), .8, .24)), .6, .2), .14)
save("chest", fade(mix((w("sfx1/x/wooded_box_open.ogg"), 1, 0), (w("rpg80/x/item_wood_01.ogg"), .5, .12)), .6, .2), .13)
save("cave_in", fade(load("single/cave_in_-_starninjas.ogg"), 2.6, .8), .22)
save("boom", fade(mix((w("sfx1/x/explosion.ogg"), 1, 0), (load("single/cave_in_-_starninjas.ogg"), .4, .15)), 2.4, 1), .4)
save("pickup", fade(band(w("sfx1/x/plop_01.ogg"), 100, 5000), .15, .08), .05)
save("thunder", fade(w("sfx2/x/sfx100v2_thunder_01.ogg"), 6, 2), .25)
save("swing_0", fade(w("rpg80/x/blade_01.ogg"), .22, .1), .035); save("swing_1", fade(w("sfx2/x/sfx100v2_air_01.ogg"), .22, .1), .035)
save("flesh_0", fade(band(w("sfx1/x/hit_03.ogg"), 60, 3500), .22, .1), .14); save("flesh_1", fade(band(w("sfx2/x/sfx100v2_hit_02.ogg"), 60, 4000), .22, .1), .14)
for i in (1, 2, 4): save(f"bite_{[1, 2, 4].index(i)}", fade(band(w(f"rustle/x/rustle/rustle0{i}.flac"), 900, 5000), .1, .05), .08)
# Places, as loops.
loop("amb_day", band(load("single/park_ambience_birds.wav", 6, 38), 450), .045); loop("amb_night", load("crickets/a.bin")[: 22 * R], .035)
loop("amb_rain", load("single/amb_rain_loop_1.ogg", 4, 28), .07); loop("amb_wind", load("wind/x/Wind.ogg")[: 26 * R], .05)
loop("amb_cave", band(load("single/dungeon_ambient_1.ogg", 5, 39), 30, 900), .045); loop("amb_drip", load("single/atmo.mp3")[: 24 * R], .03)
loop("amb_water", load("water/x/loop_water_01.ogg"), .05, .3); loop("amb_fire", fire(), .04)
