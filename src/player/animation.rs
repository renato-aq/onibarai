use std::time::Duration;

use avian3d::prelude::*;
use bevy::prelude::*;
use bevy::world_serialization::WorldInstanceReady;

use bevy_tnua::prelude::*;

use super::{ControlScheme, ControlSchemeActionDiscriminant, MODEL_PATH, Player};

/// Plugin das animações do jogador: `Idle` parado, `Run` andando e `Roll` na esquiva.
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
    roll: AnimationNodeIndex,
}

// índices das animações no `warrior.gltf` (a lista `animations` do arquivo, em ordem):
// 0 Death, 1 Idle, ..., 7 Roll, 8 Run
const IDLE_ANIMATION: usize = 1;
const ROLL_ANIMATION: usize = 7;
const RUN_ANIMATION: usize = 8;

/// Velocidade horizontal, em metros por segundo, a partir da qual o personagem corre.
/// Andar é 5 m/s; abaixo de 0,5 m/s conta como parado.
const RUN_THRESHOLD: f32 = 0.5;

/// Duração da transição suave entre `Idle` e `Run`.
const TRANSITION_DURATION: Duration = Duration::from_millis(200);

/// Duração da transição para o `Roll`: curta, para a rolagem começar junto com o dash.
const ROLL_TRANSITION_DURATION: Duration = Duration::from_millis(50);

/// Velocidade de reprodução do `Roll`. O clipe tem 1,0 s e o dash dura ~0,25 s: no dobro da
/// velocidade a rolagem leva 0,5 s, termina pouco depois do dash e antes da recarga (0,6 s)
/// liberar a próxima esquiva. Mais rápido que isso a rolagem fica corrida demais.
const ROLL_SPEED: f32 = 2.0;

/// Monta o grafo com `Idle`, `Run` e `Roll` e guarda o `Handle` e os nós num resource.
fn load_animations(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    mut graphs: ResMut<Assets<AnimationGraph>>,
) {
    // cada `Handle` aponta para uma animação do arquivo, carregada em segundo plano
    let clips = [IDLE_ANIMATION, RUN_ANIMATION, ROLL_ANIMATION]
        .map(|index| asset_server.load(GltfAssetLabel::Animation(index).from_asset(MODEL_PATH)));
    let (graph, nodes) = AnimationGraph::from_clips(clips);

    commands.insert_resource(PlayerAnimations {
        graph: graphs.add(graph),
        idle: nodes[0],
        run: nodes[1],
        roll: nodes[2],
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

/// A cada frame escolhe a animação do jogador: `Roll` quando um dash começa e, fora dele,
/// `Idle` ou `Run` pela velocidade horizontal.
fn choose_animation(
    animations: Res<PlayerAnimations>,
    player: Query<(&LinearVelocity, &TnuaController<ControlScheme>), With<Player>>,
    mut animation_players: Query<(&mut AnimationPlayer, &mut AnimationTransitions)>,
    // se no frame anterior o dash estava ativo, para perceber quando ele começa
    mut was_dashing: Local<bool>,
) {
    let Ok((velocity, controller)) = player.single() else {
        return;
    };
    // o dash só vira a ação atual do Tnua quando começa de fato: shift na recarga,
    // no pulo ou no ar não chega aqui
    let dashing = controller.action_discriminant() == Some(ControlSchemeActionDiscriminant::Dash);
    let dash_started = dashing && !*was_dashing;
    *was_dashing = dashing;

    // só X e Z: no pulo a velocidade vertical não conta
    let horizontal_speed = velocity.0.with_y(0.0).length();
    let wanted = if horizontal_speed > RUN_THRESHOLD {
        animations.run
    } else {
        animations.idle
    };

    for (mut player, mut transitions) in &mut animation_players {
        if dash_started {
            // uma vez só, sem `.repeat()`; o `play` recomeça o clipe do início
            transitions
                .play(&mut player, animations.roll, ROLL_TRANSITION_DURATION)
                .set_speed(ROLL_SPEED);
            continue;
        }
        // enquanto o `Roll` não termina, `Idle` e `Run` esperam
        let rolling = transitions.get_main_animation() == Some(animations.roll)
            && player
                .animation(animations.roll)
                .is_some_and(|roll| !roll.is_finished());
        if rolling {
            continue;
        }
        // se já está tocando, não reinicia
        if transitions.get_main_animation() == Some(wanted) {
            continue;
        }
        transitions
            .play(&mut player, wanted, TRANSITION_DURATION)
            .repeat();
    }
}
