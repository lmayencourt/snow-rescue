# Snow Rescue

A small educational game about avalanche companion rescue: find a buried friend with your
transceiver, pinpoint them with the probe and dig them out, before their survival chances drop.

Made with [Bevy](https://bevyengine.org) in Rust, for desktop and mobile browsers (WebAssembly).
See [design.md](design.md) for the game design.

> This game is an introduction, not a substitute for avalanche training.

## Run

Native (development):

```sh
cargo run
```

Web, with [trunk](https://trunkrs.dev):

```sh
rustup target add wasm32-unknown-unknown
trunk serve          # http://127.0.0.1:8080
trunk build --release
```

Tests of the simulation (transceiver, survival, probing, digging):

```sh
cargo test --lib
```

## Controls

| Action | Keyboard | Touch |
|---|---|---|
| Turn / walk | A/D, W/S (or arrows) | Joystick, bottom left |
| Walk slowly, transceiver low | Shift | Push the joystick gently |
| Transceiver / probe / shovel | 1 / 2 / 3 | Buttons on the right |
| Place marker | M | MARK |
| Dig | Space | DIG |
| Probe | Click a dot | Tap a dot |

## Code layout

- `src/sim/`: game rules without rendering, unit tested: transceiver field model, survival curve,
  probing, digging, scenario generation and debrief analysis.
- `src/game/`: Bevy plugins: world, player, input (keyboard, touch, buttons), rescue logic, HUD,
  title and debrief screens.
- `.github/workflows/pages.yml`: builds the web version with trunk and deploys it to GitHub Pages.

Development helper: `SNOW_RESCUE_TOUR=/some/dir cargo run` plays a scenario automatically and
saves screenshots of each step.
