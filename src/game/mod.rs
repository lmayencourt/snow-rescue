//! Bevy side of the game: world, player, input, rescue logic and screens.

mod camera;
mod debrief;
#[cfg(not(target_arch = "wasm32"))]
mod dev;
mod figure;
mod hud;
mod ink;
mod input;
mod look;
mod player;
mod rescue;
mod rocks;
mod title;
mod traces;
mod tutorial;
mod ui;
mod victim;
mod weather;
mod work;
mod world;

use bevy::{picking::mesh_picking::MeshPickingSettings, prelude::*};

/// Top-level screens.
#[derive(States, Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum AppState {
    #[default]
    Title,
    Playing,
    Debrief,
}

pub const SKY: Color = Color::srgb(0.70, 0.80, 0.93);

pub struct GamePlugin;

impl Plugin for GamePlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(MeshPickingPlugin)
            // Only the probe dots are pickable meshes; the terrain is never ray cast.
            .insert_resource(MeshPickingSettings { require_markers: true, ..default() })
            .insert_resource(ClearColor(SKY))
            .insert_resource(GlobalAmbientLight {
                color: Color::srgb(0.75, 0.80, 1.0),
                brightness: 900.0,
                ..default()
            })
            .init_state::<AppState>()
            .add_plugins(look::plugin)
            .add_plugins((
                world::plugin,
                camera::plugin,
                input::plugin,
                player::plugin,
                rescue::plugin,
                hud::plugin,
                title::plugin,
                ui::plugin,
                debrief::plugin,
                weather::plugin,
                traces::plugin,
                ink::plugin,
                tutorial::plugin,
            ));
        #[cfg(not(target_arch = "wasm32"))]
        app.add_plugins(dev::plugin);
    }
}
