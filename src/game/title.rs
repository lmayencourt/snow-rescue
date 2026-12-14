//! Title screen with the introduction and the disclaimer.

use bevy::prelude::*;

use super::{
    AppState,
    ink::Style,
    rescue::{Level, Seed},
    ui::*,
};
use crate::sim::scenario::Difficulty;

pub fn plugin(app: &mut App) {
    app.add_systems(OnEnter(AppState::Title), spawn_title)
        .add_systems(Update, (start_with_keyboard, show_style).run_if(in_state(AppState::Title)));
}

/// One of the style choices on the title screen.
#[derive(Component)]
struct StyleChoice(Style);

/// Highlights the chosen style.
fn show_style(style: Res<Style>, mut choices: Query<(&StyleChoice, &mut BackgroundColor)>) {
    for (choice, mut background) in &mut choices {
        background.set_if_neq(BackgroundColor(if choice.0 == *style { BUTTON_ACTIVE } else { BUTTON }));
    }
}

/// Starts a new scenario with a fresh seed.
pub fn start_game(time: &Time, seed: &mut Seed, next: &mut NextState<AppState>) {
    seed.0 = seed.0.wrapping_mul(6364136223846793005) ^ time.elapsed().as_nanos() as u64;
    next.set(AppState::Playing);
}

/// T starts the tutorial, 1/2/3 a scenario at that difficulty, Enter or Space the last one chosen.
fn start_with_keyboard(
    keys: Res<ButtonInput<KeyCode>>,
    time: Res<Time>,
    mut seed: ResMut<Seed>,
    mut level: ResMut<Level>,
    mut next: ResMut<NextState<AppState>>,
) {
    let keyed = [KeyCode::KeyT, KeyCode::Digit1, KeyCode::Digit2, KeyCode::Digit3]
        .into_iter()
        .zip([Difficulty::Tutorial].into_iter().chain(Difficulty::ALL))
        .find(|(key, _)| keys.just_pressed(*key));
    if let Some((_, difficulty)) = keyed {
        level.0 = difficulty;
    }
    if keyed.is_some() || keys.any_just_pressed([KeyCode::Enter, KeyCode::Space]) {
        start_game(&time, &mut seed, &mut next);
    }
}

fn spawn_title(mut commands: Commands, level: Res<Level>) {
    commands
        .spawn((
            Node {
                width: percent(100),
                height: percent(100),
                align_items: AlignItems::Center,
                padding: UiRect { left: percent(6), top: px(8), bottom: px(8), ..default() },
                ..default()
            },
            Pickable::IGNORE,
            DespawnOnExit(AppState::Title),
        ))
        .with_children(|root| {
            root.spawn(panel(Node {
                width: px(520),
                max_width: percent(90),
                max_height: percent(100),
                flex_direction: FlexDirection::Column,
                row_gap: px(10),
                padding: UiRect::all(px(20)),
                ..default()
            }))
            .with_children(|p| {
                // On short screens (phones) the introduction scrolls; the choices below it stay in view.
                spawn_scroll(p, Node { flex_shrink: 1.0, ..default() }, Node { row_gap: px(10), ..default() }, |p| {
                    p.spawn(text("SNOW RESCUE", 40.0, TEXT));
                    p.spawn(text("An avalanche companion rescue game", 18.0, ACCENT));
                    p.spawn(text(
                        "An avalanche has just buried your friend. Use your transceiver, probe and shovel \
                         to find and dig them out as fast as you can: survival chances drop quickly after \
                         15 minutes.",
                        16.0,
                        TEXT,
                    ));
                    p.spawn(text(
                        "Keyboard: W/A/S/D walk, Shift walk slowly, 1/2/3 tools, M marker, Space dig, Esc menu.\n\
                         Touch: joystick bottom left, buttons on the right (LOW: transceiver low), tap the probe grid.",
                        14.0,
                        MUTED,
                    ));
                    p.spawn(text(
                        "This game is an introduction, not a substitute for avalanche training. Take a \
                         certified avalanche course and practise with your own equipment.",
                        13.0,
                        Color::srgb(1.0, 0.8, 0.6),
                    ));
                });
                p.spawn((text("New? Start with the tutorial (T). Or choose a difficulty (1, 2, 3):", 15.0, ACCENT), Node { flex_shrink: 0.0, ..default() }));
                let keys = ["T", "1", "2", "3"];
                for (key, difficulty) in keys.into_iter().zip([Difficulty::Tutorial].into_iter().chain(Difficulty::ALL)) {
                    p.spawn((
                        Node { align_items: AlignItems::Center, column_gap: px(14), flex_shrink: 0.0, ..default() },
                        Pickable::IGNORE,
                    ))
                    .with_children(|row| {
                        // All as wide as the widest (TUTORIAL): the column stretches its button.
                        row.spawn((Node { width: px(170), flex_direction: FlexDirection::Column, flex_shrink: 0.0, ..default() }, Pickable::IGNORE)).with_children(|cell| {
                            spawn_button(
                                cell,
                                difficulty.label(),
                                move |_: On<PointerPress>,
                                      time: Res<Time>,
                                      mut seed: ResMut<Seed>,
                                      mut level: ResMut<Level>,
                                      mut next: ResMut<NextState<AppState>>| {
                                    level.0 = difficulty;
                                    start_game(&time, &mut seed, &mut next);
                                },
                            );
                        });
                        let current = if difficulty == level.0 { "  (Enter)" } else { "" };
                        row.spawn(text(format!("{key}. {}{current}", difficulty.description()), 13.0, MUTED));
                    });
                }
                // The look of the game, shown at once on the scene behind the menu.
                p.spawn((
                    Node { align_items: AlignItems::Center, column_gap: px(8), margin: UiRect::top(px(4)), flex_shrink: 0.0, ..default() },
                    Pickable::IGNORE,
                ))
                .with_children(|row| {
                    row.spawn(text("Style:", 15.0, ACCENT));
                    for choice in Style::ALL {
                        row.spawn((
                            Node { padding: UiRect::axes(px(14), px(6)), border_radius: BorderRadius::all(px(8)), ..default() },
                            BackgroundColor(BUTTON),
                            StyleChoice(choice),
                        ))
                        .with_child(text(choice.label(), 14.0, TEXT))
                        .observe(move |_: On<PointerPress>, mut style: ResMut<Style>| {
                            *style = choice;
                        });
                    }
                });
            });
        });
}
