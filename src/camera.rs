use bevy::prelude::*;
use bevy::window::{CursorGrabMode, CursorOptions, PrimaryWindow, WindowFocused};
use bevy_enhanced_input::prelude::*;

use crate::player::Player;

/// Plugin da câmera: uma câmera em terceira pessoa que segue o jogador, gira com o mouse e
/// aproxima ou afasta com a roda do mouse.
/// Também cuida do cursor: escondido e travado na janela enquanto se joga.
/// O `EnhancedInputPlugin` é adicionado no `main.rs`, antes deste.
pub struct CameraPlugin;

impl Plugin for CameraPlugin {
    fn build(&self, app: &mut App) {
        // a própria câmera é o contexto de input dela, como o `Player` no jogador
        app.add_input_context::<ThirdPersonCamera>()
            .add_systems(Startup, (setup_camera, lock_cursor))
            .add_systems(
                Update,
                (
                    toggle_cursor,
                    (orbit_camera, zoom_camera).run_if(cursor_locked),
                )
                    .chain(),
            )
            // no `PostUpdate`, a física e o Tnua (no passo fixo) e a suavização do Avian já
            // rodaram; e antes da propagação, para a `GlobalTransform` da câmera sair neste frame
            .add_systems(
                PostUpdate,
                follow_player.before(TransformSystems::Propagate),
            );
    }
}

/// Câmera que orbita o jogador, olhando para ele, a uma distância ajustável pela roda do mouse.
#[derive(Component)]
struct ThirdPersonCamera {
    /// Distância da câmera até o ponto para onde ela olha, em metros.
    distance: f32,
    /// Altura, acima do centro do jogador, do ponto para onde a câmera olha.
    look_at_height: f32,
    /// Ângulo horizontal em volta do jogador, em radianos (0 = atrás dele, no +Z).
    yaw: f32,
    /// Ângulo vertical, em radianos (positivo = câmera acima do jogador).
    pitch: f32,
}

/// Girar a câmera: eixo 2D com o movimento do mouse (x = lados, y = cima/baixo).
#[derive(InputAction)]
#[action_output(Vec2)]
struct Orbit;

/// Aproximar ou afastar a câmera: eixo 1D com a rolagem vertical da roda do mouse, em linhas
/// (positivo = rolar para a frente).
#[derive(InputAction)]
#[action_output(f32)]
struct Zoom;

/// Distância inicial da câmera até o jogador, em metros.
const CAMERA_DISTANCE: f32 = 9.0;

/// Limites da distância da câmera, em metros.
const MIN_DISTANCE: f32 = 3.0;
const MAX_DISTANCE: f32 = 12.0;

/// Quanto a câmera aproxima ou afasta por linha da roda do mouse (um "clique"), em metros.
const ZOOM_SPEED: f32 = 1.0;

/// Altura mínima da câmera acima do chão (y = 0), em metros.
const MIN_HEIGHT_ABOVE_FLOOR: f32 = 0.2;

/// Altura do ponto para onde a câmera olha, acima do centro do jogador, em metros.
const LOOK_AT_HEIGHT: f32 = 0.5;

/// Quanto a câmera gira por pixel de movimento do mouse, em radianos.
const MOUSE_SENSITIVITY: f32 = 0.003;

/// Limites do pitch, em graus: abaixo disso a câmera chegaria perto do chão, acima viraria de
/// ponta-cabeça. Com a câmera afastada, o `follow_player` ainda sobe o mínimo para ela não
/// entrar no chão.
const MIN_PITCH_DEGREES: f32 = -10.0;
const MAX_PITCH_DEGREES: f32 = 60.0;

/// Ângulos iniciais, em graus: um pouco à esquerda e acima, parecido com a câmera fixa de antes.
const INITIAL_YAW_DEGREES: f32 = -15.0;
const INITIAL_PITCH_DEGREES: f32 = 25.0;

/// Cria a câmera 3D com o componente que a faz seguir o jogador e a ação de girar.
fn setup_camera(mut commands: Commands) {
    commands.spawn((
        Camera3d::default(),
        ThirdPersonCamera {
            distance: CAMERA_DISTANCE,
            look_at_height: LOOK_AT_HEIGHT,
            yaw: INITIAL_YAW_DEGREES.to_radians(),
            pitch: INITIAL_PITCH_DEGREES.to_radians(),
        },
        // a posição de verdade vem do `follow_player`, já no primeiro frame
        Transform::default(),
        related!(Actions<ThirdPersonCamera>[
            (
                Action::<Orbit>::new(),
                // o movimento do mouse já é o deslocamento deste frame, em pixels
                related!(Bindings[Binding::mouse_motion()]),
            ),
            (
                Action::<Zoom>::new(),
                // a roda dá um Vec2 (x = lados, y = vertical); o `SwizzleAxis` põe o y no lugar
                // do x, que é o que uma ação `f32` lê
                related!(Bindings[(Binding::mouse_wheel(), SwizzleAxis::YXZ)]),
            ),
        ]),
    ));
}

