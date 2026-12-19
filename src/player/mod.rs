use std::f32::consts::PI;
use std::time::Duration;

use avian3d::prelude::*;
use bevy::prelude::*;
use bevy_enhanced_input::prelude::Action;
use bevy_tnua::builtins::{
    TnuaBuiltinDash, TnuaBuiltinDashConfig, TnuaBuiltinJump, TnuaBuiltinJumpConfig,
    TnuaBuiltinWalk, TnuaBuiltinWalkConfig,
};
use bevy_tnua::prelude::*;
use bevy_tnua_avian3d::prelude::*;

mod animation;
mod attack;
mod input;

use animation::PlayerAnimationPlugin;
use attack::{AttackState, PlayerAttackPlugin, attack_sensor};
use input::{Dodge, Jump, Move, PlayerInputPlugin, player_actions};

/// Plugin do jogador: cria o personagem, o faz andar, pular e esquivar com o controle do Tnua,
/// atacar e anima o modelo.
pub struct PlayerPlugin;

impl Plugin for PlayerPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins((
            // controle do Tnua e a ponte com o Avian, no mesmo schedule da física
            TnuaControllerPlugin::<ControlScheme>::new(FixedUpdate),
            TnuaAvian3dPlugin::new(FixedUpdate),
            // ações de input (mover, pular, esquivar, atacar)
            PlayerInputPlugin,
            // animações do modelo (parado, correndo e rolando na esquiva)
            PlayerAnimationPlugin,
            // ataque com recarga, que dá dano no que estiver na frente
            PlayerAttackPlugin,
        ))
        .add_systems(Startup, spawn_player)
        // `walk` começa a alimentação das ações do frame, então roda antes de `jump` e `dodge`
        .add_systems(
            Update,
            (walk, jump, dodge).chain().in_set(TnuaUserControlsSystems),
        );
    }
}

/// Marca a entidade do jogador, para os sistemas conseguirem encontrá-la.
#[derive(Component)]
pub struct Player;

/// Os movimentos que o personagem sabe fazer: andar (a "base"), pular e dar um dash (ações).
#[derive(TnuaScheme)]
#[scheme(basis = TnuaBuiltinWalk)]
enum ControlScheme {
    Jump(TnuaBuiltinJump),
    Dash(TnuaBuiltinDash),
}

/// Recarga da esquiva: só dá para esquivar de novo quando o timer termina.
#[derive(Component)]
struct DodgeCooldown(Timer);

/// Esquiva em andamento: conta `DODGE_DURATION` a partir do começo do dash. Enquanto não
/// termina, o personagem está rolando e não ataca.
#[derive(Component)]
struct Dodging {
    timer: Timer,
    /// se no frame anterior o dash estava ativo, para perceber quando ele começa
    was_dashing: bool,
}

impl Dodging {
    /// Estado inicial: sem esquiva em andamento.
    fn new() -> Self {
        let mut timer = Timer::new(DODGE_DURATION, TimerMode::Once);
        timer.finish();
        Self {
            timer,
            was_dashing: false,
        }
    }

    /// Se o personagem ainda está no meio da esquiva.
    fn is_rolling(&self) -> bool {
        !self.timer.is_finished()
    }
}

// tamanho da cápsula: raio 0.5 e 1.0 de parte reta, 2.0 de altura no total
const CAPSULE_RADIUS: f32 = 0.5;
const CAPSULE_LENGTH: f32 = 1.0;

/// Arquivo do modelo do personagem, com a cena 0 do glTF.
const MODEL_PATH: &str = "models/warrior.gltf";

/// Escala do modelo: o Warrior tem ~2,9 de altura na pose do arquivo, e a cápsula tem 2,0.
const MODEL_SCALE: f32 = 2.0 / 2.9;

/// Quanto o modelo desce em relação ao centro do jogador: parado, o centro flutua ~1,55 acima
/// do chão visível (1,5 de flutuação a partir do topo do colisor do chão, que fica em 0,05).
/// A origem do modelo fica nos pés, então assim os pés encostam no chão.
const MODEL_OFFSET_Y: f32 = -1.55;

/// Giro do modelo em volta do Y: ele vem olhando para o +Z, e a frente do jogador é o -Z.
const MODEL_ROTATION_Y: f32 = PI;

/// Velocidade máxima de andar, em metros por segundo.
const WALK_SPEED: f32 = 5.0;

/// Altura do pulo, em metros (do centro do personagem parado até o centro no topo do pulo).
const JUMP_HEIGHT: f32 = 2.5;

/// Distância da esquiva, em metros.
const DODGE_DISTANCE: f32 = 4.0;

/// Velocidade durante a esquiva, em metros por segundo.
const DODGE_SPEED: f32 = 20.0;

