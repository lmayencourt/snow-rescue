//! In-game HUD: clock and survival, hints, transceiver screen, tool buttons, digging
//! mini-game, the touch joystick and the button back to the menu.

use bevy::{
    asset::RenderAssetUsages,
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};

use super::{
    AppState,
    input::{Action, Controls, Joystick, JOYSTICK_RADIUS},
    player::Player,
    rescue::{Rescue, Tool, format_minutes},
    tutorial::{Target, Tutorial},
    ui::*,
};
use crate::sim::{analysis::Phase, dig};

pub fn plugin(app: &mut App) {
    app.add_systems(OnEnter(AppState::Playing), spawn_hud.after(super::rescue::setup))
        .add_systems(
            Update,
            (
                update_status,
                update_hint,
                update_transceiver_screen,
                update_tools,
                point_out_button,
                update_dig_panel,
                update_joystick,
                update_menu_button,
            )
                .after(super::rescue::Systems)
                .after(super::tutorial::Advance)
                .run_if(in_state(AppState::Playing)),
        );
}

#[derive(Component)]
struct ClockText;
#[derive(Component)]
struct SurvivalText;
#[derive(Component)]
struct SurvivalFill;
#[derive(Component)]
struct PhaseText;
#[derive(Component)]
struct HintText;
/// Title line of the hint panel, shown for the tutorial's cards.
#[derive(Component)]
struct HintTitle;
#[derive(Component)]
struct MessageBox;
#[derive(Component)]
struct MessageText;
#[derive(Component)]
struct TransceiverScreen;
#[derive(Component)]
struct ModeText;
#[derive(Component)]
struct DistanceText;
#[derive(Component)]
struct Arrow;
#[derive(Component)]
struct Pulse;
#[derive(Component)]
struct ToolButton(Tool);
#[derive(Component)]
struct MarkButton;
#[derive(Component)]
struct LowButton;
#[derive(Component)]
struct DigButton;
#[derive(Component)]
struct DigPanel;
#[derive(Component)]
struct DigProgress;
#[derive(Component)]
struct DigCursor;
#[derive(Component)]
struct DigFeedback;
#[derive(Component)]
struct JoystickBase;
#[derive(Component)]
struct JoystickKnob;
/// The button back to the menu, and the seconds left to press it again to confirm (0 when it
/// waits for a first press).
#[derive(Component, Default)]
struct MenuButton {
    armed: f32,
}
#[derive(Component)]
struct MenuButtonText;

/// How long the menu button waits for the confirming second press.
const MENU_CONFIRM_SECONDS: f32 = 3.0;

const SCREEN_GREEN: Color = Color::srgb(0.78, 0.86, 0.70);

fn full_screen() -> impl Bundle {
    (
        Node { width: percent(100), height: percent(100), position_type: PositionType::Absolute, ..default() },
        Pickable::IGNORE,
        DespawnOnExit(AppState::Playing),
    )
}

