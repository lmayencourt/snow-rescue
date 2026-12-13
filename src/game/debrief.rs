//! Debrief: a map of what happened and concrete tips (design doc §3.6).

use std::f32::consts::{FRAC_PI_2, TAU};

use bevy::{input::mouse::MouseScrollUnit, prelude::*};

use super::{
    AppState,
    camera::DEBRIEF_PANEL_WIDTH,
    rescue::{Rescue, Seed, format_minutes},
    title::start_game,
    ui::*,
};
use crate::sim::{analysis::Phase, survival, terrain};

const FLUX: Color = Color::srgb(0.45, 0.65, 1.0);
const PATH: Color = Color::srgb(1.0, 0.5, 0.1);
const MARKER: Color = Color::srgb(1.0, 0.85, 0.1);
const BLOCK: Color = Color::srgb(0.55, 0.6, 0.75);
const VICTIM: Color = Color::srgb(0.9, 0.1, 0.2);
const DIG: Color = Color::srgb(0.45, 0.25, 0.75);

/// The scrolling part of the panel (everything but the buttons), and its scroll bar thumb.
#[derive(Component)]
struct DebriefScroll;
#[derive(Component)]
struct ScrollThumb;

/// Width of the scroll bar, logical pixels; a wheel or trackpad "line", logical pixels.
const SCROLLBAR: f32 = 6.0;
const SCROLL_LINE: f32 = 28.0;

/// Flux lines of the buried transceiver, traced once when the debrief opens.
#[derive(Resource, Default)]
struct FluxLines(Vec<Vec<Vec2>>);

pub fn plugin(app: &mut App) {
    app.init_resource::<FluxLines>()
        .add_systems(OnEnter(AppState::Debrief), (trace_flux_lines, spawn_panel, gizmos_on_top))
        .add_systems(OnExit(AppState::Debrief), gizmos_normal)
        .add_systems(Update, (draw_map, keyboard, update_scroll).run_if(in_state(AppState::Debrief)));
}

fn trace_flux_lines(rescue: Res<Rescue>, mut lines: ResMut<FluxLines>) {
    let tx = rescue.transmitter();
    let center = Vec2::new(tx.position.x, tx.position.z);
    lines.0 = (0..20)
        .map(|i| {
            let a = i as f32 / 20.0 * TAU;
            let start = center + Vec2::from_angle(a) * 42.0;
            tx.trace_flux_line(start, terrain::height, 1.0)
        })
        .filter(|l| l.len() > 2)
        .collect();
}

fn gizmos_on_top(mut store: ResMut<GizmoConfigStore>) {
    let (config, _) = store.config_mut::<DefaultGizmoConfigGroup>();
    config.depth_bias = -1.0;
    config.line.width = 3.0;
}

fn gizmos_normal(mut store: ResMut<GizmoConfigStore>) {
    let (config, _) = store.config_mut::<DefaultGizmoConfigGroup>();
    config.depth_bias = 0.0;
    config.line.width = 2.0;
}

fn on_surface(p: Vec2) -> Vec3 {
    Vec3::new(p.x, terrain::height(p.x, p.y) + 0.5, p.y)
}

fn flat_circle(gizmos: &mut Gizmos, at: Vec2, radius: f32, color: Color) {
    gizmos.circle(Isometry3d::new(on_surface(at), Quat::from_rotation_x(FRAC_PI_2)), radius, color);
}

