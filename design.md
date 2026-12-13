# Snow Rescue

A small educational game about avalanche companion rescue, written in Rust with Bevy, compiled to WebAssembly and hosted on GitHub Pages.

> **Disclaimer (shown in game):** This game is an introduction, not a substitute for avalanche training. Take a certified avalanche course and practise with your own equipment.

## 1. Concept

You arrive on a slope right after an avalanche has buried one or more of your companions. Using your rescue equipment (avalanche transceiver, probe and shovel), you must locate and dig out the victims as fast as possible. The game follows the real rescue sequence:

1. **Initial response:** check for further danger, note the last-seen point, switch the transceiver to search mode.
2. **Transceiver search:** signal search, coarse search, fine search, pinpoint.
3. **Probing:** confirm the burial and measure its depth.
4. **Excavation:** dig the victim out efficiently. The scenario ends once the victim is uncovered (no first-aid phase for now).
5. **Debrief:** review your performance and learn what to improve.

## 2. Learning objectives

Every mechanic must support at least one of these. Features that don't teach anything are out of scope until the core loop works.

| # | Real-world lesson | How the game teaches it |
|---|---|---|
| L1 | Time is critical: survival drops sharply after ~15 minutes | Visible clock and survival probability that decays along the real survival curve |
| L2 | Start correctly: check for hazards, switch every transceiver to search, note the last-seen point | Initial-response step; skipping or doing it wrong costs time or causes interference |
| L3 | Look for surface clues (glove, ski, pole, body part) | Visual clues on the debris that can narrow the search area |
| L4 | The transceiver search has distinct phases, and the signal follows curved flux lines | Transceiver simulation with flux lines; phase-specific readings |
| L5 | Slow down close to the target, transceiver low to the snow | Fine search becomes unreliable if the player moves fast or holds the device high |
| L6 | Probe perpendicular to the slope, in a spiral with ~25 cm spacing | Probing grid; badly placed probes waste time |
| L7 | Shovelling is the longest phase: start downhill (~1.5 × burial depth) and dig a V-shaped conveyor | Excavation mini-game where good technique is clearly faster |
| L8 | Multiple burials need specific techniques (marking, micro-strips, three-circle method) | Advanced levels with overlapping signals |

## 3. Core gameplay loop

**Session:** a game session lasts 5–10 real minutes.

**Time scale:** game time runs faster than real time (to be tuned, starting point: 1 game minute = 10 real seconds, so ~35 game minutes of survival curve fit in ~6 real minutes) so the survival curve is felt within one session.

