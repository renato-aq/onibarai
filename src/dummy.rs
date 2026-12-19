use avian3d::prelude::*;
use bevy::prelude::*;

use crate::combat::Health;

/// Raio do cilindro do boneco, em metros.
const DUMMY_RADIUS: f32 = 0.4;
/// Altura do boneco, em metros.
const DUMMY_HEIGHT: f32 = 2.0;
/// Topo do colisor do chão (metade da espessura de 0,1 m).
const FLOOR_TOP: f32 = 0.05;
/// Centro do boneco: 4 m à frente do jogador (-Z), com a base apoiada no chão.
const DUMMY_POSITION: Vec3 = Vec3::new(0.0, FLOOR_TOP + DUMMY_HEIGHT / 2.0, -4.0);
/// Vida inicial do boneco.
const DUMMY_HEALTH: f32 = 100.0;

/// Plugin do boneco de treino, alvo dos golpes do jogador.
pub struct TrainingDummyPlugin;

impl Plugin for TrainingDummyPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, spawn_dummy);
    }
}

/// Marca a entidade do boneco de treino.
#[derive(Component)]
struct TrainingDummy;

/// Cria o boneco: um cilindro laranja, estático, com vida.
fn spawn_dummy(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    commands.spawn((
        TrainingDummy,
        Mesh3d(meshes.add(Cylinder::new(DUMMY_RADIUS, DUMMY_HEIGHT))),
        // laranja, bem diferente do verde do chão
        MeshMaterial3d(materials.add(Color::srgb(0.9, 0.45, 0.1))),
        Transform::from_translation(DUMMY_POSITION),
        // corpo estático: o jogador esbarra nele e ele não se move
        RigidBody::Static,
        // colisor do mesmo tamanho do cilindro
        Collider::cylinder(DUMMY_RADIUS, DUMMY_HEIGHT),
        Health::new(DUMMY_HEALTH),
    ));
}
