use avian3d::prelude::*;
use bevy::prelude::*;

/// Plugin do jogador: por enquanto, só cria o cubo que representa o jogador.
pub struct PlayerPlugin;

impl Plugin for PlayerPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, spawn_player);
    }
}

/// Marca a entidade do jogador, para os sistemas conseguirem encontrá-la.
#[derive(Component)]
pub struct Player;

/// Cria o jogador: um cubo azulado que nasce no alto e cai até o chão.
fn spawn_player(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    // cubo (o modelo de verdade vem no bloco 5)
    commands.spawn((
        Player,
        Mesh3d(meshes.add(Cuboid::new(1.0, 1.0, 1.0))),
        MeshMaterial3d(materials.add(Color::srgb_u8(124, 144, 255))),
        // corpo dinâmico: sofre gravidade e colisões
        RigidBody::Dynamic,
        // colisor do mesmo tamanho da malha
        Collider::cuboid(1.0, 1.0, 1.0),
        // nasce 4 metros acima do chão
        Transform::from_xyz(0.0, 4.0, 0.0),
    ));
}
