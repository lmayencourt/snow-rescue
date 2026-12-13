//! Input abstraction (design doc §6): gameplay reads [`Controls`] and [`Action`]s, which come
//! from the keyboard, on-screen buttons or the touch joystick.

use bevy::{prelude::*, window::PrimaryWindow};

use super::AppState;

/// Continuous controls.
#[derive(Resource, Default, Debug)]
pub struct Controls {
    /// Direction to walk on the screen: `x` right, `y` up. Length at most 1.
    pub axis: Vec2,
    /// Walk slowly, transceiver held close to the snow.
    pub slow: bool,
    /// The LOW button is on: walk slowly with the transceiver low until it is pressed again.
    pub hold_low: bool,
}

/// Discrete player actions.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Action {
    /// Select the transceiver (and switch it from SEND to SEARCH).
    Transceiver,
    Probe,
    Shovel,
    /// Place the pinpoint marker.
    Mark,
    /// Switch the LOW button: transceiver held low, walking slowly (for touch screens, where
    /// there is no Shift key).
    HoldLow,
    /// Start digging, then one shovel stroke.
    Dig,
    /// Probe at this horizontal position.
    ProbeAt(Vec2),
}

/// Actions waiting to be handled this frame.
#[derive(Resource, Default, Debug)]
pub struct Actions(pub Vec<Action>);

/// The virtual joystick for touch screens.
#[derive(Resource, Default, Debug)]
pub struct Joystick {
    pub touch: Option<u64>,
    pub origin: Vec2,
    pub current: Vec2,
    /// A touch has been seen: show touch controls.
    pub touch_device: bool,
}

/// Joystick radius in logical pixels.
pub const JOYSTICK_RADIUS: f32 = 60.0;
/// Below this deflection the joystick means "walk slowly".
const JOYSTICK_SLOW: f32 = 0.6;

pub fn plugin(app: &mut App) {
    app.init_resource::<Controls>()
        .init_resource::<Actions>()
        .init_resource::<Joystick>()
        .add_systems(
            PreUpdate,
            (keyboard_and_joystick, keyboard_actions)
                .after(bevy::input::InputSystems)
                .run_if(in_state(AppState::Playing)),
        )
        .add_systems(OnExit(AppState::Playing), |mut actions: ResMut<Actions>, mut controls: ResMut<Controls>| {
            actions.0.clear();
            *controls = Controls::default();
        });
}

fn keyboard_and_joystick(
    keys: Res<ButtonInput<KeyCode>>,
    touches: Res<Touches>,
    window: Single<&Window, With<PrimaryWindow>>,
    mut joystick: ResMut<Joystick>,
    mut controls: ResMut<Controls>,
) {
    let mut axis = Vec2::ZERO;
    if keys.any_pressed([KeyCode::KeyA, KeyCode::ArrowLeft]) {
        axis.x -= 1.0;
    }
    if keys.any_pressed([KeyCode::KeyD, KeyCode::ArrowRight]) {
        axis.x += 1.0;
    }
    if keys.any_pressed([KeyCode::KeyW, KeyCode::ArrowUp]) {
        axis.y += 1.0;
    }
    if keys.any_pressed([KeyCode::KeyS, KeyCode::ArrowDown]) {
        axis.y -= 1.0;
    }
    let mut slow = controls.hold_low || keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]);

    // Touch joystick: a touch that starts in the lower-left part of the screen.
    for touch in touches.iter_just_pressed() {
        joystick.touch_device = true;
        let p = touch.position();
        if joystick.touch.is_none() && p.x < window.width() * 0.4 && p.y > window.height() * 0.3 {
            joystick.touch = Some(touch.id());
            joystick.origin = p;
            joystick.current = p;
        }
    }
    if let Some(id) = joystick.touch {
        match touches.get_pressed(id) {
            Some(touch) => {
                joystick.current = touch.position();
                let delta = (joystick.current - joystick.origin) / JOYSTICK_RADIUS;
                let delta = delta.clamp_length_max(1.0);
                if delta.length() > 0.15 {
                    // Screen y points down; pushing up walks forward.
                    axis = Vec2::new(delta.x, -delta.y);
                    slow |= delta.length() < JOYSTICK_SLOW;
                }
            }
            None => joystick.touch = None,
        }
    }

    controls.axis = axis.clamp_length_max(1.0);
    controls.slow = slow;
}

fn keyboard_actions(keys: Res<ButtonInput<KeyCode>>, mut actions: ResMut<Actions>) {
    for (key, action) in [
        (KeyCode::Digit1, Action::Transceiver),
        (KeyCode::Digit2, Action::Probe),
        (KeyCode::Digit3, Action::Shovel),
        (KeyCode::KeyM, Action::Mark),
        (KeyCode::Space, Action::Dig),
    ] {
        if keys.just_pressed(key) {
            actions.0.push(action);
        }
    }
}
