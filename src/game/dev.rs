//! Development helper (native builds only): with `SNOW_RESCUE_TOUR=<dir>`, plays through a
//! scenario automatically and saves a screenshot of each step, then exits.

use bevy::{
    camera::NormalizedRenderTarget,
    picking::pointer::{Location, PointerAction, PointerId, PointerInput},
    prelude::*,
    render::view::screenshot::{Screenshot, save_to_disk},
    window::{PrimaryWindow, WindowRef},
};

use super::{
    AppState,
    input::{Action, Actions},
    player::Player,
    rescue::{Level, Rescue, Seed},
};
use crate::sim::{scenario::Difficulty, terrain};

#[derive(Resource)]
struct Tour {
    dir: String,
    step: usize,
    timer: f32,
}

pub fn plugin(app: &mut App) {
    if let Ok(dir) = std::env::var("SNOW_RESCUE_TOUR") {
        std::fs::create_dir_all(&dir).ok();
        app.insert_resource(Tour { dir, step: 0, timer: 3.0 })
            .add_systems(Update, tour);
    }
}

fn place(player: &mut (Mut<Player>, Mut<Transform>), at: Vec2, look_at: Vec2) {
    let d = look_at - at;
    player.0.yaw = d.x.atan2(d.y);
    player.1.translation = Vec3::new(at.x, terrain::height(at.x, at.y), at.y);
}

#[allow(clippy::too_many_arguments)]
fn tour(
    mut commands: Commands,
    time: Res<Time>,
    mut tour: ResMut<Tour>,
    mut seed: ResMut<Seed>,
    mut level: ResMut<Level>,
    mut next: ResMut<NextState<AppState>>,
    mut actions: ResMut<Actions>,
    rescue: Option<ResMut<Rescue>>,
    mut player: Query<(&mut Player, &mut Transform)>,
    mut exit: MessageWriter<AppExit>,
    mut pointer: MessageWriter<PointerInput>,
    camera: Query<(&Camera, &GlobalTransform), With<Camera3d>>,
    window: Query<Entity, With<PrimaryWindow>>,
) {
    tour.timer -= time.delta_secs();
    if tour.timer > 0.0 {
        return;
    }
    tour.timer = 1.5;
    let shot = |commands: &mut Commands, name: &str, dir: &str| {
        commands.spawn(Screenshot::primary_window()).observe(save_to_disk(format!("{dir}/{name}.png")));
    };
    let dir = tour.dir.clone();
    let victim = rescue.as_ref().map(|r| r.scenario.body.center).unwrap_or_default();
    let mut p = player.single_mut().ok();
    match tour.step {
        0 => shot(&mut commands, "01_title", &dir),
        1 => {
            seed.0 = 12345;
            // Hard shows the most snow blocks; SNOW_RESCUE_DIFFICULTY=easy|normal picks another.
            level.0 = match std::env::var("SNOW_RESCUE_DIFFICULTY").as_deref() {
                Ok("easy") => Difficulty::Easy,
                Ok("normal") => Difficulty::Normal,
                _ => Difficulty::Hard,
            };
            next.set(AppState::Playing);
        }
        2 => shot(&mut commands, "02_start", &dir),
        3 => actions.0.push(Action::Transceiver),
        4 => shot(&mut commands, "03_signal_search", &dir),
        5 => {
            if let Some(p) = &mut p {
                // 18 m away, looking slightly to the side of the victim.
                place(p, victim + Vec2::new(14.0, -11.0), victim + Vec2::new(4.0, 0.0));
            }
        }
        6 => shot(&mut commands, "04_coarse_search", &dir),
        7 => {
            if let Some(p) = &mut p {
                place(p, victim + Vec2::new(0.4, -1.2), victim);
            }
        }
        8 => shot(&mut commands, "05_fine_search", &dir),
        9 => {
            if let Some(p) = &mut p {
                place(p, victim - Vec2::new(0.0, 0.3), victim);
            }
            actions.0.push(Action::Mark);
        }
        10 => actions.0.push(Action::Probe),
        11 | 12 => {
            // A click a little off a probe spot, as a finger would: the pad over the grid takes
            // it and probes the nearest spot (victim + (0.25, 0.75)). The pointer moves there
            // first, then presses.
            let off = victim + Vec2::new(0.32, 0.81);
            let ground = Vec3::new(off.x, terrain::height(off.x, off.y), off.y);
            if let (Ok((camera, view)), Ok(window)) = (camera.single(), window.single())
                && let Ok(position) = camera.world_to_viewport(view, ground)
                && let Some(window) = WindowRef::Primary.normalize(Some(window))
            {
                let location = Location { target: NormalizedRenderTarget::Window(window), position };
                let actions = if tour.step == 11 {
                    vec![PointerAction::Move { delta: Vec2::ZERO }]
                } else {
                    vec![PointerAction::Press(PointerButton::Primary), PointerAction::Release(PointerButton::Primary)]
                };
                for action in actions {
                    pointer.write(PointerInput::new(PointerId::Mouse, location.clone(), action));
                }
            }
        }
        13 => {
            if rescue.as_ref().is_some_and(|r| r.probes.is_empty()) {
                warn!("tour: the click on the probing grid did not probe");
            }
            actions.0.push(Action::ProbeAt(victim));
        }
        // Waits for the camera to settle back, then shows the grid with both probes.
        14 => {}
        15 => shot(&mut commands, "06_probing", &dir),
        16 => {
            actions.0.push(Action::Shovel);
            if let Some(p) = &mut p {
                let depth = rescue.as_ref().map(|r| r.scenario.body.depth).unwrap_or(1.0);
                place(p, victim + Vec2::new(0.0, 1.5 * depth), victim);
            }
        }
        17 => shot(&mut commands, "07_shovel", &dir),
        18 => actions.0.push(Action::Dig),
        19 => {
            actions.0.push(Action::Dig);
            if let Some(mut r) = rescue
                && let Some(d) = &mut r.dig
            {
                d.work = d.needed * 0.5;
            }
        }
        20 => shot(&mut commands, "08_digging", &dir),
        21 => {
            if let Some(mut r) = rescue
                && let Some(d) = &mut r.dig
            {
                d.work = d.needed;
            }
        }
        22 => shot(&mut commands, "09_uncovered", &dir),
        23..=25 => {}
        26 => shot(&mut commands, "10_debrief", &dir),
        28 => {
            exit.write(AppExit::Success);
        }
        _ => {}
    }
    tour.step += 1;
}
