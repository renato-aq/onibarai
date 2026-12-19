use std::time::Duration;

use avian3d::prelude::*;
use bevy::ecs::entity::EntityHashSet;
use bevy::prelude::*;
use bevy::window::{CursorGrabMode, CursorOptions, PrimaryWindow};
use bevy_enhanced_input::prelude::*;

use super::Dodging;
use super::input::Attack;
use crate::combat::{Damage, Health};

/// Plugin do ataque: começa um ataque a cada clique, respeitando a recarga, e dá dano em quem
/// estiver no sensor na frente do jogador durante a janela do golpe.
pub(super) struct PlayerAttackPlugin;

impl Plugin for PlayerAttackPlugin {
    fn build(&self, app: &mut App) {
        app.add_observer(start_attack)
            .add_observer(log_attack)
            // no `PreUpdate`, antes do Enhanced Input avaliar as ações: assim a recarga já está
            // em dia quando o `start_attack` (que roda junto com o Enhanced Input) a consulta
            .add_systems(PreUpdate, tick_attack.before(EnhancedInputSystems::Update))
            // o `CollidingEntities` é atualizado pela física (no `FixedPostUpdate`); no `Update`
            // ele já tem o resultado do último passo, e o `since_start` já avançou no `PreUpdate`
            .add_systems(Update, hit_targets);
    }
}

/// Estado do ataque do jogador: a recarga e quanto tempo passou desde o último ataque.
#[derive(Component)]
pub(super) struct AttackState {
    /// Recarga: só dá para atacar de novo quando o timer termina.
    cooldown: Timer,
    /// Tempo desde o começo do último ataque; `None` enquanto o jogador não atacou.
    pub(super) since_start: Option<Duration>,
    /// Quem já levou dano neste golpe: cada um só leva uma vez por golpe.
    hit: EntityHashSet,
}

impl AttackState {
    /// Estado inicial: a recarga começa terminada, para o primeiro ataque já estar disponível.
    pub(super) fn new() -> Self {
        let mut cooldown = Timer::new(ATTACK_COOLDOWN, TimerMode::Once);
        cooldown.finish();
        Self {
            cooldown,
            since_start: None,
            hit: EntityHashSet::default(),
        }
    }
}

/// Evento disparado na entidade do jogador quando um ataque começa.
#[derive(EntityEvent)]
pub(super) struct AttackStarted {
    /// O jogador que atacou.
    pub(super) entity: Entity,
}

/// Marca o sensor do golpe, filho do jogador.
#[derive(Component)]
struct AttackSensor;

/// Tempo de recarga entre dois ataques, contado a partir do começo do ataque.
const ATTACK_COOLDOWN: Duration = Duration::from_millis(600);

/// Começo da janela em que o golpe acerta, contado a partir do começo do ataque.
const HIT_WINDOW_START: Duration = Duration::from_millis(150);

/// Fim da janela em que o golpe acerta.
const HIT_WINDOW_END: Duration = Duration::from_millis(400);

/// Dano de cada golpe.
const DAMAGE_PER_HIT: f32 = 25.0;

/// Alcance do golpe à frente do centro do jogador, em metros.
const HIT_REACH: f32 = 1.5;

/// Largura e altura da caixa do sensor, em metros.
const HIT_WIDTH: f32 = 1.0;
const HIT_HEIGHT: f32 = 1.0;

/// Altura do sensor em relação ao centro do jogador: o tronco do Warrior fica ~0,6 m abaixo
/// do centro da cápsula, que flutua ~1,55 m acima do chão.
const HIT_OFFSET_Y: f32 = -0.6;

/// O sensor do golpe, para ser filho do jogador: uma caixa na frente dele (o -Z), na altura do
/// tronco, que gira junto com ele. Como `Sensor`, não empurra nada nem soma massa ao corpo, e o
/// Tnua ignora colisores filhos do próprio personagem. O `CollidingEntities` guarda quem está
/// encostando nela.
pub(super) fn attack_sensor() -> impl Bundle {
    (
        AttackSensor,
        Sensor,
        Collider::cuboid(HIT_WIDTH, HIT_HEIGHT, HIT_REACH),
        CollidingEntities::default(),
        // centrada na metade do alcance, para ir do centro do jogador até `HIT_REACH` à frente
        Transform::from_xyz(0.0, HIT_OFFSET_Y, -HIT_REACH / 2.0),
    )
}

/// Avança a recarga e o tempo desde o começo do último ataque.
fn tick_attack(mut query: Query<&mut AttackState>, time: Res<Time>) {
    for mut attack in &mut query {
        attack.cooldown.tick(time.delta());
        if let Some(elapsed) = attack.since_start.as_mut() {
            *elapsed += time.delta();
        }
    }
}

/// Começa um ataque quando a ação `Attack` começa (o clique), se o cursor estiver travado e a
/// recarga tiver acabado. O `Start` só vem uma vez por clique: segurar o botão não repete.
/// Este observer roda no `PreUpdate`, junto com o Enhanced Input, antes do `Update` onde a
/// câmera trava o cursor de novo: no clique que trava o cursor ele ainda está solto, e não ataca.
fn start_attack(
    start: On<Start<Attack>>,
    mut query: Query<(&mut AttackState, &Dodging)>,
    cursor: Query<&CursorOptions, With<PrimaryWindow>>,
    mut commands: Commands,
) {
    // sem janela ou com o cursor solto, o clique não é ataque
    let locked = cursor
        .single()
        .is_ok_and(|cursor| cursor.grab_mode != CursorGrabMode::None);
    if !locked {
        return;
    }
    // o alvo do evento é a entidade do contexto, ou seja, o próprio jogador
    let Ok((mut attack, dodging)) = query.get_mut(start.context) else {
        return;
    };
    // no meio da esquiva o clique é ignorado: não ataca nem começa a recarga
    if dodging.is_rolling() || !attack.cooldown.is_finished() {
        return;
    }
    attack.cooldown.reset();
    attack.since_start = Some(Duration::ZERO);
    // golpe novo: ninguém foi atingido ainda
    attack.hit.clear();
    commands.trigger(AttackStarted {
        entity: start.context,
    });
}

/// Registra no log cada ataque que começa.
fn log_attack(_attack: On<AttackStarted>) {
    info!("ataque!");
}

/// Durante a janela do golpe, dispara `Damage` em quem tem `Health` e está no sensor, uma vez
/// por golpe. Quem tira a vida é o `combat`: o jogador só dispara o evento.
fn hit_targets(
    sensors: Query<(&CollidingEntities, &ChildOf), With<AttackSensor>>,
    mut attackers: Query<&mut AttackState>,
    targets: Query<(), With<Health>>,
    mut commands: Commands,
) {
    for (colliding, child_of) in &sensors {
        let Ok(mut attack) = attackers.get_mut(child_of.parent()) else {
            continue;
        };
        let in_window = attack
            .since_start
            .is_some_and(|elapsed| (HIT_WINDOW_START..=HIT_WINDOW_END).contains(&elapsed));
        if !in_window {
            continue;
        }
        for &entity in colliding.iter() {
            // `insert` devolve `false` se a entidade já foi atingida neste golpe
            if targets.contains(entity) && attack.hit.insert(entity) {
                commands.trigger(Damage {
                    entity,
                    amount: DAMAGE_PER_HIT,
                });
            }
        }
    }
}
