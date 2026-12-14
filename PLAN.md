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
- [x] Jointed rescuer figure, animated from speed (walk, run, crouch when slow, transceiver held)
- [x] Marker is a small down arrow; transceiver screen is compact (arrow image beside mode and
      distance) so it no longer hides the rescuer
- [x] Top-down follow camera (heading-up, ~60° tilt) while playing; dig panel moved to the bottom
- [x] Faster movement: walk 3.6 m/s, debris 2.7, slow 0.8, turn 2.8 rad/s (gait retuned)
- [ ] Playtest the new speeds against the game clock (faster walking shortens the rescue time)
- [x] Probing and shovelling animations (`src/game/work.rs`): the rescuer stays visible while
      probing, waits behind the grid and steps in for each strike; shovel strokes chop, lift and
      throw to the side. Probing camera pulled back and centred on the grid; dots a bit larger
- [x] Probing on a phone (Galaxy Fold): taps land on an invisible pad over the grid and probe
      the nearest spot not yet probed (30 cm reach), with a closer probing view (4.2 m) on touch
      screens; the dev tour probes with a real pointer click. Confirmed much easier in play
- [x] LOW toggle button for the transceiver-low slow walk (phones have no Shift key)
- [x] Isometric camera: orthographic, fixed 30° view diagonally up the slope; zooms in for
      probing (6 m) and digging (8 m). Movement and the transceiver arrow in screen directions;
      the rescuer waits right of the probing grid
- [x] Soft-lit low-poly look (`src/game/look.rs`) replaces toon bands and outlines: wrapped
      warm sun, blue sky light, sun from the left of the playing view. Chunkier snowy firs, wind
      drifts on the untouched snow
- [x] Atmosphere (`weather.rs`): falling snow, twinkling sparkles (clouds removed for now). Traces
      (`traces.rs`): soft shadow under the rescuer, footprints, the group's ski tracks
- [x] Bolder look: low sun (15°), lavender-white light and deep blue shade with a wide soft
      edge; avalanche path in a gully between ridges, broad rolls on the open snow; walking
      view pulled back to 28 m (small figure on a big mountain); title pans isometrically