fn spawn_hud(mut commands: Commands, mut images: ResMut<Assets<Image>>) {
    let arrow = images.add(arrow_image());
    commands.spawn(full_screen()).with_children(|root| {
        // Top left: clock and survival.
        root.spawn(panel(Node {
            position_type: PositionType::Absolute,
            left: px(12),
            top: px(12),
            width: px(230),
            flex_direction: FlexDirection::Column,
            row_gap: px(4),
            ..default()
        }))
        .with_children(|p| {
            // Label, and the button back to the menu on the right.
            p.spawn((
                Node { justify_content: JustifyContent::SpaceBetween, align_items: AlignItems::Center, ..default() },
                Pickable::IGNORE,
            ))
            .with_children(|row| {
                row.spawn(text("Time since avalanche", 12.0, MUTED));
                row.spawn((
                    Node {
                        padding: UiRect::axes(px(10), px(4)),
                        border: UiRect::all(px(1)),
                        border_radius: BorderRadius::all(px(6)),
                        ..default()
                    },
                    BackgroundColor(BUTTON),
                    BorderColor::all(Color::srgba(1.0, 1.0, 1.0, 0.25)),
                    MenuButton::default(),
                ))
                .with_child((text("MENU", 12.0, TEXT), MenuButtonText))
                .observe(|_: On<PointerPress>, button: Single<&mut MenuButton>, next: ResMut<NextState<AppState>>| {
                    press_menu(button.into_inner(), next);
                });
            });
            p.spawn((text("00:00", 30.0, TEXT), ClockText));
            p.spawn((text("Survival chance 93%", 14.0, TEXT), SurvivalText));
            p.spawn((
                Node { width: percent(100), height: px(8), border_radius: BorderRadius::all(px(4)), ..default() },
                BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.15)),
                Pickable::IGNORE,
            ))
            .with_child((
                Node { width: percent(93), height: percent(100), border_radius: BorderRadius::all(px(4)), ..default() },
                BackgroundColor(GOOD),
                Pickable::IGNORE,
                SurvivalFill,
            ));
            p.spawn((text("", 13.0, ACCENT), PhaseText));
        });

        // Top centre: hint and messages.
        root.spawn((
            Node {
                position_type: PositionType::Absolute,
                left: px(260),
                right: px(180),
                top: px(12),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                row_gap: px(8),
                ..default()
            },
            Pickable::IGNORE,
        ))
        .with_children(|c| {
            c.spawn(panel(Node { max_width: px(620), flex_direction: FlexDirection::Column, row_gap: px(4), ..default() }))
                .with_children(|p| {
                    p.spawn((text("", 15.0, ACCENT), Node { display: Display::None, ..default() }, HintTitle));
                    p.spawn((text("", 16.0, TEXT), HintText));
                });
            // `panel` already has a background: override it after spawning (a bundle may not
            // contain the same component twice).
            c.spawn((panel(Node { max_width: px(620), ..default() }), MessageBox))
                .insert(BackgroundColor(Color::srgba(0.95, 0.5, 0.12, 0.92)))
                .with_child((text("", 16.0, INK), MessageText));
        });

        // Right: tool buttons.
        root.spawn((
            Node {
                position_type: PositionType::Absolute,
                right: px(12),
                top: px(12),
                bottom: px(12),
                flex_direction: FlexDirection::Column,
                justify_content: JustifyContent::Center,
                row_gap: px(10),
                ..default()
            },
            Pickable::IGNORE,
        ))
        .with_children(|c| {
            spawn_action_button(c, "TRANSCEIVER", "1", Action::Transceiver, ToolButton(Tool::Transceiver));
            spawn_action_button(c, "PROBE", "2", Action::Probe, ToolButton(Tool::Probe));
            spawn_action_button(c, "SHOVEL", "3", Action::Shovel, ToolButton(Tool::Shovel));
            spawn_action_button(c, "LOW", "Shift", Action::HoldLow, LowButton);
            spawn_action_button(c, "MARK", "M", Action::Mark, MarkButton);
            spawn_action_button(c, "DIG", "Space", Action::Dig, DigButton);
        });

        // Bottom centre: transceiver screen, kept low and compact so the rescuer stays visible.
        root.spawn((
            Node {
                position_type: PositionType::Absolute,
                bottom: px(10),
                left: percent(50),
                width: px(170),
                margin: UiRect::left(px(-85)),
                align_items: AlignItems::Center,
                padding: UiRect::axes(px(8), px(5)),
                column_gap: px(8),
                border: UiRect::all(px(4)),
                border_radius: BorderRadius::all(px(12)),
                ..default()
            },
            BackgroundColor(SCREEN_GREEN),
            BorderColor::all(Color::srgb(0.95, 0.45, 0.1)),
            Pickable::IGNORE,
            TransceiverScreen,
        ))
        .with_children(|s| {
            // Arrow pointing up when the signal is straight ahead, rotated as a whole.
            s.spawn((
                Node { width: px(52), height: px(52), flex_shrink: 0.0, ..default() },
                ImageNode::new(arrow).with_color(INK),
                Pickable::IGNORE,
                Arrow,
            ));
            s.spawn((
                Node { flex_direction: FlexDirection::Column, flex_grow: 1.0, row_gap: px(2), ..default() },
                Pickable::IGNORE,
            ))
            .with_children(|col| {
                col.spawn((
                    Node { width: percent(100), justify_content: JustifyContent::SpaceBetween, align_items: AlignItems::Center, ..default() },
                    Pickable::IGNORE,
                ))
                .with_children(|row| {
                    row.spawn((text("SEND", 12.0, INK), ModeText));
                    row.spawn((
                        Node { width: px(10), height: px(10), border_radius: BorderRadius::all(px(5)), ..default() },
                        BackgroundColor(INK),
                        Pickable::IGNORE,
                        Pulse,
                    ));
                });
                col.spawn((text("--", 24.0, INK), DistanceText));
            });
        });

        // Digging mini-game.
        root.spawn((
            panel(Node {
                position_type: PositionType::Absolute,
                // Where the transceiver screen is, hidden while digging: keeps the hole visible.
                bottom: px(12),
                left: percent(50),
                width: px(340),
                margin: UiRect::left(px(-170)),
                flex_direction: FlexDirection::Column,
                row_gap: px(6),
                ..default()
            }),
            DigPanel,
        ))
        .with_children(|p| {
            p.spawn(text("Snow moved", 12.0, MUTED));
            p.spawn((
                Node { width: percent(100), height: px(12), border_radius: BorderRadius::all(px(6)), ..default() },
                BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.15)),
                Pickable::IGNORE,
            ))
            .with_child((
                Node { width: percent(0), height: percent(100), border_radius: BorderRadius::all(px(6)), ..default() },
                BackgroundColor(Color::srgb(0.55, 0.75, 1.0)),
                Pickable::IGNORE,
                DigProgress,
            ));
            p.spawn(text("Rhythm: press DIG in the green zone", 12.0, MUTED));
            let zone = dig::rhythm::GOOD_HALF_WIDTH * 100.0;
            p.spawn((
                Node { width: percent(100), height: px(26), border_radius: BorderRadius::all(px(6)), ..default() },
                BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.12)),
                Pickable::IGNORE,
            ))
            .with_children(|bar| {
                bar.spawn((
                    Node {
                        position_type: PositionType::Absolute,
                        left: percent(50.0 - zone),
                        width: percent(2.0 * zone),
                        height: percent(100),
                        ..default()
                    },
                    BackgroundColor(GOOD.with_alpha(0.45)),
                    Pickable::IGNORE,
                ));
                bar.spawn((
                    Node { position_type: PositionType::Absolute, left: percent(0), width: px(8), height: percent(100), ..default() },
                    BackgroundColor(TEXT),
                    Pickable::IGNORE,
                    DigCursor,
                ));
            });
            // Room for the feedback is always kept, so the panel never changes size.
            p.spawn((Node { height: px(22), align_items: AlignItems::Center, ..default() }, Pickable::IGNORE))
                .with_child((text("", 16.0, TEXT), DigFeedback));
        });

        // Touch joystick.
        root.spawn((
            Node {
                position_type: PositionType::Absolute,
                width: px(2.0 * JOYSTICK_RADIUS),
                height: px(2.0 * JOYSTICK_RADIUS),
                border: UiRect::all(px(3)),
                border_radius: BorderRadius::all(px(JOYSTICK_RADIUS)),
                ..default()
            },
            BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.15)),
            BorderColor::all(Color::srgba(1.0, 1.0, 1.0, 0.6)),
            Pickable::IGNORE,
            JoystickBase,
        ));
        root.spawn((
            Node {
                position_type: PositionType::Absolute,
                width: px(50),
                height: px(50),
                border_radius: BorderRadius::all(px(25)),
                ..default()
            },
            BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.7)),
            Pickable::IGNORE,
            JoystickKnob,
        ));
    });
}

