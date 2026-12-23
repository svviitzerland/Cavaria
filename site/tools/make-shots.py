#!/usr/bin/env python3
"""Renders the pictures of the website, and of the README when asked, with the game's headless shot
tool, then scales and compresses them. Needs a release build and Pillow.

    python3 site/tools/make-shots.py                 # from the repository root, everything
    python3 site/tools/make-shots.py hero angler     # only some
    python3 site/tools/make-shots.py --readme        # the pictures in docs/img
    python3 site/tools/make-shots.py --keep          # compress again what shots/site holds

Every picture is a staged scene from src/shot/show.rs (`show:<name>`), framed in the game itself, so
nothing is cropped or touched up here. The 16:9 pictures are scaled down, the hero is 2.2:1.
"""
import os
import subprocess
import sys

from PIL import Image

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
BIN = os.environ.get("CAVARIA_BIN", os.path.join(ROOT, "target", "release", "cavaria"))
RAW = os.path.join(ROOT, "shots", "site")
SITE = os.path.join(ROOT, "site", "img", "shots")
DOCS = os.path.join(ROOT, "docs", "img")

# On the site. name: (scene, world, day of the year or None for high summer). `land<n>` are the eight
# lands in the order of the game: green woods, snow, red woods, dunes, heath, fens, high peaks, ash.
SHOTS = {
    # The game at work.
    "colony": ("colony", 7, None),
    "deep": ("deep", 7, None),
    "raid": ("raid", 7, None),
    "home": ("home", 7, None),
    "fell": ("fell_red", 7, None),
    "snow": ("fell_snow", 7, 21),
    "beasts": ("fight_moth", 7, None),
    "green": ("fight_hog", 7, None),
    "dunes": ("fight_maw", 7, None),
    "angler": ("angler", 7, None),
    "fireside": ("fireside", 7, None),
    "farewell": ("farewell", 7, None),
    "hold": ("land4", 7, None),
    # One hill through the year, and one lake.
    "year_spring": ("land0", 8, 1),
    "year_summer": ("land0", 8, None),
    "year_autumn": ("land0", 8, 15),
    "year_winter": ("land0", 8, 21),
    "lake_summer": ("lake", 14, None),
    "lake_winter": ("lake", 14, 21),
    "icefish": ("icefish", 14, 21),
    "coats": ("coats", 8, 21),
    # The line for talk and commands, as the game shows it.
    "chat": ("ui:line_fits", 7, None),
    # The eight lands.
    "land_green": ("land0", 9, None),
    "land_snow": ("land1", 7, 21),
    "land_red": ("land2", 5, None),
    "land_dunes": ("land3", 9, None),
    "land_heath": ("land4", 3, None),
    "land_fens": ("land5", 6, None),
    "land_peaks": ("land6", 8, None),
    "land_ash": ("land7", 7, None),
    # A lake in the green woods of four worlds.
    "view_1": ("lake", 20, None),
    "view_2": ("lake", 5, None),
    "view_3": ("lake", 12, None),
    "view_4": ("lake", 9, None),
    # Under the ground.
    "cave_rootways": ("cave_rootways", 4, None),
    "cave_stonewood": ("cave_stonewood", 7, None),
    "cave_chime": ("cave_chime", 3, None),
    "cave_glowmoss": ("cave_glowmoss", 7, None),
    "cave_weft": ("cave_weft", 3, None),
    "cave_drowned": ("cave_drowned", 4, None),
    "cave_frost": ("cave_frost@2", 7, None),
    "cave_salt": ("cave_salt", 3, None),
    "cave_ember": ("cave_ember@2", 7, None),
    "cave_ossuary": ("cave_ossuary", 3, None),
    "cave_rust": ("cave_rust", 3, None),
    "cave_hush": ("cave_hush", 3, None),
}
HERO = ("hero", 7, None)
# In the README.
README = {name: SHOTS[name] for name in ("deep", "beasts", "raid", "home", "snow")}
README["hero"] = HERO
README["fishing"] = ("fishing", 7, None)


def render(shot, name, size):
    """The picture as the game draws it, unless --keep finds it there already."""
    out = os.path.join(RAW, f"{name}.png")
    if "--keep" in sys.argv and os.path.exists(out):
        return Image.open(out).convert("RGB")
    scene, seed, day = shot
    env = dict(os.environ, CAVARIA_DATA=os.environ.get("CAVARIA_DATA", os.path.join(ROOT, ".data")))
    args = [BIN, "shot", scene if ":" in scene else f"show:{scene}", out, str(seed), size] + ([f"day={day}"] if day else [])
    subprocess.run(["nice", "-n", "15", *args], check=True, env=env, stdout=subprocess.DEVNULL)
    return Image.open(out).convert("RGB")


def webp(img, width, out, quality):
    small = img.resize((width, round(img.height * width / img.width)), Image.LANCZOS)
    small.save(os.path.join(SITE, out), "WEBP", quality=quality, method=6)


def main():
    for d in (RAW, SITE, DOCS):
        os.makedirs(d, exist_ok=True)
    only = {a for a in sys.argv[1:] if not a.startswith("--")}
    if "--readme" in sys.argv:
        for name, shot in README.items():
            if only and name not in only:
                continue
            img = render(shot, name, "3200x1440" if name == "hero" else "1920x1080")
            width = 1280 if name == "hero" else 960
            small = img.resize((width, round(img.height * width / img.width)), Image.LANCZOS)
            # GitHub shows PNG everywhere, and 255 colours keep it small.
            small.quantize(255, dither=Image.Dither.FLOYDSTEINBERG).save(os.path.join(DOCS, f"{name}.png"), optimize=True)
        return
    for name, shot in SHOTS.items():
        if only and name not in only:
            continue
        img = render(shot, name, "1920x1080")
        webp(img, 1200, f"{name}.webp", 84)
        webp(img, 600, f"{name}-600.webp", 80)
    if not only or "hero" in only:
        img = render(HERO, "hero", "3200x1440")
        for width in (2400, 1600, 900):
            webp(img, width, f"hero-{width}.webp", 84)


if __name__ == "__main__":
    main()
