use bevy::prelude::*;

mod camera;
mod player;
mod world;

use camera::CameraPlugin;
use player::PlayerPlugin;
use world::WorldPlugin;

fn main() {
    App::new()
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "Onibarai".into(),
                ..default()
            }),
            ..default()
        }))
        .add_plugins((WorldPlugin, CameraPlugin, PlayerPlugin))
        .run();
}
