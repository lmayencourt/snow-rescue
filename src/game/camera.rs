//! One camera, three framings: a slow isometric pan over the mountain for the title, an
//! isometric follow camera while playing, and a top-down map for the debrief.
//!
//! While playing, the view is orthographic from a fixed angle, like a 2D isometric game: it looks
//! diagonally up the slope (looking down it would see the snow at a grazing angle) and never
//! turns. The controls and the transceiver arrow work in screen directions (`screen_to_ground`).
//! The view zooms in for the fine search (transceiver held low), probing and digging.
//!
//! A scenario opens with the camera gliding from the menu's view of the avalanche down to the
//! rescuer, eased in and out (after the debrief, from a view of the whole avalanche).

use bevy::{
    anti_alias::fxaa::Fxaa,
    camera::ScalingMode,
    prelude::*,
    render::view::Tonemapping,
    window::PrimaryWindow,
};

use super::{
    AppState, SKY,
    rescue::{Rescue, Tool},
};
use crate::sim::terrain;

#[derive(Component)]
pub struct MainCamera;

/// Height of the debrief map, in metres.
const MAP_HEIGHT: f32 = 120.0;
/// Fraction of the screen width taken by the debrief panel, on the right.
pub const DEBRIEF_PANEL_WIDTH: f32 = 0.42;

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, spawn_camera)
        .add_systems(OnEnter(AppState::Title), isometric)
        // Note where the camera is before switching it to the playing view.
        .add_systems(OnEnter(AppState::Playing), (start_glide.after(super::rescue::setup), isometric).chain())
        .add_systems(OnEnter(AppState::Debrief), top_down)
        .add_systems(Update, title_view.run_if(in_state(AppState::Title)))
        .add_systems(
            PostUpdate,
            follow_player
                .before(TransformSystems::Propagate)
                .run_if(in_state(AppState::Playing)),
        )
        .add_systems(Update, frame_map.run_if(in_state(AppState::Debrief)));
}

fn spawn_camera(mut commands: Commands) {
    commands.spawn((
        MainCamera,
        Camera3d::default(),
        // Set up for the chosen style by `ink::apply_style`.
        Msaa::default(),
        Fxaa { enabled: false, ..default() },
        super::ink::Ink::default(),
        // Isometric from the start: the title screen's `OnEnter` runs before this camera exists.
        iso_projection(),
        iso_fog(),
        // The lighting is baked into unlit colours: show them as they are.
        Tonemapping::None,
        Transform::default(),
    ));
}

/// How long the glide from the menu view down to the rescuer takes at the start of a scenario,
/// starting at once when PLAY is pressed.
const GLIDE_SECONDS: f32 = 1.8;
/// The glide moves on by at most this much per frame: the first frames of a scenario are slow
/// (everything is spawned, the GPU prepares new shaders), and must not make it jump.
const MAX_STEP: f32 = 1.0 / 30.0;

/// Start of a scenario: where the glide to the rescuer starts (camera target and view height),
/// and the glide's progress (0 to 1).
#[derive(Resource)]
struct Intro {
    from: (Vec3, f32),
    glide: f32,
}

impl Intro {
    fn new(from: (Vec3, f32)) -> Self {
        Self { from, glide: 0.0 }
    }

    /// Moves the glide on by a frame of `dt` seconds.
    fn advance(&mut self, dt: f32) {
        self.glide = (self.glide + dt.min(MAX_STEP) / GLIDE_SECONDS).min(1.0);
    }
}

/// Starts the glide to the rescuer from where the camera is: the menu's view of the mountain
/// (same angle as the game). After the debrief's map, seen from above, it starts from a view of
/// the whole avalanche instead.
fn start_glide(
    mut commands: Commands,
    rescue: Res<Rescue>,
    window: Single<&Window, With<PrimaryWindow>>,
    camera: Single<(&Transform, &Projection), With<MainCamera>>,
) {
    let (transform, projection) = camera.into_inner();
    let current = match projection {
        Projection::Orthographic(OrthographicProjection { scaling_mode: ScalingMode::FixedVertical { viewport_height }, .. })
            if transform.forward().dot(iso_look()) > 0.999 =>
        {
            Some((focus(transform), *viewport_height))
        }
        _ => None,
    };
    let aspect = window.width() / window.height().max(1.0);
    let from = current.unwrap_or_else(|| frame(&overview_points(rescue.scenario.start), aspect));
    commands.insert_resource(Intro::new(from));
}

