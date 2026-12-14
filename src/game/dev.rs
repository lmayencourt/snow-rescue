//! Development helper (native builds only): with `SNOW_RESCUE_TOUR=<dir>`, plays through a
//! scenario automatically and saves a screenshot of each step, then exits.
//!
//! `SNOW_RESCUE_SIZE=800x360` sets the window's size in logical pixels (a phone held sideways),
//! and `SNOW_RESCUE_TOUR_TITLE=1` only drags the title menu with the mouse to check that it
//! scrolls, with a screenshot before and after.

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
        if std::env::var("SNOW_RESCUE_TOUR_TITLE").is_ok() {
            app.insert_resource(Tour { dir, step: 0, timer: 3.0 }).add_systems(Update, title_tour);
        } else {
            app.insert_resource(Tour { dir, step: 0, timer: 3.0 }).add_systems(Update, tour);
        }
    }
    if let Some((w, h)) = std::env::var("SNOW_RESCUE_SIZE").ok().and_then(|s| {
        let (w, h) = s.split_once('x')?;
        Some((w.parse::<f32>().ok()?, h.parse::<f32>().ok()?))
    }) {
        app.add_systems(Startup, move |mut window: Single<&mut Window, With<PrimaryWindow>>| {
            window.resolution.set_scale_factor_override(Some(1.0));
            window.resolution.set(w, h);
        });
    }
}

/// Drags the title menu up with the mouse, from its lower part, with screenshots.
fn title_tour(
    mut commands: Commands,
    time: Res<Time>,
    mut tour: ResMut<Tour>,
    mut pointer: MessageWriter<PointerInput>,
    window: Single<(Entity, &Window), With<PrimaryWindow>>,
    mut exit: MessageWriter<AppExit>,
    nodes: Query<(&ComputedNode, Option<&ChildOf>)>,
) {
    tour.timer -= time.delta_secs();
    if tour.timer > 0.0 {
        return;
    }
    tour.timer = 1.0;
    // The title screen must fit the window, however small: it scrolls instead.
    if tour.step == 0 {
        for (node, parent) in &nodes {
            if parent.is_none() && node.size.y * node.inverse_scale_factor > window.1.height() + 1.0 {
                warn!("title tour: a root node is taller than the window: {:?}", node.size * node.inverse_scale_factor);
            }
        }
    }
    let (entity, window) = *window;
    let Some(target) = WindowRef::Primary.normalize(Some(entity)) else { return };
    let at = |position: Vec2| Location { target: NormalizedRenderTarget::Window(target), position };
    let start = Vec2::new(window.width() * 0.2, window.height() * 0.7);
    let end = start - Vec2::new(0.0, window.height() * 0.5);
    let dir = tour.dir.clone();
    let shot = |commands: &mut Commands, name: &str| {
        commands.spawn(Screenshot::primary_window()).observe(save_to_disk(format!("{dir}/{name}.png")));
    };
    match tour.step {
        0 => shot(&mut commands, "title_before"),
        1 => {
            pointer.write(PointerInput::new(PointerId::Mouse, at(start), PointerAction::Move { delta: Vec2::ZERO }));
        }
        2 => {
            pointer.write(PointerInput::new(PointerId::Mouse, at(start), PointerAction::Press(PointerButton::Primary)));
        }
        3 => {
            for i in 1..=10 {
                let p = start.lerp(end, i as f32 / 10.0);
                pointer.write(PointerInput::new(PointerId::Mouse, at(p), PointerAction::Move { delta: (end - start) / 10.0 }));
            }
        }
        4 => {
            pointer.write(PointerInput::new(PointerId::Mouse, at(end), PointerAction::Release(PointerButton::Primary)));
        }
        5 => shot(&mut commands, "title_after"),
        7 => {
            exit.write(AppExit::Success);
        }
        _ => {}
    }
    tour.step += 1;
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
        // Probing as a player does: standing so the probe goes in at a spot, then the probe key.
        // First a miss a little off the victim, then a hit.
        11 | 13 => {
            let spot = if tour.step == 11 { victim + Vec2::new(0.25, 0.75) } else { victim };
            if let Some(p) = &mut p {
                place(p, spot + Vec2::Y * 0.38, spot);
            }
        }
        12 | 14 => {
            actions.0.push(Action::Probe);
            if tour.step == 14 && rescue.as_ref().is_some_and(|r| r.probes.len() != 1) {
                warn!("tour: the first probe strike did not happen");
            }
        }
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