/// A first press asks to confirm; a second one within a few seconds goes back to the menu,
/// so a stray tap does not end the rescue.
fn press_menu(mut button: Mut<MenuButton>, mut next: ResMut<NextState<AppState>>) {
    if button.armed > 0.0 {
        next.set(AppState::Title);
    } else {
        button.armed = MENU_CONFIRM_SECONDS;
    }
}

/// Esc works like the menu button; the button shows when it waits for the confirming press.
fn update_menu_button(
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    next: ResMut<NextState<AppState>>,
    button: Single<(&mut MenuButton, &mut BackgroundColor)>,
    mut label: Single<(&mut Text, &mut TextColor), With<MenuButtonText>>,
) {
    let (mut button, mut background) = button.into_inner();
    button.armed = (button.armed - time.delta_secs()).max(0.0);
    if keys.just_pressed(KeyCode::Escape) {
        press_menu(button.reborrow(), next);
    }
    let armed = button.armed > 0.0;
    let (text, color) = if armed { ("QUIT?", INK) } else { ("MENU", TEXT) };
    if label.0.0 != text {
        label.0.0 = text.into();
        label.1.0 = color;
    }
    background.0 = if armed { BUTTON_ACTIVE } else { BUTTON };
}

fn update_status(
    rescue: Res<Rescue>,
    mut texts: ParamSet<(
        Single<&mut Text, With<ClockText>>,
        Single<&mut Text, With<SurvivalText>>,
        Single<&mut Text, With<PhaseText>>,
        Single<&mut Text, With<MessageText>>,
    )>,
    mut fill: Single<(&mut Node, &mut BackgroundColor), With<SurvivalFill>>,
    mut message_box: Single<&mut Node, (With<MessageBox>, Without<SurvivalFill>)>,
) {
    let survival = rescue.survival();
    texts.p0().0 = format_minutes(rescue.game_minutes);
    texts.p1().0 = format!("Survival chance {:.0}%", survival * 100.0);
    texts.p2().0 = format!("Phase: {}", rescue.phase.label());
    fill.0.width = percent(survival * 100.0);
    fill.1.0 = if survival > 0.8 {
        GOOD
    } else if survival > 0.5 {
        ACCENT
    } else {
        BAD
    };
    match &rescue.message {
        Some((m, _)) => {
            texts.p3().0 = m.clone();
            message_box.display = Display::Flex;
        }
        None => message_box.display = Display::None,
    }
}