/// Tempo de recarga depois de uma esquiva.
const DODGE_COOLDOWN: Duration = Duration::from_millis(600);

/// Quanto tempo a esquiva ocupa o personagem, a partir do começo do dash: é a duração da
/// rolagem (a animação usa este valor) e, durante ela, não dá para atacar.
const DODGE_DURATION: Duration = Duration::from_millis(500);

/// Cria o jogador: o Warrior, com uma cápsula invisível de colisor, que nasce no alto e cai até o chão.
fn spawn_player(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    mut configs: ResMut<Assets<ControlSchemeConfig>>,
) {
    // a recarga começa terminada, para a primeira esquiva já estar disponível
    let mut dodge_cooldown = Timer::new(DODGE_COOLDOWN, TimerMode::Once);
    dodge_cooldown.finish();

    // o `Handle` só aponta para o asset: o `AssetServer` carrega o arquivo em segundo plano
    let model: Handle<WorldAsset> =
        asset_server.load(GltfAssetLabel::Scene(0).from_asset(MODEL_PATH));

    commands.spawn((
        Player,
        // corpo dinâmico: sofre gravidade e colisões
        RigidBody::Dynamic,
        // suaviza a posição entre os passos fixos da física, para a câmera não tremer
        TransformInterpolation,
        // colisor de cápsula, invisível: quem aparece é o modelo
        Collider::capsule(CAPSULE_RADIUS, CAPSULE_LENGTH),
        // trava a rotação para o personagem não tombar, mas deixa virar em torno do Y
        LockedAxes::ROTATION_LOCKED.unlock_rotation_y(),
        // o controle do Tnua, que recebe os comandos de movimento
        TnuaController::<ControlScheme>::default(),
        TnuaConfig::<ControlScheme>(configs.add(ControlSchemeConfig {
            basis: TnuaBuiltinWalkConfig {
                // flutua 1.5 acima do chão: um pouco mais que o 1.0 do centro até a base
                float_height: 1.5,
                // velocidade quando o movimento desejado tem tamanho 1
                speed: WALK_SPEED,
                ..default()
            },
            jump: TnuaBuiltinJumpConfig {
                height: JUMP_HEIGHT,
                ..default()
            },
            dash: TnuaBuiltinDashConfig {
                // a direção chega com tamanho 1, então a distância é este multiplicador
                horizontal_distance: DODGE_DISTANCE,
                speed: DODGE_SPEED,
                // no fim do dash freia até a velocidade de andar
                brake_to_speed: WALK_SPEED,
                // sem tolerância: apertar no ar não guarda a esquiva para quando pousar
                input_buffer_time: 0.0,
                ..default()
            },
        })),
        // sensor que procura o chão embaixo do personagem
        TnuaAvian3dSensorShape(Collider::cylinder(CAPSULE_RADIUS - 0.01, 0.0)),
        DodgeCooldown(dodge_cooldown),
        Dodging::new(),
        // recarga e tempo desde o último ataque
        AttackState::new(),
        // as ações de input e suas teclas
        player_actions(),
        // nasce 4 metros acima do chão
        Transform::from_xyz(0.0, 4.0, 0.0),
        // sem malha, o jogador precisa da `Visibility` para o filho visível herdar dela
        Visibility::default(),
        children![
            // o modelo é filho, só visual: segue a posição e o giro do jogador
            (
                WorldAssetRoot(model),
                Transform::from_xyz(0.0, MODEL_OFFSET_Y, 0.0)
                    .with_rotation(Quat::from_rotation_y(MODEL_ROTATION_Y))
                    .with_scale(Vec3::splat(MODEL_SCALE)),
            ),
            // o sensor do golpe, na frente do jogador
            attack_sensor(),
        ],
    ));
}

/// Só o giro horizontal (em volta do Y) da câmera, sem a inclinação dela.
/// Sem câmera, não gira nada: o movimento segue os eixos do mundo.
/// Nos sistemas do `Update` a `Transform` da câmera ainda é a do fim do frame anterior (ela é
/// posicionada no `PostUpdate`): um frame de atraso que não faz diferença para a direção.
fn camera_yaw(camera: Option<&Transform>) -> Quat {
    camera.map_or(Quat::IDENTITY, |transform| {
        // na ordem YXZ o primeiro ângulo é o giro em volta do Y; o pitch e o roll ficam de fora
        let (yaw, _, _) = transform.rotation.to_euler(EulerRot::YXZ);
        Quat::from_rotation_y(yaw)
    })
}

