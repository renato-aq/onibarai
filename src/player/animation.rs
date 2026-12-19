use std::time::Duration;

use avian3d::prelude::*;
use bevy::prelude::*;
use bevy::world_serialization::WorldInstanceReady;

use super::{MODEL_PATH, Player};

/// Plugin das animações do jogador: `Idle` parado e `Run` andando.
pub(super) struct PlayerAnimationPlugin;

impl Plugin for PlayerAnimationPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, load_animations)
            // global: o evento de cena pronta chega no filho com o modelo, não no `Player`
            .add_observer(start_animation)
            .add_systems(Update, choose_animation);
    }
}

/// O grafo de animações do Warrior e os nós de cada animação dentro dele.
#[derive(Resource)]
struct PlayerAnimations {
    graph: Handle<AnimationGraph>,
    idle: AnimationNodeIndex,
    run: AnimationNodeIndex,
}

// índices das animações no `warrior.gltf` (a lista `animations` do arquivo, em ordem):
// 0 Death, 1 Idle, ..., 8 Run
const IDLE_ANIMATION: usize = 1;
const RUN_ANIMATION: usize = 8;

/// Velocidade horizontal, em metros por segundo, a partir da qual o personagem corre.
/// Andar é 5 m/s; abaixo de 0,5 m/s conta como parado.
const RUN_THRESHOLD: f32 = 0.5;

/// Duração da transição suave entre `Idle` e `Run`.
const TRANSITION_DURATION: Duration = Duration::from_millis(200);

/// Monta o grafo com `Idle` e `Run` e guarda o `Handle` e os nós num resource.
fn load_animations(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    mut graphs: ResMut<Assets<AnimationGraph>>,
) {
    // cada `Handle` aponta para uma animação do arquivo, carregada em segundo plano
    let clips = [IDLE_ANIMATION, RUN_ANIMATION]
        .map(|index| asset_server.load(GltfAssetLabel::Animation(index).from_asset(MODEL_PATH)));
    let (graph, nodes) = AnimationGraph::from_clips(clips);

    commands.insert_resource(PlayerAnimations {
        graph: graphs.add(graph),
        idle: nodes[0],
        run: nodes[1],
    });
}

/// Quando a cena do modelo do jogador termina de carregar, liga o grafo ao `AnimationPlayer`
/// que a Bevy criou dentro dela e começa em `Idle`, em loop.
fn start_animation(
    ready: On<WorldInstanceReady>,
    mut commands: Commands,
    animations: Res<PlayerAnimations>,
    parents: Query<&ChildOf>,
    players: Query<(), With<Player>>,
    children: Query<&Children>,
    mut animation_players: Query<&mut AnimationPlayer>,
) {
    // só a cena que é filha do jogador: outras cenas (de outros modelos) ficam de fora
    let is_player_model = parents
        .get(ready.entity)
        .is_ok_and(|child_of| players.contains(child_of.parent()));
    if !is_player_model {
        return;
    }

    // o glTF põe o `AnimationPlayer` na raiz animada, em algum lugar entre os descendentes
    let Some(entity) = children
        .iter_descendants(ready.entity)
        .find(|&entity| animation_players.contains(entity))
    else {
        return;
    };
    let Ok(mut player) = animation_players.get_mut(entity) else {
        return;
    };

    // as transições precisam ficar na mesma entidade do `AnimationPlayer`
    let mut transitions = AnimationTransitions::new();
    transitions
        .play(&mut player, animations.idle, Duration::ZERO)
        .repeat();

    commands
        .entity(entity)
        .insert((AnimationGraphHandle(animations.graph.clone()), transitions));
}

/// A cada frame escolhe `Idle` ou `Run` pela velocidade horizontal do jogador.
fn choose_animation(
    animations: Res<PlayerAnimations>,
    velocity: Query<&LinearVelocity, With<Player>>,
    mut animation_players: Query<(&mut AnimationPlayer, &mut AnimationTransitions)>,
) {
    let Ok(velocity) = velocity.single() else {
        return;
    };
    // só X e Z: no pulo a velocidade vertical não conta
    let horizontal_speed = velocity.0.with_y(0.0).length();
    let wanted = if horizontal_speed > RUN_THRESHOLD {
        animations.run
    } else {
        animations.idle
    };

    for (mut player, mut transitions) in &mut animation_players {
        // se já está tocando, não reinicia
        if transitions.get_main_animation() == Some(wanted) {
            continue;
        }
        transitions
            .play(&mut player, wanted, TRANSITION_DURATION)
            .repeat();
    }
}