### 3.1 Initial response
- The player spawns at the avalanche edge with a short scene showing the last-seen point (optional at higher difficulty).
- Actions: look up for further hazards, switch transceiver to *search*, (later, see §3.5) assign companions / call emergency services.
- Mistakes (forgetting to switch to search, a companion's transceiver still transmitting) create false signals or lost time.

### 3.2 Transceiver search
Simulated as a **generic** three-antenna digital transceiver (not based on a specific brand or model) showing **distance** and **direction arrow**.

| Phase | Range (approx.) | Player behaviour | Simulation |
|---|---|---|---|
| Signal search | no signal | Walk search strips (~20–40 m wide) across the debris | No reading until within receiving range (~40–50 m; the game uses 50 m, a conservative value: Wikipedia, *Avalanche rescue*, says up to 80 m) |
| Coarse search | ~40 m → 3 m | Follow the arrow along the curved flux line | Direction follows the dipole field lines, not a straight line to the victim |
| Fine search | 3 m → pinpoint | Transceiver low to the snow, bracket in a cross pattern | Arrow disappears; only distance shown; readings sensitive to height and speed |
| Pinpoint | — | Mark the lowest reading | Marker placed on the snow |

- The transceiver model is a pure function: `(victim positions & orientations, player position & device orientation) -> reading`. It lives outside the rendering code and has unit tests.
- Readings include realistic noise and a small update delay.

### 3.3 Probing
- From the pinpoint marker, the player places probe strikes on a grid around it (spiral pattern, ~25 cm spacing).
- Each strike takes time; probing at an angle or with too much spacing can miss the victim.
- A hit gives clear feedback (sound, haptic-style camera shake, depth reading). The probe is left in place as a marker.
- Hitting the ground instead of a person gives a different feedback (teaches distinguishing hard surfaces).

### 3.4 Excavation
- The player chooses where to start digging (ideally downhill of the probe at ~1.5 × depth).
- Digging is a small rhythm/strategy mini-game: chopping blocks and moving snow aside (conveyor) is faster than lifting it out.
- Digging time scales with burial depth and snow hardness. This is where depth costs the most time.
- The phase ends when the victim is uncovered. First aid is out of scope for now.

### 3.5 Companions (later)
Not in the MVP, the player rescues alone. Later, AI companions can be added:
- **At the start:** take roles assigned by the player: call the rescue services, watch for further hazards, start the search.
- **During the search:** cover another search strip or another victim in a multiple burial.
- **Excavation:** join the shovelling in a conveyor, which makes digging faster (teaches organised group digging).
- Assigning roles well becomes part of the skill (and of the debrief).

### 3.6 Debrief
Shown after each scenario:
- Outcome: time to uncover each victim and estimated survival probability (e.g. "found at 12:40, 85% survival").
- Map overlay: player path over the transceiver flux lines, search strips, probe strikes, dig hole.
- Time spent per phase compared with a target time.
- One or two concrete tips based on mistakes (e.g. "You moved too fast in the fine search").
- Link to real avalanche-course resources.

## 4. Survival model

- Each victim has a survival probability that decreases over game time following the published avalanche survival curve (high for ~15 min, steep drop to ~30% around 35 min, slower decline afterwards).
- Values used (`src/sim/survival.rs`): 93 % at 0 min, 91 % at 18 min, 34 % at 35 min, 27 % at 90 min, 7 % at 130 min. Source: Wikipedia, *Avalanche rescue* (Swiss study of 422 buried skiers: 92 % within 15 min, 30 % after 35 min, near zero after two hours).
- Burial depth and visible body parts can modify the curve (to be decided; keep simple for the MVP).
- There is no hard "game over": the scenario ends when all victims are uncovered or a maximum time is reached. The score is based on survival outcomes.

## 5. Difficulty

Difficulty is built from the following variables:

| Variable | Easy | Hard |
|---|---|---|
| Number of victims | 1 | 2–3 |
| Burial depth | Shallow, body part visible | Deep (> 1.5 m), nothing visible |
| Time pressure (time scale) | Slow | Fast |
| Distance between victims | Far apart | Close, overlapping signals (needs marking / special techniques) |
| Debris size & roughness | Small, smooth | Large, rough (slower movement) |
| Surface clues | Several | None |
| Terrain | Open slope | Gullies, trees (terrain traps → deeper burials) |
| Interference | None | Phone or companion transceiver disturbing readings |
| Weather / visibility | Clear | Snowfall, flat light |
| Last-seen point | Shown | Unknown |

### Progression
1. **Tutorials:** one per tool (transceiver, probe, shovel), guided, no time pressure.
2. **Guided scenarios:** full rescue of one victim with hints.
3. **Scenarios:** hand-designed levels with increasing difficulty.
4. **Random mode:** procedurally generated burials using the variables above.

## 6. Controls and camera

The game must be playable in a desktop browser **and** in a phone / tablet browser.

- **Camera:** third-person, behind the player, with a toggle to a close-up of the transceiver screen.
- **Input abstraction:** gameplay reads abstract actions (move, slow, switch tool, use tool, place marker), mapped to keyboard/mouse or touch, so both are supported from the start.

| Action | Keyboard + mouse | Touch |
|---|---|---|
| Move | WASD / arrow keys | Virtual joystick / d-pad (bottom left) |
| Move slowly (fine search) | Hold Shift | LOW toggle button, or joystick pushed only slightly |
| Switch tool | 1 / 2 / 3 | Tool buttons (bottom right) |
| Probe / dig | Mouse click on the snow | Tap on the snow: probes at the nearest spot of the grid not probed yet (within 30 cm), with a closer view on touch screens |
| Place marker | M | Marker button |
| Transceiver close-up | Tab | Tap on the transceiver icon |

- UI elements sized for fingers (large buttons, nothing important under the thumbs), landscape orientation only (on phones, ask the player to rotate the device when in portrait).

## 7. Art direction

- Chunky low-poly 3D assets in a snowy mountain setting, softly lit, like a miniature model of a
  mountain seen from a fixed isometric camera:
  - Flat-shaded facets with soft lighting: a warm sun wrapped round the shapes, a blue sky
    above. No outlines.
  - **Coloured shade** (blue) to keep the white snow readable.
  - Atmosphere and detail: falling snow, sparkles on the snow, wind drifts, footprints, ski
    tracks and a soft shadow under the rescuer. (Low clouds were tried and removed for now.)
  - Small rocky cliff bands on the open slopes beside the avalanche path: snow-capped granite
    faces with fallen boulders below them.
- A small, fixed colour palette, chosen early. Victim clothing and equipment use the strongest accent colour so that surface clues stand out.
- UI: clean, hand-drawn-style transceiver screen and minimal HUD (clock, current tool).

## 8. Audio

- Transceiver beeps whose rate and pitch follow distance (like real devices).
- Distinct probe-hit sounds (person vs. ground).
- Wind ambience; avoid music during the search to keep the tension and focus on the beeps.

## 9. Technical notes

- **Engine:** Bevy, Rust.
- **Target:** `wasm32-unknown-unknown`, WebGL2 backend, hosted on GitHub Pages and built and deployed by GitHub Actions.
- **Mobile:** must run smoothly on mid-range phones: low polygon count, simple shaders, no post-processing (lighting is baked into vertex colours).
- **Download size:** keep it small (important on mobile data): low-poly assets, compressed textures/audio, `wasm-opt`, release profile tuned for size.
- **Architecture:** gameplay logic (transceiver model, survival model, probing, digging rules) kept as plain, testable Rust modules independent from rendering.
- **Terrain:** heightmap-based slope with a debris area; burial positions stored as data so scenarios can be hand-made or generated.

## 10. MVP scope

Version 0.1 contains:
- One fixed slope, one victim, no surface clues.
- Transceiver search with flux-line simulation and digital readout.
- Probing with grid and depth feedback.
- Simple excavation mini-game where depth affects time.
- Survival-curve clock.
- Debrief screen with path overlay and per-phase times.
- Keyboard/mouse and basic touch controls (virtual joystick + tool buttons).
- English only.
- Placeholder art: soft-lit low-poly (§7).

Later: AI companions, multiple victims and marking, difficulty variables, tutorials, random mode, full art pass, audio polish.

## 11. Decisions

- Session length: 5–10 real minutes.
- Transceiver: generic three-antenna digital device.
- Platforms: desktop and phone/tablet browsers.
- AI companions: later, not in the MVP.
- The scenario stops after excavation; no first aid for now.
- Language: English only for now.
- Screen orientation: landscape only.
- Content sources: Rega, Wikipedia, Suva and White Risk (see §13).

## 12. Open questions

- Exact time scale between game time and real time (start at 1 game minute = 10 real seconds and tune by playtesting).

## 13. References

The rescue content (procedures, numbers, survival curve, debrief tips) is checked against these sources:

- **Rega** (Swiss air rescue): https://www.rega.ch
- **Wikipedia**: avalanche, avalanche transceiver, avalanche rescue articles: https://en.wikipedia.org
- **Suva**: https://www.suva.ch
- **White Risk** (avalanche education platform by SLF and Suva): https://www.whiterisk.ch

When a number or a procedure is used in the game, note the source next to it in this document.