/// Horizontal direction the camera looks along while playing (x, z): diagonally uphill.
const ISO_FORWARD: Vec2 = Vec2::new(-std::f32::consts::FRAC_1_SQRT_2, -std::f32::consts::FRAC_1_SQRT_2);
/// Angle of the view below the horizon: 30°, the angle of 2:1 pixel-art isometric games.
const ISO_PITCH: f32 = std::f32::consts::FRAC_PI_6;
/// Distance from the camera to the rescuer (orthographic, so it only has to clear the terrain).
const ISO_DISTANCE: f32 = 80.0;
/// Height of the view, metres: walking (a small figure on a big mountain), digging, probing.
pub const VIEW_WALK: f32 = 28.0;
/// Height of the view for the fine search, walking slowly with the transceiver low: close
/// enough to place the rescuer to a few centimetres.
const VIEW_LOW: f32 = 12.0;
const VIEW_DIG: f32 = 8.0;
/// Height of the view next to the probe, before digging: close enough to pick the spot.
const VIEW_NEAR_PROBE: f32 = 11.0;
const VIEW_PROBE: f32 = 6.0;
/// How far the rescuer may walk from where probing started before the camera follows, metres.
const PROBE_FOLLOW: f32 = 1.5;

/// The ground direction (x, z) for a direction on the screen (`x` right, `y` up), of the same
/// length.
pub fn screen_to_ground(screen: Vec2) -> Vec2 {
    let right = Vec2::new(-ISO_FORWARD.y, ISO_FORWARD.x);
    right * screen.x + ISO_FORWARD * screen.y
}

/// Angle on the screen from "up" to the ground direction `dir`, positive clockwise.
pub fn screen_angle(dir: Vec2) -> f32 {
    let right = Vec2::new(-ISO_FORWARD.y, ISO_FORWARD.x);
    dir.dot(right).atan2(dir.dot(ISO_FORWARD))
}

fn iso_projection() -> Projection {
    Projection::from(OrthographicProjection {
        scaling_mode: ScalingMode::FixedVertical { viewport_height: VIEW_WALK },
        far: 2.0 * ISO_DISTANCE + 400.0,
        ..OrthographicProjection::default_3d()
    })
}

/// Haze on the slope far above, for depth.
fn iso_fog() -> DistanceFog {
    DistanceFog {
        color: SKY,
        falloff: FogFalloff::Linear { start: ISO_DISTANCE + 40.0, end: ISO_DISTANCE + 260.0 },
        ..default()
    }
}

fn isometric(camera: Single<(&mut Projection, &mut DistanceFog), With<MainCamera>>) {
    let (mut projection, mut fog) = camera.into_inner();
    *projection = iso_projection();
    *fog = iso_fog();
}

fn top_down(camera: Single<(&mut Projection, &mut DistanceFog), With<MainCamera>>) {
    let (mut projection, mut fog) = camera.into_inner();
    *projection = Projection::from(OrthographicProjection {
        scaling_mode: ScalingMode::FixedVertical { viewport_height: MAP_HEIGHT },
        ..OrthographicProjection::default_3d()
    });
    *fog = DistanceFog {
        color: SKY,
        falloff: FogFalloff::Linear { start: 5000.0, end: 6000.0 },
        ..default()
    };
}

/// Height of the title view, metres.
const VIEW_TITLE: f32 = 60.0;

fn title_view(
    time: Res<Time>,
    window: Single<&Window, With<PrimaryWindow>>,
    camera: Single<(&mut Transform, &mut Projection), With<MainCamera>>,
) {
    let (mut camera, mut projection) = camera.into_inner();
    if let Projection::Orthographic(ortho) = &mut *projection {
        ortho.scaling_mode = ScalingMode::FixedVertical { viewport_height: VIEW_TITLE };
    }
    // Drifting slowly over the avalanche path and the ridges beside it.
    let t = time.elapsed_secs() * 0.04;
    let (x, z) = (-8.0 + 18.0 * t.sin(), 45.0 + 25.0 * (t * 0.7).cos());
    let center = Vec3::new(x, terrain::height(x, z), z);
    // Shifted so the scene shows right of the title panel.
    let width = VIEW_TITLE * window.width() / window.height().max(1.0);
    let right = Vec3::new(-ISO_FORWARD.y, 0.0, ISO_FORWARD.x);
    let look = iso_look();
    camera.translation = center - right * width * 0.2 - look * ISO_DISTANCE;
    camera.look_to(look, Vec3::Y);
}

/// The point the playing camera is centred on.
pub fn focus(camera: &Transform) -> Vec3 {
    camera.translation + camera.forward() * ISO_DISTANCE
}

/// Direction the camera looks along while playing.
pub fn iso_look() -> Vec3 {
    Vec3::new(ISO_FORWARD.x * ISO_PITCH.cos(), -ISO_PITCH.sin(), ISO_FORWARD.y * ISO_PITCH.cos())
}

