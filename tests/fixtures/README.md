# Test saves

Real worlds written by an early build (seed 17), kept to prove that later builds still open them.

- `v0.1.0-two-seals.cav`: day 3, two seals broken, home regions in memory and three far ones folded.
- `v0.1.0-ended.cav`: the same world after the last seal, when that still ended the story.

The `.txt` beside each notes the day, the seals, the layers and a hash of every region's tiles,
walls and liquids, taken by the build that wrote it. Never regenerate them with a newer build.

`v0.1.0-land.txt` holds hashes of regions that build had not made yet, for three seeds: the generator
still has to make the same ground for old worlds, or new land would not meet the old.

`generator-1-land.txt` holds a hash and the number of places of 34 regions in three worlds as
generator 1 makes them (`worldgen::GENERATOR`): home, every country, the sky, all layers and far
down. `land_of_this_generator_never_changes` compares with it, because far land in a save leans on
the seed making the same ground again. v0.2.0 was released with this generator, so the file never
changes again, like the files above. Different ground needs a new generator number and a file of its
own, written once with:

    WRITE_LAND=1 cargo test --release --lib land_of_this_generator
