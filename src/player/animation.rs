use std::time::Duration;

use avian3d::prelude::*;
use bevy::prelude::*;
use bevy::world_serialization::WorldInstanceReady;

use bevy_tnua::prelude::*;

use super::attack::AttackStarted;
use super::{ControlScheme, ControlSchemeActionDiscriminant, DODGE_DURATION, MODEL_PATH, Player};

/// Plugin das animações do jogador: `Idle` parado, `Run` andando, `Roll` na esquiva e
/// `Sword_Attack` no ataque.
pub(super) struct PlayerAnimationPlugin;

impl Plugin for PlayerAnimationPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, load_animations)
            // global: o evento de cena pronta chega no filho com o modelo, não no `Player`
            .add_observer(start_animation)
            .add_observer(play_attack)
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
    attack: AnimationNodeIndex,
}

/// Marca o `AnimationPlayer` do modelo do jogador, para as animações dele não mexerem em
/// outros modelos animados.
#[derive(Component)]
struct PlayerAnimator;

// índices das animações no `warrior.gltf` (a lista `animations` do arquivo, em ordem):
// 0 Death, 1 Idle, ..., 7 Roll, 8 Run, ..., 10 Sword_Attack
const IDLE_ANIMATION: usize = 1;
const ROLL_ANIMATION: usize = 7;
const RUN_ANIMATION: usize = 8;
const ATTACK_ANIMATION: usize = 10;

/// Velocidade horizontal, em metros por segundo, a partir da qual o personagem corre.
/// Andar é 5 m/s; abaixo de 0,5 m/s conta como parado.
const RUN_THRESHOLD: f32 = 0.5;

/// Duração da transição suave entre `Idle` e `Run`.
const TRANSITION_DURATION: Duration = Duration::from_millis(200);

/// Duração da transição para o `Roll` e o `Sword_Attack`: curta, para a animação começar junto
/// com o dash ou com o clique.
const ONE_SHOT_TRANSITION_DURATION: Duration = Duration::from_millis(50);

/// Duração do clipe `Roll` no arquivo, em segundos.
const ROLL_CLIP_SECONDS: f32 = 1.0;

/// Velocidade de reprodução do `Roll`: a rolagem dura exatamente a esquiva (`DODGE_DURATION`,
/// 0,5 s, o dobro da velocidade), tempo em que o jogador também não ataca.
const ROLL_SPEED: f32 = ROLL_CLIP_SECONDS / DODGE_DURATION.as_secs_f32();

/// Velocidade de reprodução do `Sword_Attack`. O clipe tem 0,83 s e a recarga do ataque é de
/// 0,6 s: precisa de pelo menos 0,83 / 0,6 ≈ 1,39. Em 1,5 o golpe leva ~0,56 s e termina antes
/// de a recarga liberar o próximo, então um ataque novo nunca corta o anterior no meio.
const ATTACK_SPEED: f32 = 1.5;

/// Monta o grafo com `Idle`, `Run`, `Roll` e `Sword_Attack` e guarda o `Handle` e os nós num resource.
fn load_animations(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    mut graphs: ResMut<Assets<AnimationGraph>>,
) {
    // cada `Handle` aponta para uma animação do arquivo, carregada em segundo plano
    let clips = [
        IDLE_ANIMATION,
        RUN_ANIMATION,
        ROLL_ANIMATION,
        ATTACK_ANIMATION,
    ]
    .map(|index| asset_server.load(GltfAssetLabel::Animation(index).from_asset(MODEL_PATH)));
    let (graph, nodes) = AnimationGraph::from_clips(clips);

    commands.insert_resource(PlayerAnimations {
        graph: graphs.add(graph),
        idle: nodes[0],
        run: nodes[1],
        roll: nodes[2],
        attack: nodes[3],
    });
}

/// Quando a cena do modelo do jogador termina de carregar, liga o grafo ao `AnimationPlayer`
/// que a Bevy criou dentro dela, marca esse `AnimationPlayer` como o do jogador e começa em
/// `Idle`, em loop.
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

    commands.entity(entity).insert((
        PlayerAnimator,
        AnimationGraphHandle(animations.graph.clone()),
        transitions,
    ));
}

/// Quando um ataque começa, toca o `Sword_Attack` uma vez. Roda no `PreUpdate`, junto com o
/// evento; o `choose_animation` do `Update` depois o deixa terminar.
/// Se uma esquiva começar durante o golpe, o `Roll` toma o lugar; o contrário não acontece,
/// porque no meio da esquiva o ataque não começa.
fn play_attack(
    _attack: On<AttackStarted>,
    animations: Res<PlayerAnimations>,
    mut animator: Query<(&mut AnimationPlayer, &mut AnimationTransitions), With<PlayerAnimator>>,
) {
    let Ok((mut player, mut transitions)) = animator.single_mut() else {
        return;
    };
    // uma vez só, sem `.repeat()`; o `play` recomeça o clipe do início
    transitions
        .play(&mut player, animations.attack, ONE_SHOT_TRANSITION_DURATION)
        .set_speed(ATTACK_SPEED);
}

/// A cada frame escolhe a animação do jogador: `Roll` quando um dash começa e, fora do `Roll` e
/// do `Sword_Attack`, `Idle` ou `Run` pela velocidade horizontal.
fn choose_animation(
    animations: Res<PlayerAnimations>,
    player: Query<(&LinearVelocity, &TnuaController<ControlScheme>), With<Player>>,
    mut animator: Query<(&mut AnimationPlayer, &mut AnimationTransitions), With<PlayerAnimator>>,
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

    let Ok((mut player, mut transitions)) = animator.single_mut() else {
        return;
    };
    if dash_started {
        // uma vez só, sem `.repeat()`; o `play` recomeça o clipe do início
        transitions
            .play(&mut player, animations.roll, ONE_SHOT_TRANSITION_DURATION)
            .set_speed(ROLL_SPEED);
        return;
    }
    // enquanto o `Roll` ou o `Sword_Attack` não termina, `Idle` e `Run` esperam
    let main = transitions.get_main_animation();
    let one_shot_playing = (main == Some(animations.roll) || main == Some(animations.attack))
        && main
            .and_then(|node| player.animation(node))
            .is_some_and(|animation| !animation.is_finished());
    if one_shot_playing {
        return;
    }
    // se já está tocando, não reinicia
    if main == Some(wanted) {
        return;
    }
    transitions
        .play(&mut player, wanted, TRANSITION_DURATION)
        .repeat();
}