/// Centre and view height that show all `points` with a margin, on a screen of this aspect
/// (width / height).
fn frame(points: &[Vec3], aspect: f32) -> (Vec3, f32) {
    let look = iso_look();
    let right = Vec3::new(-ISO_FORWARD.y, 0.0, ISO_FORWARD.x);
    let up = right.cross(look);
    let (mut min, mut max) = (Vec2::splat(f32::MAX), Vec2::splat(f32::MIN));
    for p in points {
        let s = Vec2::new(p.dot(right), p.dot(up));
        min = min.min(s);
        max = max.max(s);
    }
    let mid = (min + max) / 2.0;
    let size = max - min;
    // At the points' mean depth, so the camera stays well clear of them.
    let depth = points.iter().map(|p| p.dot(look)).sum::<f32>() / points.len().max(1) as f32;
    (right * mid.x + up * mid.y + look * depth, size.y.max(size.x / aspect.max(0.1)) * 1.15)
}

/// A view of the whole avalanche: the debris area and the rescuer at the start.
fn overview_points(start: Vec2) -> Vec<Vec3> {
    let ground = |x: f32, z: f32| Vec3::new(x, terrain::height(x, z), z);
    let mut points = Vec::new();
    for x in [terrain::DEBRIS_MIN_X, terrain::DEBRIS_MAX_X] {
        for z in [terrain::DEBRIS_MIN_Z, terrain::DEBRIS_MAX_Z] {
            points.push(ground(x, z));
        }
    }
    points.push(ground(start.x, start.y) + Vec3::Y * 2.0);
    points
}

fn follow_player(
    time: Res<Time>,
    rescue: Res<Rescue>,
    mut intro: ResMut<Intro>,
    player: Single<(&Transform, &super::player::Player), Without<MainCamera>>,
    camera: Single<(&mut Transform, &mut Projection), With<MainCamera>>,
) {
    let (mut camera, mut projection) = camera.into_inner();
    let (player, rescuer) = player.into_inner();
    let dt = time.delta_secs();
    let follow = {
        let mut target = player.translation;
        let view = match (rescue.tool, rescue.probe_center) {
            // Over the place where probing started, following the rescuer only once they walk
            // farther than `PROBE_FOLLOW` from it.
            (Tool::Probe, Some(c)) => {
                let off = Vec2::new(target.x - c.x, target.z - c.y);
                let c = c + off - off.clamp_length_max(PROBE_FOLLOW);
                target = Vec3::new(c.x, terrain::height(c.x, c.y), c.y);
                VIEW_PROBE
            }
            _ if rescue.dig.is_some() => VIEW_DIG,
            // After a probe hit, closing in on the probe to choose where to dig: zoom in gradually
            // (fully within 4 m), framing the rescuer and the probe together.
            (_, _) if let Some(hit) = rescue.probe_hit => {
                let to_hit = Vec2::new(hit.x - target.x, hit.y - target.z);
                let near = ((9.0 - to_hit.length()) / 5.0).clamp(0.0, 1.0);
                let near = near * near * (3.0 - 2.0 * near);
                let probe = Vec3::new(hit.x, terrain::height(hit.x, hit.y), hit.y);
                target = target.lerp(probe, 0.35 * near);
                VIEW_WALK + (VIEW_NEAR_PROBE - VIEW_WALK) * near
            }
            _ if rescue.tool == Tool::Transceiver && rescue.searching && rescuer.slow => VIEW_LOW,
            _ => VIEW_WALK,
        };
        // Aim at the rescuer's waist.
        (target + Vec3::Y * 0.8, view)
    };
    // During the opening glide the camera is placed exactly; afterwards it follows smoothly.
    let opening = intro.glide < 1.0;
    let (target, view) = if opening {
        intro.advance(dt);
        glide(intro.from, follow, intro.glide)
    } else {
        follow
    };
    let look = iso_look();
    let eye = target - look * ISO_DISTANCE;

    let ease = |rate: f32| if opening { 1.0 } else { 1.0 - (-rate * dt).exp() };
    camera.translation = camera.translation.lerp(eye, ease(4.0));
    camera.look_to(look, Vec3::Y);
    if let Projection::Orthographic(ortho) = &mut *projection
        && let ScalingMode::FixedVertical { viewport_height } = &mut ortho.scaling_mode
    {
        *viewport_height += (view - *viewport_height) * ease(2.5);
    }
}

/// The camera (target, view height) at `t` (0 to 1) of the glide from `from` to `to`, a zoom
/// onto the rescuer at `to`: gently eased in and out, zooming at an even pace (the view height
/// changes by the same factor each moment), and the rescuer moving in a straight line from
/// their place in the overview to the middle of the screen, never swerving outwards first.
fn glide(from: (Vec3, f32), to: (Vec3, f32), t: f32) -> (Vec3, f32) {
    let t = t.clamp(0.0, 1.0);
    let s = t * t * t * (t * (6.0 * t - 15.0) + 10.0);
    let view = (from.1.ln() + (to.1.ln() - from.1.ln()) * s).exp();
    // The rescuer's offset from the middle of the screen is (to - target) / view: make it shrink
    // steadily, (1 - s) times its size in the overview.
    let target = to.0 + (from.0 - to.0) * ((1.0 - s) * view / from.1);
    (target, view)
}

