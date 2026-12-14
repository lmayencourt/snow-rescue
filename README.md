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
| Walk | W/A/S/D (or arrows) | Joystick, bottom left |
| Walk slowly, transceiver low | Shift, or the LOW button | LOW button (on/off), or push the joystick gently |
| Transceiver / probe / shovel | 1 / 2 / 3 | Buttons on the right |
| Place marker | M | MARK |
| Dig | Space | DIG |
| Probe | Click on the grid | Tap on the grid (the nearest spot not probed yet) |
| Back to the menu | Esc twice, or the MENU button | MENU (top left), twice |

The title screen also offers a choice of style: Colour (default), Ink (ink lines and hatching
over the colours) or Sketch (black and white, ink on paper).

## Code layout

- `src/sim/`: game rules without rendering, unit tested: transceiver field model, survival curve,
  probing, digging, scenario generation and debrief analysis.
- `src/game/`: Bevy plugins: world, player, input (keyboard, touch, buttons), rescue logic, HUD,
  title and debrief screens.
- `.github/workflows/pages.yml`: on each push to `main` (or by hand from the Actions tab), runs
  the tests, builds the web version with trunk and deploys it to GitHub Pages. Once per
  repository, set Settings → Pages → Source to "GitHub Actions". The game is then served at
  `https://<user>.github.io/<repository>/`.

If the native build cannot use the GPU (seen in virtual machines: "DeviceLost" errors), run it
on Mesa's software Vulkan driver, with WebGL2-level features like the web build:

```sh
VK_ICD_FILENAMES=/usr/share/vulkan/icd.d/lvp_icd.json WGPU_BACKEND=vulkan \
  WGPU_ADAPTER_NAME=llvmpipe WGPU_SETTINGS_PRIO=webgl2 cargo run
```

On machines with little memory, build with `cargo build -j 2`.

Development helper: `SNOW_RESCUE_TOUR=/some/dir cargo run` plays a scenario automatically and
saves screenshots of each step.
