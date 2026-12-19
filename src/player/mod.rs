use avian3d::prelude::*;
use bevy::prelude::*;
use bevy_tnua::builtins::{TnuaBuiltinWalk, TnuaBuiltinWalkConfig};
use bevy_tnua::prelude::*;
use bevy_tnua_avian3d::prelude::*;

mod input;

use input::{PlayerInputPlugin, player_actions};

/// Plugin do jogador: cria o personagem e o mantém de pé com o controle do Tnua.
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
        .add_systems(Update, stand_still.in_set(TnuaUserControlsSystems));
    }
}

/// Marca a entidade do jogador, para os sistemas conseguirem encontrá-la.
#[derive(Component)]
pub struct Player;

/// Os movimentos que o personagem sabe fazer: por enquanto, só andar (a "base").
#[derive(TnuaScheme)]
#[scheme(basis = TnuaBuiltinWalk)]
enum ControlScheme {}

// tamanho da cápsula: raio 0.5 e 1.0 de parte reta, 2.0 de altura no total
const CAPSULE_RADIUS: f32 = 0.5;
const CAPSULE_LENGTH: f32 = 1.0;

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
        // trava a rotação para o personagem não tombar
        LockedAxes::ROTATION_LOCKED,
        // o controle do Tnua, que recebe os comandos de movimento
        TnuaController::<ControlScheme>::default(),
        TnuaConfig::<ControlScheme>(configs.add(ControlSchemeConfig {
            basis: TnuaBuiltinWalkConfig {
                // flutua 1.5 acima do chão: um pouco mais que o 1.0 do centro até a base
                float_height: 1.5,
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

/// Manda a cada frame o comando de "ficar parado", para o Tnua manter o personagem de pé.
fn stand_still(mut query: Query<&mut TnuaController<ControlScheme>, With<Player>>) {
    let Ok(mut controller) = query.single_mut() else {
        return;
    };
    controller.initiate_action_feeding();
    // sem input ainda: velocidade desejada zero
    controller.basis = TnuaBuiltinWalk {
        desired_motion: Vec3::ZERO,
        ..default()
    };
}
