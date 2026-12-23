# Music

All music of Cavaria is written for it and played by its own code. There are no recordings of instruments. A piece is a page of text in `assets/music`, and a small band plays it: a felt piano, violins, violas, cellos and basses with mutes, a solo cello and a solo viola, a nylon guitar, a harp and a celesta, all in one warm hall. When a piece is heard is told in [ART_AUDIO.md](ART_AUDIO.md).

## What a piece should be
- **Calm.** Slow, warm and soft, with rests. Night is the calmest: lower, wider apart, one could fall asleep to it. No drums, no climax, no sudden loud note.
- **Written.** A theme one can hum, an answer, a turn, a return that is not the same, an end. Every note stands where it stands for a reason.
- **Related.** All pieces grow from one small motif, the home motif: a fifth up, a step down, a fourth down (F# C# B F# in D). It is turned over, stretched and hidden, seldom played plainly.
- **Short.** A night lasts under three minutes, so a piece for the night may last 2:45 at most, and one for the evening 2:20.
- **Quiet enough.** The desk gives about -24 LUFS and peaks below -6 dBFS. The mixer takes 3 dB off that at the usual volume, so steps, digging and crickets are always clear.

## How a page is written
```
; what stands after a semicolon is for people only
name    Hills at noon
beats   4                       ; beats in a bar
pace    1=66 7=66 8.3=54 9=66   ; beats a minute at a bar (8.3 is the third beat of bar 8), gliding between two marks
phrase  1=6 5=6 9=8             ; a phrase begins here and is this many per cent quicker and louder in its middle
wait    9=0.4                   ; seconds of holding still just before this place
loud    1=100 9=120 17=80       ; all touches in per cent, gliding. Also for one part: loud violin1 1=60 5=100
melody  1=right 9=solocello     ; who carries the melody from this bar on
shift   2                       ; everything two half tones higher
mix     harp level=-2 hall=3    ; at the desk, against the usual: level, hall, room, high in dB, place and width in %

bar 1
right     | F#4:1.5@45 A4:.5 C#5:2@52         | _:1 B4@44 A4 F#4@38      |
left      | D3:.5@34 A3@30 F#4 E4 A3 F#4 C#5 A3 | =                      |
pedal     | new:4                             | new:2 new:2              |
strings   | (D3+A3+F#4+A4:4@16-32-22          | G2+D3+B3+F#4:4@22-32-24) |
```
- **Bars.** `bar N` begins a block of lines. Every bar must be full, and all lines of a block are equally long. An empty bar or `-` is a rest, `=` the bar before again, `=5@80` bar 5 again at 80% of its touch.
- **Lines.** `right`, `inner`, `left` and `pedal` are the piano. Then `violin1`, `violin2`, `viola`, `cello`, `bass`, `solocello`, `soloviola`, `guitar`, `harp`, `celesta`. `strings` deals a chord out to the sections.
- **Notes.** `F#4:1.5/3@45` is F sharp 4, 1.5 beats until the next note, held for 3, touch 45%. What is left out stays as it was in the note before.

| written | means |
|---|---|
| `-:2` | rest of two beats |
| `_:2` | the note before goes on |
| `D4+F#4+A4:2@40` | a chord, rolled from below by itself, the note of the melody the strongest |
| `D4@25+A4@45:2` | every note with its own touch |
| `%60`, `%0` | rolled slowly, or struck at once |
| `@20-40-25` | touch at the start, in the middle and at the end (bows only) |
| `(D4:2 E4:1 F#4:3)` | under one bow, or bound by the fingers |
| `<20`, `>30` | 20 ms sooner, 30 ms later than written |
| `:1t` | a triplet |
| `'B4 C5:2` | B4 as a small note just before C5 |

The player rolls chords, lets the melody come a little early, breathes with the phrases and wavers by a few per cent. The same page always sounds exactly the same.

## Adding a piece
1. Write `assets/music/<name>.txt` and listen: `cavaria shot page:assets/music/<name>.txt out.wav`. A mistake is told with its line and bar.
2. Add it to `PAGES` in `src/audio/score.rs`, and give it its places and its five notes in `assets/data/score.ron`.
3. `cargo test --release audio` checks its level, its key and that every place has music. `cavaria shot perf` tells what it costs.
