use bevy::prelude::*;

/// Plugin com o que é comum a quem luta: a vida e o dano.
pub struct CombatPlugin;

impl Plugin for CombatPlugin {
    fn build(&self, app: &mut App) {
        app.add_observer(apply_damage);
    }
}

/// Vida de qualquer entidade que pode levar dano.
#[derive(Component)]
pub struct Health {
    /// vida atual; nunca passa de `max` nem fica abaixo de zero
    pub current: f32,
    /// vida máxima
    pub max: f32,
}

impl Health {
    /// Cria a vida cheia, com `current` igual a `max`.
    pub fn new(max: f32) -> Self {
        Self { current: max, max }
    }
}

/// Evento de dano, disparado na entidade atingida.
#[derive(EntityEvent)]
pub struct Damage {
    /// Quem leva o dano.
    pub entity: Entity,
    /// Quantos pontos de vida tirar.
    pub amount: f32,
}

/// Tira os pontos do `Health` de quem levou o dano, sem deixar abaixo de zero.
fn apply_damage(damage: On<Damage>, mut query: Query<&mut Health>) {
    let Ok(mut health) = query.get_mut(damage.entity) else {
        return;
    };
    health.current = (health.current - damage.amount).max(0.0);
    info!("vida {:.0}/{:.0}", health.current, health.max);
}
