use bevy::prelude::*;

/// Plugin com o que é comum a quem luta. Por enquanto só define o `Health`;
/// o evento de dano chega numa próxima etapa.
pub struct CombatPlugin;

impl Plugin for CombatPlugin {
    fn build(&self, _app: &mut App) {}
}

/// Vida de qualquer entidade que pode levar dano.
/// O `Reflect` deixa a vida visível em ferramentas de inspeção do Bevy.
#[derive(Component, Reflect)]
pub struct Health {
    /// vida atual; nunca passa de `max`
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