/// Converte o valor de `Move` numa direção do mundo, relativa à câmera: y do input anda para
/// a frente dela (W para longe da câmera) e x para os lados (D para a direita dela).
/// Limita o tamanho a 1 para a diagonal não ser mais rápida.
fn move_direction(input: Vec2, camera_yaw: Quat) -> Vec3 {
    // a frente de uma câmera sem giro é o -Z e a direita é o +X
    (camera_yaw * Vec3::new(input.x, 0.0, -input.y)).clamp_length_max(1.0)
}

/// Manda a cada frame o comando de andar do Tnua, a partir do valor da ação `Move`.
fn walk(
    mut query: Query<&mut TnuaController<ControlScheme>, With<Player>>,
    movement: Single<&Action<Move>>,
    camera: Query<&Transform, With<Camera3d>>,
) {
    let Ok(mut controller) = query.single_mut() else {
        return;
    };
    let yaw = camera_yaw(camera.single().ok());
    let direction = move_direction(**movement.into_inner(), yaw);
    // começa a alimentação das ações deste frame: `jump` e `dodge` dão `action(...)`,
    // então precisam rodar depois deste sistema (o `.chain()` no plugin garante isso)
    controller.initiate_action_feeding();
    controller.basis = TnuaBuiltinWalk {
        // sem input: direção zero, o personagem para e fica de pé
        desired_motion: direction,
        // vira para onde anda; sem input fica `None` e mantém a direção atual
        desired_forward: Dir3::new(direction).ok(),
    };
}

/// Manda o comando de pulo do Tnua enquanto a ação `Jump` estiver acionada.
fn jump(
    mut query: Query<&mut TnuaController<ControlScheme>, With<Player>>,
    jump: Single<&Action<Jump>>,
) {
    let Ok(mut controller) = query.single_mut() else {
        return;
    };
    // segurar a tecla mantém a ação viva e o pulo fica mais alto; soltar encurta o pulo.
    // o padrão (`allow_in_air: false`) só deixa pular do chão: no ar não tem pulo duplo
    if **jump.into_inner() {
        controller.action(ControlScheme::Jump(Default::default()));
    }
}

/// Manda o comando de dash do Tnua enquanto a ação `Dodge` estiver acionada e a recarga tiver acabado.
fn dodge(
    mut query: Query<
        (
            &mut TnuaController<ControlScheme>,
            &Transform,
            &mut DodgeCooldown,
            &mut Dodging,
        ),
        With<Player>,
    >,
    dodge: Single<&Action<Dodge>>,
    movement: Single<&Action<Move>>,
    // o jogador não tem `Camera3d`: o `Without` só deixa explícito que são entidades diferentes
    camera: Query<&Transform, (With<Camera3d>, Without<Player>)>,
    time: Res<Time>,
) {
    let Ok((mut controller, transform, mut cooldown, mut dodging)) = query.single_mut() else {
        return;
    };
    let dashing = controller.action_discriminant() == Some(ControlSchemeActionDiscriminant::Dash);
    // enquanto o dash acontece o timer fica zerado: a recarga conta a partir do fim da esquiva
    if dashing {
        cooldown.0.reset();
    } else {
        cooldown.0.tick(time.delta());
    }
    // a esquiva conta a partir do começo do dash, no mesmo frame em que a rolagem começa
    if dashing && !dodging.was_dashing {
        dodging.timer.reset();
    }
    dodging.was_dashing = dashing;
    dodging.timer.tick(time.delta());

    if !**dodge.into_inner() {
        return;
    }
    // durante o pulo não esquiva: o Tnua ainda considera o personagem "no chão" no primeiro e
    // no último ~1 m do pulo, e o dash cancelaria o pulo no ar. O pulo só termina ao pousar.
    // (`ControlSchemeActionDiscriminant` é gerado pelo `#[derive(TnuaScheme)]`)
    let jumping = controller.action_discriminant() == Some(ControlSchemeActionDiscriminant::Jump);
    if jumping || !cooldown.0.is_finished() {
        // finge que alimentou: assim, segurar a tecla até o pulo ou a recarga acabar
        // não dispara outro dash
        controller.action_fake(ControlSchemeActionDiscriminant::Dash);
        return;
    }
    // na direção do movimento; parado, para a frente do personagem (o -Z dele, no plano XZ)
    let yaw = camera_yaw(camera.single().ok());
    let direction = Dir3::new(move_direction(**movement.into_inner(), yaw))
        .or_else(|_| Dir3::new(transform.forward().with_y(0.0)))
        .unwrap_or(Dir3::NEG_Z);
    // segurar a tecla não repete o dash: o Tnua só começa a ação de novo depois de soltar.
    // o padrão (`allow_in_air: false`) só deixa esquivar do chão
    controller.action(ControlScheme::Dash(TnuaBuiltinDash {
        displacement: *direction,
        desired_forward: Some(direction),
        ..default()
    }));
}
