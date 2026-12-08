# MVP implementation plan

Tracks progress towards version 0.1 (design.md §10). Tick items as they land; each milestone
ends with a commit.

Build note: this machine has ~7 GB RAM and rust-analyzer builds in parallel, so run cargo with
`-j 2` (e.g. `cargo test --lib -j 2`) to avoid running out of memory.

## M0 — Baseline (existing code)
- [x] Simulation modules in `src/sim/`: terrain, transceiver dipole model, survival curve,
      probing, digging, scenario generation, debrief analysis, RNG
- [x] Bevy game in `src/game/`: world, camera, player, input (keyboard + touch), rescue logic,
      HUD, title, debrief, dev tour
- [x] Web build setup: `index.html` (trunk), GitHub Pages workflow
- [x] `cargo test --lib` passes (18 tests)
- [x] Native build compiles with no warnings
- [x] git repository initialised, baseline committed

## M1 — Playable loop verified
- [ ] Run the dev tour (`SNOW_RESCUE_TOUR=dir cargo run`) and check the screenshots of every
      step: title, signal/coarse/fine search, probing, digging, debrief
- [ ] Fix any bugs found in the loop (phase transitions, end of scenario, restart)

## M2 — Toon look (design.md §7, MVP: "toon shading; outlines if feasible")
- [ ] Toon / cel material with banded lighting and blue–violet coloured shadows
- [ ] Apply it to terrain, trees, rocks, player, markers
- [ ] Outlines (post-process or inverted hull) if they work on WebGL2; otherwise skip and note why

## M3 — Content checks
- [x] Survival curve values checked against the sources (design.md §13); remove the TODO
- [x] Transceiver range noted with source in design.md
- [ ] Probe spacing (25 cm) and dig start (1.5 × depth): not on Wikipedia; check White Risk / Suva

## M4 — Web build
- [ ] `wasm32-unknown-unknown` build compiles (`cargo build --target wasm32-unknown-unknown`)
- [ ] `trunk build --release` works if trunk is installed; note wasm size
- [ ] README up to date

## Later (not MVP)
Audio, AI companions, multiple victims, difficulty variables, tutorials, random mode, art pass.