- [x] Debris reworked: noise-based surface (lobes, downhill flow ridges, chunks, roughness),
      thicker at the toe, wavy outline with tongues at the toe (inside the rules' area); own
      0.5 m mesh stitched to the 1 m terrain; blotchy colour; ~450 snow chunks in clusters;
      blocks only on the deposit; dig hole follows the snow surface
- [x] Dig feedback: each shovel stroke throws one snow chunk onto a mound beside and behind
      the rescuer (bigger chunks for good strokes); dig panel keeps a fixed size (row reserved
      for the stroke text); rhythm cursor turns green inside the good zone. After a probe hit
      the camera zooms closer as the rescuer nears the probe (from 9 m, full within 4 m)
- [x] Cliffs: seven small rock bands on the open slopes beside the path (`terrain::cliffs`):
      a step with a bench above it, faced with rows of snow-capped granite blocks, grey rock
      showing on the steep faces, boulders below; no trees on the faces
- [x] Shovel carried across the body while walking, blade up at head height, arms reaching out
- [x] Rounder rescuer (`figure.rs`): parts lofted from oval rings instead of boxes and plain
      capsules: shaped jacket with hem, chest stripe and collar, tapered limbs, mountain boots,
      mittens, beanie with bobble and goggles, rounded pack. Same joints and animation
- [x] Frame rate on a phone: playable on a Galaxy Fold with snowfall, sparkles and debris chunks
- [x] Shovelling arms: the top hand was buried in the jacket and its elbow stuck out behind the
      pack. New key poses (top hand at the right hip, lower hand out in front), elbows point
      down and out (`ELBOW_POLE` in `work::reach`), arm segments 0.34 m as on a real person;
      tests keep both hands in reach and in front of the body along the whole stroke
- [x] Debrief panel scrolls on short screens (drag, wheel or its scroll bar), PLAY AGAIN and
      MENU always in view
- [x] Opening: no overview any more (the menu already shows the avalanche); the camera glides
      from the menu's view down to the rescuer in 1.8 s, eased, at an even zoom pace, the
      rescuer moving straight to the middle of the screen (after the debrief, from a view of
      the whole avalanche); it starts as soon as PLAY is pressed and steps at most 1/30 s a
      frame, so a slow first frame can't make it jump; the snowfall box grows with the view so
      no flakes pop in at its edges while it glides
- [x] Arms joined to the body: round caps on the shoulder, elbow and knee joints, shoulders a
      little closer in
- [x] The rescuer's skis and poles planted upright in the snow at the end of their ski track,
      beside the start
- [x] MENU button (top left, in the clock panel) and Esc go back to the menu during a game; the
      first press turns it into QUIT? for 3 s and a second one confirms, so a stray tap doesn't
      end the rescue
- [x] The victim found in the hole is a figure like the rescuer instead of a capsule: red
      jacket, teal beanie, lying on their back on the slope, one arm up beside the head and one
      knee drawn up (`src/game/victim.rs`); the figure's parts can be built unlit, posed, and lit
      once in their final place
- [x] Style setting on the title screen (`src/game/ink.rs`, `shaders/ink.wgsl`): Colour (the
      plain baked colours, default), Ink (ink over the colours) or Sketch (black and white).
      The ink is a post-process: outlines from the depth buffer (creases, silhouettes, skyline),
      hatching in the shade, a slight hand-drawn wobble, faded into the haze. Works on WebGL2
      (main depth buffer read as a float texture, MSAA off and FXAA instead, only while inked).
      Figures and their gear mark their pixels (alpha 0.5, `look::FigureMaterial`): outlined
      just outside, finer lines inside, no hatching; snowflakes and sparkles are blended so they
      get no outlines. Sketch: ink on warm paper, colours as grey washes, the shade told by
      hatching
- [x] Probe dots in bright orange, so they read as something to tap; on desktop the dot a click
      would probe grows and turns white under the pointer
- [x] The camera zooms in (28 m to 12 m view) during the fine search with the transceiver held
      low (Shift, the LOW button or a light push of the joystick), for placing the rescuer precisely
- [x] Walking speed follows the slope: about half speed straight up the 25° slope, up to 1.2
      times faster down it
- [ ] Tune the ink styles in play (line weight, hatching density, washes); the hatching is in
      screen space (it does not move with the world)
- [ ] Tall snow blocks can hide the rescuer from the fixed camera: fade them if it
      bothers in play

## M3 — Content checks
- [x] Survival curve values checked against the sources (design.md §13); remove the TODO
- [x] Transceiver range noted with source in design.md
- [x] Probe spacing (25 cm), dig start (1.5 × depth) and the other rescue claims in the hints
      and debrief checked against Ortovox, avalanche.org, avyrescue.com and Genswein's ISSW
      papers: all supported (design.md §13)

## M4 — Web build
- [x] `wasm32-unknown-unknown` release build compiles, with Bevy's `webgl2` and `web`
      features enabled for the web target only
- [x] `trunk build --release` (trunk 0.22.2, as in CI) builds the site: wasm-opt needs the
      WebAssembly features rustc now enables by default (`data-wasm-opt-params` in index.html).
      Wasm after `wasm-opt -Oz` is 31 MB (9.8 MB gzipped)
- [x] First deploy on GitHub Pages: loads fast enough and plays on a phone (Galaxy Fold)
- [x] README up to date (software-rendering fallback, `-j 2`)

## Status
MVP feature list (design.md §10) is implemented, deployed on GitHub Pages and played on a phone.
Not yet done: tuning from more playtests (time scale, rhythm difficulty, the three levels).

## M5 — Difficulty and obstacles (design.md §5)
- [x] Easy / Normal / Hard on the title screen (buttons or 1/2/3; Enter repeats the last
      choice). Each sets burial depth, how far down the victim is, number and size of snow blocks,
      debris speed (Hard 0.8×) and clock speed (5 / 6 / 7.5 game s per real s)
- [x] Snow blocks on the debris (`src/sim/blocks.rs`): rotated boxes, kept 6 m clear of the victim
      and the start; the rescuer collides and slides along them; drawn on the debrief map
- [ ] Playtest the three levels and tune the numbers
- [ ] Hard with 2 victims (needs the rescue state to hold several victims and marks)

## M6 — Tutorial (design.md §5, Progression)
- [x] Guided rescue: TUTORIAL on the title (or T). A fixed easy burial out of range at the
      start and off to the side; no time limit. A card per step (switch to SEARCH, signal search,
      follow the arrow, slow down, transceiver low, bracket and mark, probe, spiral, shovel, where
      to dig, dig) says what to do and why, and moves on when it is done; the button to press
      pulses, and an orange ring shows where to start digging. An orange arrow on the snow
      points down the slope to the debris until the player reaches it
- [ ] Playtest the tutorial: card lengths on a phone, wording, the marker check (1.2 m)

## M7 — Probing by hand
- [x] With the probe in hand the rescuer walks slowly (0.8 m/s) and the probe key (2, or PROBE
      HERE) strikes just in front of them; they stand still during the strike. A small ring shows
      where the probe goes in. The camera stays over where probing started, following only past
      1.5 m. The spots of the spiral are shown as dots in the tutorial only (the one under the
      ring turns white); clicking or tapping the snow no longer probes
- [ ] Playtest: probe walking speed, whether the aim ring is too much help, the debrief tip on
      probe spacing (could measure the actual spacing of the strikes now)

## Later (not MVP)
Audio, AI companions, multiple victims, difficulty variables, tutorials, random mode, art pass.
