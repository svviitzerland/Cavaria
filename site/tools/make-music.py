#!/usr/bin/env python3
"""Makes the four pieces that the start page plays (site/audio) from the pages in assets/music. The
game's own band plays them (`cavaria shot page:<file>`), ffmpeg makes them small. Needs a release
build and ffmpeg.

    python3 site/tools/make-music.py            # from the repository root, all four
    python3 site/tools/make-music.py night      # only some
    python3 site/tools/make-music.py --keep     # compress again what shots/music holds

The pieces have nothing above 6 kHz, so 24 kHz lose nothing. MP3 plays in every browser. The game
plays them quietly under its own sounds, here they stand alone and are 6 dB louder.
"""
import os
import subprocess
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
BIN = os.environ.get("CAVARIA_BIN", os.path.join(ROOT, "target", "release", "cavaria"))
RAW = os.path.join(ROOT, "shots", "music")
OUT = os.path.join(ROOT, "site", "audio")

# page in assets/music: its name
PIECES = {"title": "Home", "day": "A path over the hill", "evening": "Evening", "night": "Night"}


def main():
    os.makedirs(RAW, exist_ok=True)
    os.makedirs(OUT, exist_ok=True)
    only = {a for a in sys.argv[1:] if not a.startswith("--")}
    env = dict(os.environ, CAVARIA_DATA=os.environ.get("CAVARIA_DATA", os.path.join(ROOT, ".data")))
    for page, name in PIECES.items():
        if only and page not in only:
            continue
        wav = os.path.join(RAW, f"{page}.wav")
        if "--keep" not in sys.argv or not os.path.exists(wav):
            score = os.path.join(ROOT, "assets", "music", f"{page}.txt")
            subprocess.run(["nice", "-n", "15", BIN, "shot", f"page:{score}", wav], check=True, env=env)
        subprocess.run(["ffmpeg", "-v", "error", "-y", "-i", wav, "-map_metadata", "-1", "-af", "volume=6dB", "-ar", "24000",
                        "-c:a", "libmp3lame", "-q:a", "7", "-id3v2_version", "3", "-metadata", f"title={name}",
                        "-metadata", "artist=Cavaria", os.path.join(OUT, f"{page}.mp3")], check=True)


if __name__ == "__main__":
    main()
