#!/usr/bin/env python3
"""Renders the screenshots used by the website and the README with the game's headless shot tool,
then scales and compresses them. Needs a release build, ImageMagick (`magick`) and `cwebp`.

    python3 site/tools/make-shots.py            # from the repository root
    python3 site/tools/make-shots.py hero deep  # only some

Every picture is a staged scene from src/shot/show.rs (`show:<name>`), framed in the game itself, so
nothing is cropped here: the 16:9 shots are scaled down, the hero is 2.2:1.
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

# name: (scenario, on the site, in the README)
SHOTS = {
    "colony": ("show:colony", True, False),
    "deep": ("show:deep", True, True),
    "beasts": ("show:fight_moth", True, True),
    "raid": ("show:raid", True, True),
    "home": ("show:home", False, True),
    "snow": ("show:fell_snow", True, True),
    "fishing": ("show:fishing", False, True),
    "fell": ("show:fell_red", True, False),
    "green": ("show:fight_hog", True, False),
    "dunes": ("show:fight_maw", True, False),
}


def run(*args):
    subprocess.run(args, check=True, stdout=subprocess.DEVNULL)


def render(scenario, out, size):
    env = dict(os.environ, CAVARIA_DATA=os.path.join(ROOT, ".data"))
    subprocess.run(["nice", "-n", "15", BIN, "shot", scenario, out, SEED, size], check=True, env=env,
                   stdout=subprocess.DEVNULL)


def png(src, width, out):
    """A README picture: GitHub shows PNG everywhere, and 255 colours keep it small."""
    run("magick", src, "-filter", "Lanczos", "-resize", f"{width}x", "-colors", "255",
        "-define", "png:compression-level=9", "-strip", out)


def main():
    for d in (RAW, SITE, DOCS):
        os.makedirs(d, exist_ok=True)
    only = set(sys.argv[1:])
    for name, (scenario, site, readme) in SHOTS.items():
        if only and name not in only:
            continue
        src = os.path.join(RAW, f"{name}.png")
        render(scenario, src, "1920x1080")
        if site:
            for w, out, q in ((1200, f"{name}.webp", 88), (600, f"{name}-600.webp", 84)):
                small = os.path.join(RAW, f"{name}-{w}.png")
                run("magick", src, "-filter", "Lanczos", "-resize", f"{w}x", small)
                run("cwebp", "-quiet", "-q", str(q), "-m", "6", small, "-o", os.path.join(SITE, out))
        if readme:
            png(src, 960, os.path.join(DOCS, f"{name}.png"))
    if not only or "hero" in only:
        src = os.path.join(RAW, "hero.png")
        render("show:hero", src, "3200x1440")
        for w in (2400, 1600, 900):
            out = os.path.join(RAW, f"hero-{w}.png")
            run("magick", src, "-filter", "Lanczos", "-resize", f"{w}x", out)
            run("cwebp", "-quiet", "-q", "86", "-m", "6", out, "-o", os.path.join(SITE, f"hero-{w}.webp"))
        png(src, 1280, os.path.join(DOCS, "hero.png"))


if __name__ == "__main__":
    main()
