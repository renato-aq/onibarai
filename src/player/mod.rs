use avian3d::prelude::*;
use bevy::prelude::*;
use bevy_enhanced_input::prelude::Action;
use bevy_tnua::builtins::{
    TnuaBuiltinJump, TnuaBuiltinJumpConfig, TnuaBuiltinWalk, TnuaBuiltinWalkConfig,
};
use bevy_tnua::prelude::*;
use bevy_tnua_avian3d::prelude::*;

mod input;

use input::{Jump, Move, PlayerInputPlugin, player_actions};

/// Plugin do jogador: cria o personagem e o faz andar e pular com o controle do Tnua.
pub struct PlayerPlugin;

impl Plugin for PlayerPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins((
            // controle do Tnua e a ponte com o Avian, no mesmo schedule da física
            TnuaControllerPlugin::<ControlScheme>::new(FixedUpdate),
            TnuaAvian3dPlugin::new(FixedUpdate),
            // ações de input (mover, pular, esquivar)
            PlayerInputPlugin,
        ))
        .add_systems(Startup, spawn_player)
        // `walk` começa a alimentação das ações do frame, então roda antes de `jump`
        .add_systems(Update, (walk, jump).chain().in_set(TnuaUserControlsSystems));
    }
}

/// Marca a entidade do jogador, para os sistemas conseguirem encontrá-la.
#[derive(Component)]
pub struct Player;

/// Os movimentos que o personagem sabe fazer: andar (a "base") e pular (uma ação).
#[derive(TnuaScheme)]
#[scheme(basis = TnuaBuiltinWalk)]
enum ControlScheme {
    Jump(TnuaBuiltinJump),
}

// tamanho da cápsula: raio 0.5 e 1.0 de parte reta, 2.0 de altura no total
const CAPSULE_RADIUS: f32 = 0.5;
const CAPSULE_LENGTH: f32 = 1.0;

/// Velocidade máxima de andar, em metros por segundo.
const WALK_SPEED: f32 = 5.0;

/// Altura do pulo, em metros (do centro do personagem parado até o centro no topo do pulo).
const JUMP_HEIGHT: f32 = 2.5;

/// Cria o jogador: uma cápsula azulada que nasce no alto e cai até o chão.
fn spawn_player(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut configs: ResMut<Assets<ControlSchemeConfig>>,
) {
    // cápsula (o modelo de verdade vem no bloco 5)
    commands.spawn((
        Player,
        Mesh3d(meshes.add(Capsule3d::new(CAPSULE_RADIUS, CAPSULE_LENGTH))),
        MeshMaterial3d(materials.add(Color::srgb_u8(124, 144, 255))),
        // corpo dinâmico: sofre gravidade e colisões
        RigidBody::Dynamic,
        // colisor do mesmo tamanho da malha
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
        })),
        // sensor que procura o chão embaixo do personagem
        TnuaAvian3dSensorShape(Collider::cylinder(CAPSULE_RADIUS - 0.01, 0.0)),
        // as ações de input e suas teclas
        player_actions(),
        // nasce 4 metros acima do chão
        Transform::from_xyz(0.0, 4.0, 0.0),
    ));
}

/// Manda a cada frame o comando de andar do Tnua, a partir do valor da ação `Move`.
fn walk(
    mut query: Query<&mut TnuaController<ControlScheme>, With<Player>>,
    movement: Single<&Action<Move>>,
) {
    let Ok(mut controller) = query.single_mut() else {
        return;
    };
    // direções do mundo: x do input vira X, y do input vira -Z (W anda para longe da câmera);
    // limita o tamanho a 1 para a diagonal não ser mais rápida
    let input = **movement.into_inner();
    let direction = Vec3::new(input.x, 0.0, -input.y).clamp_length_max(1.0);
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