fn draw_map(mut gizmos: Gizmos, rescue: Res<Rescue>, lines: Res<FluxLines>) {
    // Debris outline.
    let corners = [
        Vec2::new(terrain::DEBRIS_MIN_X, terrain::DEBRIS_MIN_Z),
        Vec2::new(terrain::DEBRIS_MAX_X, terrain::DEBRIS_MIN_Z),
        Vec2::new(terrain::DEBRIS_MAX_X, terrain::DEBRIS_MAX_Z),
        Vec2::new(terrain::DEBRIS_MIN_X, terrain::DEBRIS_MAX_Z),
        Vec2::new(terrain::DEBRIS_MIN_X, terrain::DEBRIS_MIN_Z),
    ];
    gizmos.linestrip(corners.iter().map(|c| on_surface(*c)), Color::srgba(0.2, 0.25, 0.4, 0.6));

    for line in &lines.0 {
        gizmos.linestrip(line.iter().map(|p| on_surface(*p)), FLUX.with_alpha(0.7));
    }
    gizmos.linestrip(rescue.path.iter().map(|p| on_surface(*p)), PATH);
    flat_circle(&mut gizmos, rescue.scenario.start, 1.2, GOOD);

    // Victim, drawn as its outline.
    let body = rescue.scenario.body;
    let a = body.along * crate::sim::probe::Body::HALF_LENGTH;
    let b = body.along.perp() * crate::sim::probe::Body::HALF_WIDTH;
    let c = body.center;
    gizmos.linestrip([c + a + b, c + a - b, c - a - b, c - a + b, c + a + b].map(on_surface), VICTIM);
    flat_circle(&mut gizmos, c, 1.5, VICTIM);

    for block in &rescue.scenario.blocks {
        let c = block.corners();
        gizmos.linestrip([c[0], c[1], c[2], c[3], c[0]].map(on_surface), BLOCK);
    }
    if let Some(m) = rescue.marker {
        flat_circle(&mut gizmos, m, 0.8, MARKER);
    }
    for (p, hit) in &rescue.probes {
        flat_circle(&mut gizmos, *p, 0.25, if *hit { GOOD } else { Color::srgb(0.4, 0.4, 0.5) });
    }
    if let Some(d) = &rescue.dig {
        flat_circle(&mut gizmos, d.start, 0.6, DIG);
    }
}

fn keyboard(
    keys: Res<ButtonInput<KeyCode>>,
    time: Res<Time>,
    mut seed: ResMut<Seed>,
    mut next: ResMut<NextState<AppState>>,
) {
    if keys.just_pressed(KeyCode::Enter) {
        start_game(&time, &mut seed, &mut next);
    }
}

fn legend(parent: &mut ChildSpawnerCommands, color: Color, label: &str) {
    parent
        .spawn((Node { align_items: AlignItems::Center, column_gap: px(6), ..default() }, Pickable::IGNORE))
        .with_children(|row| {
            row.spawn((Node { width: px(12), height: px(12), ..default() }, BackgroundColor(color), Pickable::IGNORE));
            row.spawn(text(label, 12.0, MUTED));
        });
}

fn spawn_panel(mut commands: Commands, rescue: Res<Rescue>) {
    let record = &rescue.record;
    let (title, title_color, summary) = if record.rescued {
        let s = survival::survival(rescue.game_minutes);
        (
            "Victim uncovered!",
            GOOD,
            format!(
                "Found after {} (game time). Estimated survival chance: {:.0}%.",
                format_minutes(rescue.game_minutes),
                s * 100.0
            ),
        )
    } else {
        (
            "Time is up",
            BAD,
            "The victim was not uncovered in time. Look at the map and the tips, then try again.".to_string(),
        )
    };

    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                right: px(0),
                top: px(0),
                bottom: px(0),
                width: percent(DEBRIEF_PANEL_WIDTH * 100.0),
                flex_direction: FlexDirection::Column,
                padding: UiRect::all(px(18)),
                row_gap: px(10),
                ..default()
            },
            BackgroundColor(Color::srgb(0.07, 0.10, 0.20)),
            DespawnOnExit(AppState::Debrief),
        ))
        .with_children(|panel| {
            // On short screens (phones) the text scrolls, by drag or wheel; the buttons below it
            // stay in view.
            panel
                .spawn((
                    Node {
                        flex_direction: FlexDirection::Column,
                        flex_grow: 1.0,
                        min_height: px(0),
                        row_gap: px(10),
                        padding: UiRect::right(px(SCROLLBAR + 8.0)),
                        overflow: Overflow::scroll_y(),
                        ..default()
                    },
                    ScrollPosition::default(),
                    DebriefScroll,
                ))
                .observe(|drag: On<PointerDrag>, mut scroll: Query<&mut ScrollPosition, With<DebriefScroll>>| {
                    for mut s in &mut scroll {
                        s.y -= drag.delta.y;
                    }
                })
                .observe(|wheel: On<PointerScroll>, mut scroll: Query<&mut ScrollPosition, With<DebriefScroll>>| {
                    let step = match wheel.unit {
                        MouseScrollUnit::Line => SCROLL_LINE,
                        MouseScrollUnit::Pixel => 1.0,
                    };
                    for mut s in &mut scroll {
                        s.y -= wheel.y * step;
                    }
                })
                .with_children(|p| content(p, &rescue, title, title_color, summary));

            // Scroll bar along the right edge of the text, shown only when it does not fit.
            panel
                .spawn((
                    Node {
                        position_type: PositionType::Absolute,
                        right: px(10),
                        top: px(18),
                        width: px(SCROLLBAR),
                        height: px(0),
                        border_radius: BorderRadius::all(px(SCROLLBAR / 2.0)),
                        ..default()
                    },
                    BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.45)),
                    Visibility::Hidden,
                    ScrollThumb,
                ))
                .observe(|drag: On<PointerDrag>, mut scroll: Query<(&mut ScrollPosition, &ComputedNode), With<DebriefScroll>>| {
                    // Dragging the thumb moves the text by the same fraction of its length.
                    for (mut s, node) in &mut scroll {
                        let ratio = node.content_size.y / node.size.y.max(1.0);
                        s.y += drag.delta.y * ratio;
                    }
                });

            panel
                .spawn((Node { column_gap: px(12), flex_shrink: 0.0, ..default() }, Pickable::IGNORE))
                .with_children(|row| {
                    spawn_button(
                        row,
                        "PLAY AGAIN",
                        |_: On<PointerPress>,
                         time: Res<Time>,
                         mut seed: ResMut<Seed>,
                         mut next: ResMut<NextState<AppState>>| {
                            start_game(&time, &mut seed, &mut next);
                        },
                    );
                    spawn_button(row, "MENU", |_: On<PointerPress>, mut next: ResMut<NextState<AppState>>| {
                        next.set(AppState::Title);
                    });
                });
        });
}

