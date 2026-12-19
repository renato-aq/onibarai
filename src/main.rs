use bevy::prelude::*;
use bevy_enhanced_input::prelude::*;

mod camera;
mod combat;
mod dummy;
mod player;
mod world;

use camera::CameraPlugin;
use combat::CombatPlugin;
use dummy::TrainingDummyPlugin;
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
        // plugins de terceiros usados por mais de um domínio; vêm antes dos nossos
        .add_plugins(EnhancedInputPlugin)
        .add_plugins((
            WorldPlugin,
            CameraPlugin,
            PlayerPlugin,
            CombatPlugin,
            TrainingDummyPlugin,
        ))
        .run();
}
