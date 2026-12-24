# Playing together across versions

A server and its players need not be the same version. This page says why that works, and what to
do when you change the game so that it keeps working. The code is in `src/net`, `src/sim/pack.rs`
and the `Cavaria-Server` repository.

## The idea
1. **The server rules.** It steps the world, players send controls and wishes and show what comes
   back. New rules in the simulation need no new game on the other side.
2. **The server brings its tables.** Tiles, items, recipes and creatures travel as numbers. A
   player whose tables differ from the server's gets the server's on joining (`sim::pack`) and
   plays by them. What the game has no picture for is drawn as a plain block of its colour.
3. **What is not known is passed over.** One effect, creature, errand, extra or message of a later
   version costs itself and nothing else.
4. **A number for what is left.** `PROTOCOL` says which language a side speaks best and `OLDEST`
   the oldest it still speaks. Two sides play together when each one's protocol is at least the
   other's oldest.

## What you change, and what it needs

| Change | What to do |
|---|---|
| A rule, a number in `assets/data`, art, sound, interface | Nothing |
| A new tile, item, recipe or creature | Add it at the end of its list |
| A new `Fx`, `Sfx`, `Cmd`, `Task`, `Buff` or other choice | Add it at the end of its list |
| New state in `Ext` | `#[serde(default)]`, as for saves |
| Something new in a message | A new number in its `more`, never a new field |
| A new kind of message | Add it at the end of `Up` or `Down`, and raise `DOWN_KINDS` |
| The shape of a message that exists | Raise `PROTOCOL`. Raise `OLDEST` too if the old shape is no longer understood |

Never take away or reorder a tile, an item or a choice in a list. Raising `OLDEST` shuts out
everybody who has not updated, so do it rarely and say it in the release notes.

An older server passes over a command it does not know, so a new button does nothing there.

## Before joining
The list of servers asks each one how it is doing (`Up::Status`). The answer has its version, its
protocol and its oldest one, so the list shows who can join whom, and who has to update.

## How it is checked
- `net::wire` and `net` tests: messages with things of a later version in them.
- `tests/other_tables.rs`: this game with the tables of a later one, pictures and all.
- `Cavaria-Server/tests/versions.rs`: today's game on a server of tomorrow.
- `Cavaria-Server/scripts/versions.sh`: the new server with the players of the last releases, and
  the new players on their servers. CI and every release run it.
- The CI of this repository runs the tests of the server against every change.

## Releases
Release the game. The server follows by itself: its Release workflow looks for a new game release
three times an hour, builds the server on its `main` against it, tries it, and publishes it on
GitHub and Docker Hub. Servers installed with `install.sh` then move on by themselves while nobody
plays.

If the server needs a change for a game release, bring that to its `main` first.

To have it start at once, give this repository a secret `SERVER_TOKEN`: a fine-grained token for
`Cavaria-Server` with "Actions: Read and write".
