#!/bin/sh
# Every test but the slow ones in scripts/slow-tests.txt. Those run before a release, on `main`,
# with a plain `cargo test --release`.
set -eu
cd "$(dirname "$0")/.."
set --
while read -r name; do
  [ -z "$name" ] || set -- "$@" --skip "$name"
done < scripts/slow-tests.txt
exec cargo test --release -- "$@"
