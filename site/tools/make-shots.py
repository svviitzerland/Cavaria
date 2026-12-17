#!/usr/bin/env python3
"""Renders the screenshots used by the website and the README with the game's headless shot tool,
then crops and compresses them. Needs a release build, ImageMagick (`magick`) and `cwebp`.

    python3 site/tools/make-shots.py            # from the repository root
"""
import os
import subprocess
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
BIN = os.path.join(ROOT, "target", "release", "cavaria")
RAW = os.path.join(ROOT, "shots", "site")
SITE = os.path.join(ROOT, "site", "img", "shots")
DOCS = os.path.join(ROOT, "docs", "img")
SEED = "7"

# name: (scenario, output file of the scenario, crop gravity, y offset of the crop in pixels)
SHOTS = {
    "colony": ("crew", "crew.png", "center", 0),
    "deep": ("crew_dark", "crew_dark.png", "center", 0),
    "fell": ("fell", "fell-4.png", "center", -40),
    "snow": ("snowfall", "snowfall.png", "center", -40),
    "storm": ("storm", "storm.png", "center", -40),
    "tide": ("tide", "tide.png", "center", -40),
    "beasts": ("zoo2", "zoo2.png", "center", -40),
    "house": ("house", "house.png", "center", -60),
    "fishing": ("fishing", "fishing.png", "center", -40),
    "call": ("call", "call.png", "center", 0),
    "bell": ("siege", "siege.png", "center", 0),
    "green": ("travel", "travel-c0.png", "center", -40),
    "dunes": ("dunes", "dunes.png", "center", -40),
    "night": ("night", "night.png", "center", -40),
}
# Shown in the README, in this order.
README = ["colony", "deep", "fell", "snow", "storm", "tide", "beasts", "house", "fishing"]


def run(*args):
    subprocess.run(args, check=True, stdout=subprocess.DEVNULL)


def render(scenario, size):
    env = dict(os.environ, CAVARIA_DATA=os.path.join(ROOT, ".data"))
    out = os.path.join(RAW, scenario + ".png")
    subprocess.run(["nice", "-n", "15", BIN, "shot", scenario, out, SEED, size], check=True, env=env,
                   stdout=subprocess.DEVNULL)


def main():
    for d in (RAW, SITE, DOCS):
        os.makedirs(d, exist_ok=True)
    only = set(sys.argv[1:])
    done = set()
    for name, (scenario, file, gravity, dy) in SHOTS.items():
        if only and name not in only:
            continue
        if scenario not in done:
            render(scenario, "1600x900")
            done.add(scenario)
        src = os.path.join(RAW, file)
        crop = os.path.join(RAW, f"crop-{name}.png")
        # 1200 x 675 of the 1600 x 900 frame: closer on the action, still 16:9.
        run("magick", src, "-gravity", gravity, "-crop", f"1200x675+0{dy:+d}", "+repage", crop)
        run("cwebp", "-quiet", "-q", "88", "-m", "6", crop, "-o", os.path.join(SITE, f"{name}.webp"))
        small = os.path.join(RAW, f"small-{name}.png")
        run("magick", crop, "-resize", "600x", small)
        run("cwebp", "-quiet", "-q", "84", "-m", "6", small, "-o", os.path.join(SITE, f"{name}-600.webp"))
        if name in README:
            # GitHub shows PNG everywhere; 960 wide keeps each under about 300 KB.
            run("magick", crop, "-resize", "960x", "-colors", "255", "-define", "png:compression-level=9",
                "-strip", os.path.join(DOCS, f"{name}.png"))
    if not only or "hero" in only:
        render("crew_dusk", "2400x1080")
        src = os.path.join(RAW, "crew_dusk.png")
        for w in (2400, 1600, 900):
            out = os.path.join(RAW, f"hero-{w}.png")
            run("magick", src, "-resize", f"{w}x", out)
            run("cwebp", "-quiet", "-q", "86", "-m", "6", out, "-o", os.path.join(SITE, f"hero-{w}.webp"))
        run("magick", src, "-resize", "1280x", "-colors", "255", "-define", "png:compression-level=9", "-strip",
            os.path.join(DOCS, "hero.png"))


if __name__ == "__main__":
    main()
