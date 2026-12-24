# Cavaria

A 2D mining and colony game in Rust (wgpu, winit). The multiplayer server lives in a separate repo, `../Cavaria-Server`.

## Commits
- Use [Conventional Commits](https://www.conventionalcommits.org): `type(scope): short subject`.
- Types: `feat`, `fix`, `perf`, `refactor`, `docs`, `test`, `build`, `ci`, `chore`, `style`.
- Keep it simple. A short subject in lower case with no full stop. Add a body of 1 to 3 lines only when it helps.
- Examples: `feat(kin): craft a missing axe`, `fix(menu): stop the seed hint blinking`, `docs(readme): add screenshots`.
- The owner pushes to GitHub. Do not push.
- Work on `dev`. `main` holds released code. Releases and version numbers come only from the Release workflow in GitHub Actions (alpha, beta, stable). Do not make release tags by hand.
- Every release has notes. Before running Release, write short player-facing highlights in `docs/releases/<tag>.md`. The workflow adds every change from the commit subjects (`scripts/release-notes.py`).

## Before every commit
- `cargo fmt`
- `cargo clippy --all-targets --release -- -D warnings` must be clean. The lint rules are in `Cargo.toml` (`clippy::pedantic` on, with a few allows and their reasons). Fix the code instead of adding new allows. A new allow needs a one-line reason.
- `sh scripts/quick-tests.sh` must pass. The slow tests (`scripts/slow-tests.txt`) run only before a release: `cargo test --release`, and CI on `main`, must be green before the Release workflow is run.
- Run cargo with `nice -n 15` and one job at a time. Do not use all the CPU.

## Rules
- Do not break saves. Never change the postcard layout of `Game`, `Player`, `Kin` or `World`. Put new saved state in `Ext` (`src/sim/colony.rs`) with `#[serde(default)]`.
- Do not shut out players of other versions. New tiles, items, recipes, creatures, effects and commands go at the end of their lists. Read `docs/NETWORK.md` before touching `src/net`.
- Game data lives in `assets/data/*.ron`. Prefer data over code.
- Check visuals with the headless shot tool: `cavaria shot <scenario> out.png <seed> 1280x720`, with `CAVARIA_DATA` pointing at a scratch folder. Never write to the real save folder.
- Player-facing text (README, site, in-game) is short and plain. No em dashes, no semicolons, no flowery lines.
- Record why in `docs/DECISIONS.md`. No CHANGELOG until the first release.
