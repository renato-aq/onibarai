use bevy::prelude::*;

use crate::player::Player;

/// Plugin da câmera: uma câmera em terceira pessoa que segue o jogador.
pub struct CameraPlugin;

impl Plugin for CameraPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, setup_camera)
            // no `PostUpdate`, a física e o Tnua (no passo fixo) e a suavização do Avian já
            // rodaram; e antes da propagação, para a `GlobalTransform` da câmera sair neste frame
            .add_systems(
                PostUpdate,
                follow_player.before(TransformSystems::Propagate),
            );
    }
}

/// Câmera que acompanha o jogador de uma distância fixa, olhando para ele.
#[derive(Component)]
struct ThirdPersonCamera {
    /// Distância da câmera até o ponto para onde ela olha, em metros.
    distance: f32,
    /// Altura, acima do centro do jogador, do ponto para onde a câmera olha.
    look_at_height: f32,
}

/// Distância da câmera até o jogador, em metros.
const CAMERA_DISTANCE: f32 = 9.0;

/// De que lado a câmera fica, no espaço do mundo: um pouco à esquerda, acima e atrás (+Z),
/// como a câmera fixa de antes. Não gira com o jogador (girar com o mouse vem depois).
const CAMERA_DIRECTION: Vec3 = Vec3::new(-2.5, 4.5, 9.0);

/// Altura do ponto para onde a câmera olha, acima do centro do jogador, em metros.
const LOOK_AT_HEIGHT: f32 = 0.5;

/// Cria a câmera 3D com o componente que a faz seguir o jogador.
fn setup_camera(mut commands: Commands) {
    commands.spawn((
        Camera3d::default(),
        ThirdPersonCamera {
            distance: CAMERA_DISTANCE,
            look_at_height: LOOK_AT_HEIGHT,
        },
        // a posição de verdade vem do `follow_player`, já no primeiro frame
        Transform::default(),
    ));
}

/// Posiciona a câmera atrás e acima do jogador e a faz olhar para um ponto acima do centro dele.
fn follow_player(
    // as duas queries acessam `Transform`, e uma delas com `&mut`: sem os filtros o Bevy não
    // tem como saber que são entidades diferentes e entra em pânico (dois empréstimos do mesmo
    // dado, um deles mutável). O `Without` garante que nenhuma entidade está nas duas.
    player: Query<&Transform, (With<Player>, Without<ThirdPersonCamera>)>,
    mut camera: Query<(&mut Transform, &ThirdPersonCamera)>,
) {
    let Ok(player) = player.single() else {
        return;
    };
    let Ok((mut transform, settings)) = camera.single_mut() else {
        return;
    };
    let target = player.translation + Vec3::Y * settings.look_at_height;
    let offset = CAMERA_DIRECTION.normalize() * settings.distance;
    *transform = Transform::from_translation(target + offset).looking_at(target, Vec3::Y);
}
