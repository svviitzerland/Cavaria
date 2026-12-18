#!/usr/bin/env python3
"""Draws the pixel OS icons and the README download buttons. Needs Pillow.

    python3 site/tools/make-download-icons.py     # from the repository root

Writes site/img/os/<os>.png (16 x 16, scaled whole steps by the site) and docs/img/dl/<os>.png
(the README buttons, drawn at 1 pixel per game pixel and scaled 4 times). Original art: a wooden
window, a desktop computer with a command key and a penguin. No official logos.
"""
import os

from PIL import Image, ImageDraw, ImageFont

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
FONT = os.path.join(ROOT, "assets", "fonts", "Jersey10-Regular.ttf")

PAL = {
    "k": (22, 14, 12),      # outline
    "w": (176, 112, 62),    # wood
    "W": (214, 150, 86),    # wood, lit edge
    "b": (70, 140, 200),    # glass
    "B": (150, 210, 240),   # glass glint
    "g": (186, 182, 196),   # metal
    "G": (226, 222, 232),   # metal, lit
    "d": (108, 102, 122),   # metal, shade
    "s": (24, 44, 60),      # screen
    "y": (255, 196, 110),   # gold
    "K": (44, 40, 58),      # penguin back
    "c": (244, 230, 204),   # cream
    "o": (242, 133, 58),    # orange
}

ICONS = {
    "windows": [
        "................",
        ".kkkkkkkkkkkkkk.",
        ".kWWWWWWWWWWWWk.",
        ".kWbbbbwwbbbbwk.",
        ".kWBBbbwwBBbbwk.",
        ".kWBbbbwwBbbbwk.",
        ".kWbbbbwwbbbbwk.",
        ".kWwwwwwwwwwwwk.",
        ".kWwwwwwwwwwwwk.",
        ".kWbbbbwwbbbbwk.",
        ".kWBBbbwwBBbbwk.",
        ".kWBbbbwwBbbbwk.",
        ".kWbbbbwwbbbbwk.",
        ".kwwwwwwwwwwwwk.",
        ".kkkkkkkkkkkkkk.",
        "................",
    ],
    "macos": [
        "kkkkkkkkkkkkkkkk",
        "kGGGGGGGGGGGGGGk",
        "kGssssssssssssdk",
        "kGssyyysyyysssdk",
        "kGssysysysysssdk",
        "kGssyyyyyyysssdk",
        "kGssssysysssssdk",
        "kGssyyyyyyysssdk",
        "kGssysysysysssdk",
        "kGssyyysyyysssdk",
        "kGssssssssssssdk",
        "kddddddddddddddk",
        "kkkkkkkkkkkkkkkk",
        "......kggk......",
        "...kkggggggkk...",
        "...kkkkkkkkkk...",
    ],
    "linux": [
        "................",
        "......kkkk......",
        ".....kKKKKk.....",
        "....kKcKKcKk....",
        "....kKkKKkKk....",
        "....kKKooKKk....",
        "...kKKcoocKKk...",
        "...kKccccccKk...",
        "..kKKccccccKKk..",
        "..kKccccccccKk..",
        "..kKccccccccKk..",
        "..kKccccccccKk..",
        "...kKccccccKk...",
        "...kkKKKKKKkk...",
        "...koook.ooook..",
        "...kkkk..kkkk...",
    ],
}
NAMES = {"windows": "Windows", "macos": "macOS", "linux": "Linux"}


def sprite(rows):
    assert len(rows) == 16 and all(len(r) == 16 for r in rows), rows
    img = Image.new("RGBA", (16, 16))
    for y, row in enumerate(rows):
        for x, ch in enumerate(row):
            if ch != ".":
                img.putpixel((x, y), PAL[ch] + (255,))
    return img


def text(draw, xy, s, size, fill):
    font = ImageFont.truetype(FONT, size)
    draw.fontmode = "1"  # hard pixels, no smoothing
    draw.text(xy, s, font=font, fill=fill)
    return font.getbbox(s)[2]


ARROW = ["..yyy..", "..yyy..", "..yyy..", "yyyyyyy", ".yyyyy.", "..yyy..", "...y...", "yyyyyyy"]


def button(icon, name, width):
    h = 26
    img = Image.new("RGBA", (width, h))
    d = ImageDraw.Draw(img)
    # Cut corners like the game's plates: an outer dark line, a gold rim, walnut inside.
    d.rectangle((1, 0, width - 2, h - 1), fill=PAL["k"])
    d.rectangle((0, 1, width - 1, h - 2), fill=PAL["k"])
    d.rectangle((1, 1, width - 2, h - 2), fill=(232, 154, 44))
    d.rectangle((1, 1, width - 2, h - 3), fill=PAL["y"])
    d.rectangle((2, 2, width - 3, h - 4), fill=(46, 30, 24))
    d.rectangle((2, 2, width - 3, 2), fill=(84, 56, 40))
    d.rectangle((2, h - 5, width - 3, h - 4), fill=(32, 20, 16))
    img.alpha_composite(icon, (6, 4))
    text(d, (27, 1), name, 20, PAL["c"] + (255,))
    for y, row in enumerate(ARROW):
        for x, ch in enumerate(row):
            if ch == "y":
                img.putpixel((width - 14 + x, 8 + y), PAL["y"] + (255,))
    return img


def main():
    font = ImageFont.truetype(FONT, 20)
    width = max(font.getbbox(n)[2] for n in NAMES.values()) + 27 + 22
    os.makedirs(os.path.join(ROOT, "site", "img", "os"), exist_ok=True)
    os.makedirs(os.path.join(ROOT, "docs", "img", "dl"), exist_ok=True)
    for key, rows in ICONS.items():
        icon = sprite(rows)
        icon.save(os.path.join(ROOT, "site", "img", "os", f"{key}.png"))
        b = button(icon, NAMES[key], width)
        b.resize((b.width * 4, b.height * 4), Image.NEAREST).save(os.path.join(ROOT, "docs", "img", "dl", f"{key}.png"))
    print(f"buttons {width * 4} x {26 * 4}, show at {width * 2} x {26 * 2}")


if __name__ == "__main__":
    main()
