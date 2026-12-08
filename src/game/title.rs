//! Title screen with the introduction and the disclaimer.

use bevy::prelude::*;

use super::{AppState, rescue::Seed, ui::*};

pub fn plugin(app: &mut App) {
    app.add_systems(OnEnter(AppState::Title), spawn_title)
        .add_systems(Update, start_with_keyboard.run_if(in_state(AppState::Title)));
}

/// Starts a new scenario with a fresh seed.
pub fn start_game(time: &Time, seed: &mut Seed, next: &mut NextState<AppState>) {
    seed.0 = seed.0.wrapping_mul(6364136223846793005) ^ time.elapsed().as_nanos() as u64;
    next.set(AppState::Playing);
}

fn start_with_keyboard(
    keys: Res<ButtonInput<KeyCode>>,
    time: Res<Time>,
    mut seed: ResMut<Seed>,
    mut next: ResMut<NextState<AppState>>,
) {
    if keys.any_just_pressed([KeyCode::Enter, KeyCode::Space]) {
        start_game(&time, &mut seed, &mut next);
    }
}

fn spawn_title(mut commands: Commands) {
    commands
        .spawn((
            Node {
                width: percent(100),
                height: percent(100),
                align_items: AlignItems::Center,
                padding: UiRect::left(percent(6)),
                ..default()
            },
            Pickable::IGNORE,
            DespawnOnExit(AppState::Title),
        ))
        .with_children(|root| {
            root.spawn(panel(Node {
                width: px(520),
                max_width: percent(90),
                flex_direction: FlexDirection::Column,
                row_gap: px(12),
                padding: UiRect::all(px(24)),
                ..default()
            }))
            .with_children(|p| {
                p.spawn(text("SNOW RESCUE", 44.0, TEXT));
                p.spawn(text("An avalanche companion rescue game", 18.0, ACCENT));
                p.spawn(text(
                    "An avalanche has just buried your friend. Use your transceiver, probe and shovel \
                     to find and dig them out as fast as you can: survival chances drop quickly after \
                     15 minutes.",
                    16.0,
                    TEXT,
                ));
                p.spawn(text(
                    "Keyboard: A/D turn, W/S walk, Shift walk slowly, 1/2/3 tools, M marker, Space dig.\n\
                     Touch: joystick bottom left, buttons on the right, tap the probe dots.",
                    14.0,
                    MUTED,
                ));
                p.spawn(text(
                    "This game is an introduction, not a substitute for avalanche training. Take a \
                     certified avalanche course and practise with your own equipment.",
                    13.0,
                    Color::srgb(1.0, 0.8, 0.6),
                ));
                p.spawn(Node { margin: UiRect::top(px(8)), ..default() })
                    .insert(Pickable::IGNORE)
                    .with_children(|row| {
                        spawn_button(
                            row,
                            "START",
                            |_: On<PointerPress>,
                             time: Res<Time>,
                             mut seed: ResMut<Seed>,
                             mut next: ResMut<NextState<AppState>>| {
                                start_game(&time, &mut seed, &mut next);
                            },
                        );
                    });
            });
        });
}