/// Keeps the scroll within the text, and sizes and places the scroll bar thumb.
fn update_scroll(
    mut scroll: Query<(&mut ScrollPosition, &ComputedNode), With<DebriefScroll>>,
    thumb: Single<(&mut Node, &mut Visibility), With<ScrollThumb>>,
) {
    let Ok((mut position, node)) = scroll.single_mut() else { return };
    let (mut thumb, mut visibility) = thumb.into_inner();
    // Logical pixels.
    let k = node.inverse_scale_factor;
    let (visible, content) = (node.size.y * k, node.content_size.y * k);
    let max = (content - visible).max(0.0);
    let y = position.y.clamp(0.0, max);
    if position.y != y {
        position.y = y;
    }
    if max < 1.0 {
        visibility.set_if_neq(Visibility::Hidden);
        return;
    }
    visibility.set_if_neq(Visibility::Inherited);
    let length = (visible * visible / content).max(24.0);
    thumb.height = px(length);
    thumb.top = px(18.0 + (visible - length) * y / max);
}

/// The text of the debrief: result, time per phase, tips, map legend.
fn content(p: &mut ChildSpawnerCommands, rescue: &Rescue, title: &str, title_color: Color, summary: String) {
    let record = &rescue.record;
    p.spawn(text(title, 28.0, title_color));
    p.spawn(text(summary, 15.0, TEXT));
    p.spawn(text(
        format!("Difficulty: {}. Burial depth: {:.1} m", rescue.scenario.difficulty.label(), record.depth),
        14.0,
        MUTED,
    ));

    // Time per phase.
    p.spawn(text("Time per phase (game minutes)", 15.0, ACCENT));
    for phase in Phase::ALL {
        let spent = record.phase_minutes[phase.index()];
        let target = phase.target_minutes();
        let color = if spent <= target { TEXT } else { BAD };
        p.spawn((Node { justify_content: JustifyContent::SpaceBetween, ..default() }, Pickable::IGNORE))
            .with_children(|row| {
                row.spawn(text(phase.label(), 14.0, color));
                row.spawn(text(
                    format!("{}  (target {})", format_minutes(spent), format_minutes(target)),
                    14.0,
                    color,
                ));
            });
    }

    p.spawn(text("Tips", 15.0, ACCENT));
    for tip in record.tips() {
        p.spawn(text(format!("- {tip}"), 14.0, TEXT));
    }

    p.spawn(text("Map", 15.0, ACCENT));
    p.spawn((Node { flex_wrap: FlexWrap::Wrap, column_gap: px(14), row_gap: px(4), ..default() }, Pickable::IGNORE))
        .with_children(|row| {
            legend(row, PATH, "Your path");
            legend(row, FLUX, "Flux lines");
            legend(row, VICTIM, "Victim");
            legend(row, MARKER, "Marker");
            legend(row, GOOD, "Start / probe hit");
            legend(row, DIG, "Dig start");
            legend(row, BLOCK, "Snow blocks");
        });

    p.spawn(text(
        "Learn more and take a course: white-risk.ch, rega.ch, suva.ch.",
        13.0,
        MUTED,
    ));
}