/// Aplica o movimento do mouse ao yaw e ao pitch da câmera.
fn orbit_camera(orbit: Single<&Action<Orbit>>, mut camera: Single<&mut ThirdPersonCamera>) {
    // já é o deslocamento do frame: não multiplica pelo `delta_secs`
    let delta = **orbit.into_inner() * MOUSE_SENSITIVITY;
    // mouse para a direita gira a câmera para a direita (yaw diminui)
    camera.yaw -= delta.x;
    // não invertido: o y do mouse cresce para baixo, então mouse para cima abaixa a câmera
    // (ela olha mais para cima) e mouse para baixo a sobe
    camera.pitch = (camera.pitch + delta.y).clamp(
        MIN_PITCH_DEGREES.to_radians(),
        MAX_PITCH_DEGREES.to_radians(),
    );
}

/// Aplica a rolagem da roda do mouse à distância da câmera.
fn zoom_camera(zoom: Single<&Action<Zoom>>, mut camera: Single<&mut ThirdPersonCamera>) {
    // já é a rolagem do frame, em linhas (o Enhanced Input converte os pixels dos trackpads):
    // rolar para a frente dá positivo e aproxima
    let scroll = **zoom.into_inner();
    camera.distance = (camera.distance - scroll * ZOOM_SPEED).clamp(MIN_DISTANCE, MAX_DISTANCE);
}

/// Esconde o cursor e o trava na janela, para o mouse girar a câmera sem sair dela.
fn lock_cursor(mut cursor: Single<&mut CursorOptions, With<PrimaryWindow>>) {
    // `Locked` prende o cursor num ponto; onde não há suporte (X11) o Bevy cai para `Confined`.
    // O contrário não serve: no macOS o `Confined` não existe e vira `None`.
    cursor.grab_mode = CursorGrabMode::Locked;
    cursor.visible = false;
}

/// Esc solta o cursor; um clique esquerdo na janela, com ele solto, trava de novo.
/// Perder o foco (alt-tab, cmd-tab) também solta, para o estado bater com o do sistema.
fn toggle_cursor(
    mut cursor: Single<&mut CursorOptions, With<PrimaryWindow>>,
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    mut focus: MessageReader<WindowFocused>,
) {
    let lost_focus = focus.read().any(|event| !event.focused);
    if keys.just_pressed(KeyCode::Escape) || lost_focus {
        cursor.grab_mode = CursorGrabMode::None;
        cursor.visible = true;
    } else if cursor.grab_mode == CursorGrabMode::None && mouse.just_pressed(MouseButton::Left) {
        // o `ButtonInput<MouseButton>` só recebe cliques dentro da janela
        cursor.grab_mode = CursorGrabMode::Locked;
        cursor.visible = false;
    }
}

/// Condição para girar e aproximar a câmera: só com o cursor travado.
fn cursor_locked(cursor: Single<&CursorOptions, With<PrimaryWindow>>) -> bool {
    cursor.grab_mode != CursorGrabMode::None
}

/// Posiciona a câmera em volta do jogador, pelo yaw, pitch e distância, olhando para ele.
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
    // a altura da câmera é target.y + distância · sen(pitch); o menor pitch que a deixa a
    // `MIN_HEIGHT_ABOVE_FLOOR` do chão é asen((altura mínima − target.y) / distância).
    // Só o pitch usado aqui sobe, o guardado fica como está: ao aproximar de novo, o −10° volta.
    let floor_pitch = ((MIN_HEIGHT_ABOVE_FLOOR - target.y) / settings.distance)
        .clamp(-1.0, 1.0)
        .asin();
    let pitch = settings.pitch.max(floor_pitch);
    // primeiro inclina para cima em volta do X (o `-pitch` leva o +Z para cima), depois gira
    // em volta do Y: o +Z vira (sen yaw · cos pitch, sen pitch, cos yaw · cos pitch)
    let rotation = Quat::from_euler(EulerRot::YXZ, settings.yaw, -pitch, 0.0);
    let offset = rotation * Vec3::Z * settings.distance;
    *transform = Transform::from_translation(target + offset).looking_at(target, Vec3::Y);
}