fn frame_map(
    window: Single<&Window, With<PrimaryWindow>>,
    mut camera: Single<&mut Transform, With<MainCamera>>,
) {
    let aspect = window.width() / window.height().max(1.0);
    let width = MAP_HEIGHT * aspect;
    // Centre the debris in the part of the screen left of the panel.
    let center = Vec2::new(0.0, (terrain::DEBRIS_MIN_Z + terrain::DEBRIS_MAX_Z) / 2.0);
    let x = center.x + width * DEBRIEF_PANEL_WIDTH / 2.0;
    **camera = Transform::from_xyz(x, 300.0, center.y).looking_at(Vec3::new(x, 0.0, center.y), Vec3::NEG_Z);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn screen_directions_and_arrow_agree() {
        // Up the screen is up the slope (-z), diagonally.
        let up = screen_to_ground(Vec2::Y);
        assert!(up.y < 0.0 && up.is_normalized());
        // Pushing the stick at some angle walks a way the arrow shows at that same angle.
        for i in 0..16 {
            let a = i as f32 / 16.0 * std::f32::consts::TAU - std::f32::consts::PI + 0.01;
            // Clockwise from up, as the arrow turns.
            let stick = Vec2::new(a.sin(), a.cos());
            assert!((screen_angle(screen_to_ground(stick)) - a).abs() < 1e-4, "{a}");
        }
    }

    #[test]
    fn glide_eases_from_the_overview_to_the_rescuer() {
        let (from, to) = ((Vec3::new(0.0, 10.0, 50.0), 120.0), (Vec3::new(4.0, 0.0, -3.0), VIEW_WALK));
        let (start, end) = (glide(from, to, 0.0), glide(from, to, 1.0));
        assert!(start.0.distance(from.0) < 1e-4 && (start.1 - from.1).abs() < 1e-3);
        assert!(end.0.distance(to.0) < 1e-4 && (end.1 - to.1).abs() < 1e-3);
        // Smooth: it starts slowly, and halfway the zoom is the geometric mean.
        let early = glide(from, to, 0.05);
        assert!(early.0.distance(from.0) < 0.02 * from.0.distance(to.0));
        assert!((glide(from, to, 0.5).1 - (from.1 * to.1).sqrt()).abs() < 1e-2);
        // The rescuer heads straight for the middle of the screen: their offset on the screen
        // keeps its direction and only ever shrinks.
        let offset = |t: f32| {
            let (target, view) = glide(from, to, t);
            (to.0 - target) / view
        };
        let first = offset(0.0);
        let mut last = first.length();
        for i in 1..=50 {
            let o = offset(i as f32 / 50.0);
            assert!(o.length() <= last + 1e-6, "swerves out at {i}");
            assert!(o.length() < 1e-6 || o.normalize().dot(first.normalize()) > 0.9999);
            last = o.length();
        }
    }

    #[test]
    fn opening_glides_at_once_without_jumps() {
        let mut intro = Intro::new((Vec3::ZERO, 60.0));
        // It starts moving on the first frame, and a slow frame moves it on by no more than a
        // normal frame would.
        intro.advance(0.25);
        assert!(intro.glide > 0.0);
        assert!(intro.glide <= MAX_STEP / GLIDE_SECONDS + 1e-6);
        // At 60 frames a second it lasts the glide's length.
        let mut frames = 1;
        while intro.glide < 1.0 {
            intro.advance(1.0 / 60.0);
            frames += 1;
        }
        assert!((frames as f32 / 60.0 - GLIDE_SECONDS).abs() < 0.05, "{frames}");
    }

    #[test]
    fn overview_frames_the_whole_avalanche() {
        let points = overview_points(Vec2::new(5.0, -3.0));
        let look = iso_look();
        let right = Vec3::new(-ISO_FORWARD.y, 0.0, ISO_FORWARD.x);
        let up = right.cross(look);
        for aspect in [0.5, 1.0, 16.0 / 9.0] {
            let (center, height) = frame(&points, aspect);
            let eye = center - look * ISO_DISTANCE;
            for p in &points {
                let d = *p - eye;
                assert!(d.dot(up).abs() < height / 2.0, "{p} above or below the view");
                assert!(d.dot(right).abs() < height * aspect / 2.0, "{p} left or right of the view");
                assert!(d.dot(look) > 1.0, "{p} behind the camera");
            }
        }
    }
}