fn hint(rescue: &Rescue) -> String {
    let depth = rescue.scenario.body.depth;
    if !rescue.searching {
        return "Your friend has been buried! First check that no more snow can come down, then switch \
                your transceiver to SEARCH: press 1 or tap TRANSCEIVER."
            .into();
    }
    if rescue.dig.is_some() {
        return "Press DIG when the cursor is in the green zone. Move the snow aside, don't lift it out.".into();
    }
    match rescue.tool {
        Tool::Probe if rescue.probe_hit.is_some() => "Probe hit! Leave it in place and take the SHOVEL (3).".into(),
        Tool::Probe => "Walk slowly around the marker and probe (2, or PROBE HERE) where the ring is: at right \
                        angles to the slope, in a spiral from the centre outwards, 25 cm apart. Back to the \
                        transceiver: 1."
            .into(),
        Tool::Shovel => format!(
            "Burial depth {depth:.1} m: start digging about {:.1} m downhill of the probe (1.5 x depth). \
             Walk there, then press DIG.",
            dig::ideal_start_distance(depth)
        ),
        Tool::Transceiver if rescue.probe_hit.is_some() => "Take the SHOVEL (3) and dig.".into(),
        Tool::Transceiver => match rescue.phase {
            Phase::Start | Phase::SignalSearch => "No signal yet. Walk across the debris in strips about 40 m apart until \
                 a reading appears. Walk with W/A/S/D (or the joystick)."
                .into(),
            Phase::CoarseSearch => "Signal! Walk the way the arrow points. It follows a curved flux line, not \
                 a straight line."
                .into(),
            _ if rescue.marker.is_some() => "Marker placed. Take the PROBE (2) and probe around it.".into(),
            _ => "Under 3 m: bring the transceiver low to the snow and walk slowly (hold Shift, or tap LOW). \
                  Find the lowest reading, then place a MARKER (M)."
                .into(),
        },
    }
}

