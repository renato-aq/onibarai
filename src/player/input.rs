use bevy::prelude::*;
use bevy_enhanced_input::prelude::*;

use super::Player;

/// Plugin das ações de input do jogador: registra o contexto e reage às ações.
/// O `EnhancedInputPlugin` é adicionado no `main.rs`, antes deste.
pub(super) struct PlayerInputPlugin;

impl Plugin for PlayerInputPlugin {
    fn build(&self, app: &mut App) {
        // o próprio `Player` é o contexto de input (não precisamos trocar de contexto)
        app.add_input_context::<Player>()
            .add_observer(log_jump)
            .add_observer(log_dodge)
            .add_systems(Update, log_move);
    }
}

/// Andar: eixo 2D (x = lados, y = frente/trás).
#[derive(InputAction)]
#[action_output(Vec2)]
pub(super) struct Move;

/// Pular: botão (apertado ou não).
#[derive(InputAction)]
#[action_output(bool)]
pub(super) struct Jump;

/// Esquivar: botão (apertado ou não).
#[derive(InputAction)]
#[action_output(bool)]
pub(super) struct Dodge;

/// Atacar: botão (apertado ou não).
#[derive(InputAction)]
#[action_output(bool)]
pub(super) struct Attack;

/// As ações do jogador e suas teclas, para colocar na entidade do jogador.
pub(super) fn player_actions() -> impl Bundle {
    related!(Actions<Player>[
        (
            Action::<Move>::new(),
            // cada tecla vira um eixo: D = +x, A = -x, W = +y, S = -y
            related!(Bindings[
                (Binding::from(KeyCode::KeyW), SwizzleAxis::YXZ),
                (Binding::from(KeyCode::KeyA), Negate::all()),
                (Binding::from(KeyCode::KeyS), Negate::all(), SwizzleAxis::YXZ),
                Binding::from(KeyCode::KeyD),
            ]),
        ),
        (
            Action::<Jump>::new(),
            related!(Bindings[Binding::from(KeyCode::Space)]),
        ),
        (
            Action::<Dodge>::new(),
            related!(Bindings[Binding::from(KeyCode::ShiftLeft)]),
        ),
        (
            Action::<Attack>::new(),
            related!(Bindings[Binding::from(MouseButton::Left)]),
        ),
    ])
}

/// Registra no log quando o pulo começa (tecla apertada).
fn log_jump(_jump: On<Start<Jump>>) {
    info!("ação: Jump");
}

/// Registra no log quando a esquiva começa (tecla apertada).
fn log_dodge(_dodge: On<Start<Dodge>>) {
    info!("ação: Dodge");
}

/// Registra no log o valor de `Move`, só quando ele muda.
fn log_move(movement: Single<&Action<Move>>, mut last: Local<Vec2>) {
    let value = **movement.into_inner();
    if value != *last {
        info!("ação: Move = {value}");
        *last = value;
    }
}
