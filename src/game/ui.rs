//! Shared UI style and helpers.

use bevy::{ecs::observer::IntoEntityObserver, input::mouse::MouseScrollUnit, prelude::*};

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

/// A button for a scrolling list, acting on a tap: pressed and released without dragging, so
/// a swipe that starts on it scrolls the list instead. `on_tap` observes [`Tapped`].
pub fn spawn_tap_button<M>(
    parent: &mut ChildSpawnerCommands,
    label: &str,
    on_tap: impl IntoEntityObserver<M>,
) {
    let mut button = parent.spawn((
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
    ));
    tappable(&mut button);
    button.observe(on_tap);
}

/// A tap on an entity made `tappable`.
#[derive(EntityEvent)]
pub struct Tapped {
    pub entity: Entity,
}

/// How far the pointer moved since it pressed this entity, logical pixels.
#[derive(Component, Default)]
struct Tap(f32);

/// Farther than this between press and release is a drag (scrolling), not a tap, logical pixels.
const TAP_SLOP: f32 = 12.0;

/// Makes the entity trigger [`Tapped`] when pressed and released without dragging. The drag
/// still goes on to the parents: a scroll around it scrolls.
pub fn tappable(entity: &mut EntityCommands) {
    let id = entity.id();
    entity
        .insert(Tap::default())
        .observe(move |_: On<PointerPress>, mut taps: Query<&mut Tap>| {
            if let Ok(mut tap) = taps.get_mut(id) {
                tap.0 = 0.0;
            }
        })
        .observe(move |drag: On<PointerDrag>, mut taps: Query<&mut Tap>| {
            if let Ok(mut tap) = taps.get_mut(id) {
                tap.0 += drag.delta.length();
            }
        })
        .observe(move |_: On<PointerClick>, taps: Query<&Tap>, mut commands: Commands| {
            if taps.get(id).is_ok_and(|tap| tap.0 < TAP_SLOP) {
                commands.trigger(Tapped { entity: id });
            }
        });
}

pub fn plugin(app: &mut App) {
    app.add_systems(Update, update_scroll);
}

/// A column that scrolls, by drag, wheel or its bar, when it does not fit in its height
/// (on phones). Its thumb, `ScrollThumb`, names it.
#[derive(Component)]
struct Scroll;
#[derive(Component)]
struct ScrollThumb(Entity);

/// Width of the scroll bar, logical pixels; a wheel or trackpad "line", logical pixels.
const SCROLLBAR: f32 = 6.0;
const SCROLL_LINE: f32 = 28.0;

/// Spawns a column holding `content` that scrolls when it does not fit: `area` sizes it in its
/// parent, `column` lays out the content (gaps). Buttons in it should act on a tap
/// (`spawn_tap_button`, `tappable`), not on press, or a drag to scroll would press them.
pub fn spawn_scroll(
    parent: &mut ChildSpawnerCommands,
    area: Node,
    column: Node,
    content: impl FnOnce(&mut ChildSpawnerCommands),
) {
    parent
        .spawn((Node { flex_direction: FlexDirection::Column, min_height: px(0), ..area }, Pickable::IGNORE))
        .with_children(|area| {
            let scroll = area
                .spawn((
                    Node {
                        flex_direction: FlexDirection::Column,
                        min_height: px(0),
                        padding: UiRect::right(px(SCROLLBAR + 8.0)),
                        overflow: Overflow::scroll_y(),
                        ..column
                    },
                    ScrollPosition::default(),
                    Scroll,
                ))
                .with_children(content)
                .id();
            area.commands()
                .entity(scroll)
                .observe(move |drag: On<PointerDrag>, mut scrolls: Query<&mut ScrollPosition>| {
                    if let Ok(mut s) = scrolls.get_mut(scroll) {
                        s.y -= drag.delta.y;
                    }
                })
                .observe(move |wheel: On<PointerScroll>, mut scrolls: Query<&mut ScrollPosition>| {
                    let step = match wheel.unit {
                        MouseScrollUnit::Line => SCROLL_LINE,
                        MouseScrollUnit::Pixel => 1.0,
                    };
                    if let Ok(mut s) = scrolls.get_mut(scroll) {
                        s.y -= wheel.y * step;
                    }
                });
            // Along the right edge, shown only when the content does not fit.
            area.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    right: px(2),
                    top: px(0),
                    width: px(SCROLLBAR),
                    height: px(0),
                    border_radius: BorderRadius::all(px(SCROLLBAR / 2.0)),
                    ..default()
                },
                BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.45)),
                Visibility::Hidden,
                ScrollThumb(scroll),
            ))
            .observe(move |drag: On<PointerDrag>, mut scrolls: Query<(&mut ScrollPosition, &ComputedNode), With<Scroll>>| {
                // Dragging the thumb moves the content by the same fraction of its length.
                if let Ok((mut s, node)) = scrolls.get_mut(scroll) {
                    s.y += drag.delta.y * node.content_size.y / node.size.y.max(1.0);
                }
            });
        });
}

/// Keeps each scroll within its content, and sizes and places its thumb.
fn update_scroll(
    mut scrolls: Query<(&mut ScrollPosition, &ComputedNode), With<Scroll>>,
    mut thumbs: Query<(&ScrollThumb, &mut Node, &mut Visibility)>,
) {
    for (thumb, mut node, mut visibility) in &mut thumbs {
        let Ok((mut position, scroll)) = scrolls.get_mut(thumb.0) else { continue };
        // Logical pixels.
        let k = scroll.inverse_scale_factor;
        let (visible, content) = (scroll.size.y * k, scroll.content_size.y * k);
        let max = (content - visible).max(0.0);
        let y = position.y.clamp(0.0, max);
        if position.y != y {
            position.y = y;
        }
        if max < 1.0 {
            visibility.set_if_neq(Visibility::Hidden);
            continue;
        }
        visibility.set_if_neq(Visibility::Inherited);
        let length = (visible * visible / content).max(24.0);
        node.height = px(length);
        node.top = px((visible - length) * y / max);
    }
}
