use avian3d::prelude::*;
use bevy::prelude::*;

/// Plugin que monta o mundo do jogo: a física, o chão e a luz.
pub struct WorldPlugin;

impl Plugin for WorldPlugin {
    fn build(&self, app: &mut App) {
        // física do Avian (gravidade, colisões etc.)
        app.add_plugins(PhysicsPlugins::default())
            .add_systems(Startup, setup_world);
    }
}

/// Cria o chão e a luz pontual com sombra.
fn setup_world(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    // chão
    commands.spawn((
        Mesh3d(meshes.add(Plane3d::default().mesh().size(20.0, 20.0))),
        MeshMaterial3d(materials.add(Color::srgb(0.3, 0.5, 0.3))),
        // corpo estático: não se move, só serve de apoio
        RigidBody::Static,
        // colisor fino com a mesma largura e profundidade do plano
        Collider::cuboid(20.0, 0.1, 20.0),
    ));

    // luz
    commands.spawn((
        PointLight {
            shadow_maps_enabled: true,
            ..default()
        },
        Transform::from_xyz(4.0, 8.0, 4.0),
    ));
}
