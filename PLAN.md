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
- [x] Run the dev tour (`SNOW_RESCUE_TOUR=dir cargo run`) and check the screenshots of every
      step: title, signal/coarse/fine search, probing, digging, debrief
- [x] Fix bugs found in the loop: HUD crashed on entering a scenario (duplicate
      `BackgroundColor`); player hid the probing grid and the dig hole; debrief panel
      translucent and its bullet glyph missing from the font
- Note: this VM's GPU (Virtio-GPU Venus) loses the Vulkan device and its GL surface has no
  present modes. The game runs on Mesa's software Vulkan instead, see README.

## M2 — Toon look (design.md §7, MVP: "toon shading; outlines if feasible")
- [x] Toon / cel shading with three bands and blue–violet shade, baked into vertex colours of
      unlit flat-shaded meshes (`src/game/toon.rs`); no custom shader (Bevy 0.20 shaders are
      WESL), so it works the same on WebGL2 and phones. Tonemapping off to keep the palette.
- [x] Applied to terrain, trees, rocks, peaks, player, hole, snow pile, victim
- [x] Outlines with inverted hulls on trees, rocks, player and victim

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