/// The hint for the phase, or the tutorial's card.
fn update_hint(
    rescue: Res<Rescue>,
    tutorial: Option<Res<Tutorial>>,
    mut hint_text: Single<&mut Text, (With<HintText>, Without<HintTitle>)>,
    title: Single<(&mut Text, &mut Node), With<HintTitle>>,
) {
    let card = tutorial.and_then(|t| t.card(&rescue));
    let (mut title_text, mut title_node) = title.into_inner();
    let (t, h) = match card {
        Some((t, h)) => (Some(t), h),
        None => (None, hint(&rescue)),
    };
    title_node.display = if t.is_some() { Display::Flex } else { Display::None };
    if let Some(t) = t
        && title_text.0 != t
    {
        title_text.0 = t;
    }
    if hint_text.0 != h {
        hint_text.0 = h;
    }
}

/// An action button's border, and which button it is.
type ActionButton = (&'static mut BorderColor, &'static mut Node, Option<&'static ToolButton>, Has<LowButton>, Has<MarkButton>, Has<DigButton>);

/// In the tutorial, the button to press next pulses.
#[allow(clippy::type_complexity)]
fn point_out_button(
    time: Res<Time>,
    rescue: Res<Rescue>,
    tutorial: Option<Res<Tutorial>>,
    player: Single<&Transform, With<Player>>,
    mut buttons: Query<ActionButton, Or<(With<ToolButton>, With<LowButton>, With<MarkButton>, With<DigButton>)>>,
) {
    let at = Vec2::new(player.translation.x, player.translation.z);
    let target = tutorial.and_then(|t| t.target(&rescue, at));
    let glow = 0.5 + 0.5 * (time.elapsed_secs() * 6.0).sin();
    for (mut border, mut node, tool, low, mark, dig) in &mut buttons {
        let this = match (tool, low, mark, dig) {
            (Some(t), ..) => Some(Target::Tool(t.0)),
            (_, true, _, _) => Some(Target::Low),
            (_, _, true, _) => Some(Target::Mark),
            (_, _, _, true) => Some(Target::Dig),
            _ => None,
        };
        let pointed = this.is_some() && this == target;
        let color = if pointed { Color::srgb(1.0, 0.85, 0.2).with_alpha(0.35 + 0.65 * glow) } else { Color::srgba(1.0, 1.0, 1.0, 0.25) };
        border.set_if_neq(BorderColor::all(color));
        let width = px(if pointed { 4 } else { 2 });
        if node.border.left != width {
            node.border = UiRect::all(width);
        }
    }
}

/// A white arrow pointing up (tinted by the `ImageNode`), with a triangular head and a shaft,
/// supersampled for smooth edges.
fn arrow_image() -> Image {
    const SIZE: u32 = 64;
    const SAMPLES: u32 = 4;
    let inside = |x: f32, y: f32| {
        // x from -1 (left) to 1, y from -1 (top) to 1.
        let head = (-0.95..=0.05).contains(&y) && x.abs() <= 0.8 * (y + 0.95);
        let shaft = (0.0..=0.95).contains(&y) && x.abs() <= 0.24;
        head || shaft
    };
    let mut data = Vec::with_capacity((SIZE * SIZE * 4) as usize);
    for py in 0..SIZE {
        for px in 0..SIZE {
            let mut hits = 0;
            for sy in 0..SAMPLES {
                for sx in 0..SAMPLES {
                    let to_unit = |p: u32, s: u32| ((p * SAMPLES + s) as f32 + 0.5) / (SIZE * SAMPLES) as f32 * 2.0 - 1.0;
                    if inside(to_unit(px, sx), to_unit(py, sy)) {
                        hits += 1;
                    }
                }
            }
            let alpha = (hits * 255 / (SAMPLES * SAMPLES)) as u8;
            data.extend_from_slice(&[255, 255, 255, alpha]);
        }
    }
    Image::new(
        Extent3d { width: SIZE, height: SIZE, depth_or_array_layers: 1 },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    )
}

fn update_transceiver_screen(
    time: Res<Time>,
    rescue: Res<Rescue>,
    mut screen: Single<&mut Node, With<TransceiverScreen>>,
    mut texts: ParamSet<(Single<&mut Text, With<ModeText>>, Single<&mut Text, With<DistanceText>>)>,
    arrow: Single<(&mut UiTransform, &mut Visibility), With<Arrow>>,
    mut pulse: Single<&mut BackgroundColor, With<Pulse>>,
    mut beep: Local<f32>,
) {
    screen.display = if rescue.tool == Tool::Transceiver && rescue.dig.is_none() { Display::Flex } else { Display::None };
    let (mut arrow_transform, mut arrow_visibility) = arrow.into_inner();
    *arrow_visibility = Visibility::Hidden;
    pulse.0 = INK.with_alpha(0.1);

    if !rescue.searching {
        texts.p0().0 = "SEND".into();
        texts.p1().0 = "SEND".into();
        return;
    }
    let Some(reading) = rescue.reading else {
        texts.p0().0 = "SEARCH".into();
        texts.p1().0 = "--".into();
        return;
    };
    texts.p0().0 = if reading.direction.is_some() { "SEARCH".into() } else { "FINE".into() };
    texts.p1().0 = if reading.distance >= 10.0 {
        format!("{:.0} m", reading.distance)
    } else {
        format!("{:.1} m", reading.distance)
    };
    if let Some(dir) = reading.direction {
        // The way to walk on the screen, like the controls (a real device points relative to
        // where it is held; here the rescuer always faces where they walk).
        arrow_transform.rotation = Rot2::radians(super::camera::screen_angle(dir));
        *arrow_visibility = Visibility::Inherited;
    }
    // Visual "beep": faster when closer.
    let period = (reading.distance / 12.0).clamp(0.15, 1.2);
    *beep += time.delta_secs();
    if *beep > period {
        *beep = 0.0;
    }
    if *beep < 0.08 {
        pulse.0 = Color::srgb(0.85, 0.1, 0.1);
    }
}

#[allow(clippy::type_complexity)]
fn update_tools(
    rescue: Res<Rescue>,
    controls: Res<Controls>,
    low: Single<(&mut Node, &mut BackgroundColor), (With<LowButton>, Without<ToolButton>, Without<MarkButton>, Without<DigButton>)>,
    mut tools: Query<(&ToolButton, &mut BackgroundColor, &mut Node, &Children)>,
    mut mark: Single<&mut Node, (With<MarkButton>, Without<ToolButton>)>,
    dig_button: Single<(&mut Node, &Children), (With<DigButton>, Without<ToolButton>, Without<MarkButton>)>,
    mut texts: Query<&mut Text>,
) {
    for (tool, mut color, mut node, children) in &mut tools {
        color.0 = if tool.0 == rescue.tool { BUTTON_ACTIVE } else { BUTTON };
        // With the probe in hand, its button strikes.
        if tool.0 == Tool::Probe
            && let Some(&label) = children.first()
            && let Ok(mut text) = texts.get_mut(label)
        {
            let want = if rescue.tool == Tool::Probe { "PROBE HERE" } else { "PROBE" };
            if text.0 != want {
                text.0 = want.into();
            }
        }
        // Shovel only once the victim has been located with the probe.
        if tool.0 == Tool::Shovel {
            node.display = if rescue.probe_hit.is_some() { Display::Flex } else { Display::None };
        }
    }
    let searching = rescue.searching && rescue.tool == Tool::Transceiver;
    mark.display = if searching { Display::Flex } else { Display::None };
    // Lit while the transceiver is low, whichever way (button, Shift or a gentle joystick).
    let (mut node, mut color) = low.into_inner();
    node.display = if searching { Display::Flex } else { Display::None };
    color.0 = if controls.slow { BUTTON_ACTIVE } else { BUTTON };
    let (mut node, children) = dig_button.into_inner();
    node.display = if rescue.tool == Tool::Shovel { Display::Flex } else { Display::None };
    if let Some(&label) = children.first()
        && let Ok(mut text) = texts.get_mut(label)
    {
        let want = if rescue.dig.is_some() { "DIG" } else { "DIG HERE" };
        if text.0 != want {
            text.0 = want.into();
        }
    }
}

fn update_dig_panel(
    rescue: Res<Rescue>,
    mut panel: Single<&mut Node, With<DigPanel>>,
    mut progress: Single<&mut Node, (With<DigProgress>, Without<DigPanel>)>,
    cursor: Single<(&mut Node, &mut BackgroundColor), (With<DigCursor>, Without<DigPanel>, Without<DigProgress>)>,
    feedback: Single<(&mut Text, &mut TextColor), With<DigFeedback>>,
) {
    let Some(d) = &rescue.dig else {
        panel.display = Display::None;
        return;
    };
    panel.display = Display::Flex;
    progress.width = percent(d.progress() * 100.0);
    // The cursor turns a vivid green while it is in the good zone: the moment to press DIG. The
    // zone stays dim, so the cursor stands out on it.
    let at = dig::rhythm::cursor(d.elapsed);
    let good = dig::rhythm::is_good(at);
    let (mut cursor, mut cursor_color) = cursor.into_inner();
    cursor.left = percent(at * 100.0 - 1.0);
    cursor_color.0 = if good { Color::srgb(0.3, 1.0, 0.4) } else { TEXT };
    let (mut text, mut color) = feedback.into_inner();
    match d.last_stroke {
        Some((true, age)) if age < 0.5 => {
            text.0 = "Good stroke!".into();
            color.0 = GOOD;
        }
        Some((false, age)) if age < 0.5 => {
            text.0 = "Off rhythm".into();
            color.0 = BAD;
        }
        _ => text.0.clear(),
    }
}

fn update_joystick(
    joystick: Res<Joystick>,
    mut base: Single<(&mut Node, &mut Visibility), With<JoystickBase>>,
    mut knob: Single<(&mut Node, &mut Visibility), (With<JoystickKnob>, Without<JoystickBase>)>,
    window: Single<&Window, With<bevy::window::PrimaryWindow>>,
) {
    if !joystick.touch_device {
        *base.1 = Visibility::Hidden;
        *knob.1 = Visibility::Hidden;
        return;
    }
    *base.1 = Visibility::Inherited;
    *knob.1 = Visibility::Inherited;
    // Resting position bottom left; follows the finger when active.
    let (origin, current) = match joystick.touch {
        Some(_) => {
            let delta = (joystick.current - joystick.origin).clamp_length_max(JOYSTICK_RADIUS);
            (joystick.origin, joystick.origin + delta)
        }
        None => {
            let rest = Vec2::new(40.0 + JOYSTICK_RADIUS, window.height() - 40.0 - JOYSTICK_RADIUS);
            (rest, rest)
        }
    };
    base.0.left = px(origin.x - JOYSTICK_RADIUS);
    base.0.top = px(origin.y - JOYSTICK_RADIUS);
    knob.0.left = px(current.x - 25.0);
    knob.0.top = px(current.y - 25.0);
}
