use std::time::Duration;

use bevy::prelude::*;
use bevy::window::{CursorGrabMode, CursorOptions, PrimaryWindow};
use bevy_enhanced_input::prelude::*;

use super::input::Attack;

/// Plugin do ataque: começa um ataque a cada clique, respeitando a recarga.
pub(super) struct PlayerAttackPlugin;

impl Plugin for PlayerAttackPlugin {
    fn build(&self, app: &mut App) {
        app.add_observer(start_attack)
            .add_observer(log_attack)
            // no `PreUpdate`, antes do Enhanced Input avaliar as ações: assim a recarga já está
            // em dia quando o `start_attack` (que roda junto com o Enhanced Input) a consulta
            .add_systems(PreUpdate, tick_attack.before(EnhancedInputSystems::Update));
    }
}

/// Estado do ataque do jogador: a recarga e quanto tempo passou desde o último ataque.
#[derive(Component)]
pub(super) struct AttackState {
    /// Recarga: só dá para atacar de novo quando o timer termina.
    cooldown: Timer,
    /// Tempo desde o começo do último ataque; `None` enquanto o jogador não atacou.
    pub(super) since_start: Option<Duration>,
}

impl AttackState {
    /// Estado inicial: a recarga começa terminada, para o primeiro ataque já estar disponível.
    pub(super) fn new() -> Self {
        let mut cooldown = Timer::new(ATTACK_COOLDOWN, TimerMode::Once);
        cooldown.finish();
        Self {
            cooldown,
            since_start: None,
        }
    }
}

/// Evento disparado na entidade do jogador quando um ataque começa.
#[derive(EntityEvent)]
pub(super) struct AttackStarted {
    /// O jogador que atacou.
    pub(super) entity: Entity,
}

/// Tempo de recarga entre dois ataques, contado a partir do começo do ataque.
const ATTACK_COOLDOWN: Duration = Duration::from_millis(600);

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
    mut query: Query<&mut AttackState>,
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
    let Ok(mut attack) = query.get_mut(start.context) else {
        return;
    };
    if !attack.cooldown.is_finished() {
        return;
    }
    attack.cooldown.reset();
    attack.since_start = Some(Duration::ZERO);
    commands.trigger(AttackStarted {
        entity: start.context,
    });
}

/// Registra no log cada ataque que começa.
fn log_attack(_attack: On<AttackStarted>) {
    info!("ataque!");
}
