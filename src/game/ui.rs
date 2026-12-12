//! Shared UI style and helpers.

use bevy::{ecs::observer::IntoEntityObserver, prelude::*};

use super::input::{Action, Actions};

pub const PANEL: Color = Color::srgba(0.07, 0.10, 0.20, 0.78);
pub const INK: Color = Color::srgb(0.10, 0.12, 0.22);
pub const TEXT: Color = Color::srgb(0.95, 0.96, 1.0);
pub const MUTED: Color = Color::srgb(0.70, 0.75, 0.88);
pub const ACCENT: Color = Color::srgb(1.0, 0.55, 0.15);
pub const GOOD: Color = Color::srgb(0.35, 0.85, 0.45);
pub const BAD: Color = Color::srgb(0.95, 0.35, 0.30);
pub const BUTTON: Color = Color::srgba(0.12, 0.18, 0.35, 0.90);
pub const BUTTON_ACTIVE: Color = Color::srgb(0.95, 0.50, 0.12);

pub fn text(value: impl Into<String>, size: f32, color: Color) -> impl Bundle {
    (
        Text::new(value),
        TextFont { font_size: FontSize::Px(size), ..default() },
        TextColor(color),
        Pickable::IGNORE,
    )
}

pub fn panel(node: Node) -> impl Bundle {
    (
        Node { padding: UiRect::all(px(12)), border_radius: BorderRadius::all(px(10)), ..node },
        BackgroundColor(PANEL),
        Pickable::IGNORE,
    )
}

/// A button that queues `action` when pressed (mouse or touch).
pub fn spawn_action_button(
    parent: &mut ChildSpawnerCommands,
    label: &str,
    key: &str,
    action: Action,
    marker: impl Bundle,
) {
    parent
        .spawn((
            Node {
                width: px(150),
                min_height: px(54),
                padding: UiRect::axes(px(10), px(6)),
                flex_direction: FlexDirection::Column,
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                border: UiRect::all(px(2)),
                border_radius: BorderRadius::all(px(10)),
                ..default()
            },
            BackgroundColor(BUTTON),
            BorderColor::all(Color::srgba(1.0, 1.0, 1.0, 0.25)),
            marker,
            children![text(label, 18.0, TEXT), text(key, 12.0, MUTED)],
        ))
        .observe(move |_: On<PointerPress>, mut actions: ResMut<Actions>| {
            actions.0.push(action);
        });
}

/// A button running `on_press` when pressed.
pub fn spawn_button<M>(
    parent: &mut ChildSpawnerCommands,
    label: &str,
    on_press: impl IntoEntityObserver<M>,
) {
    parent
        .spawn((
            Node {
                min_width: px(130),
                flex_shrink: 0.0,
                padding: UiRect::axes(px(22), px(12)),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                border_radius: BorderRadius::all(px(10)),
                ..default()
            },
            BackgroundColor(BUTTON_ACTIVE),
            children![text(label, 22.0, INK)],
        ))
        .observe(on_press);
}
