use std::time::Duration;

use avian3d::prelude::*;
use bevy::prelude::*;

use crate::combat::{Damage, Health};

/// Raio do cilindro do boneco, em metros.
const DUMMY_RADIUS: f32 = 0.4;
/// Altura do boneco, em metros.
const DUMMY_HEIGHT: f32 = 2.0;
/// Topo do colisor do chão (metade da espessura de 0,1 m).
const FLOOR_TOP: f32 = 0.05;
/// Centro do boneco: 4 m à frente do jogador (-Z), com a base apoiada no chão.
const DUMMY_POSITION: Vec3 = Vec3::new(0.0, FLOOR_TOP + DUMMY_HEIGHT / 2.0, -4.0);
/// Vida inicial do boneco.
const DUMMY_HEALTH: f32 = 100.0;
/// Cor normal do boneco: laranja, bem diferente do verde do chão.
const DUMMY_COLOR: Color = Color::srgb(0.9, 0.45, 0.1);
/// Cor do boneco logo depois de levar um golpe.
const FLASH_COLOR: Color = Color::srgb(1.0, 0.0, 0.0);
/// Quanto tempo o boneco fica vermelho a cada golpe.
const FLASH_DURATION: Duration = Duration::from_millis(150);
/// Quanto tempo o boneco fica fora depois que a vida chega a zero.
const RESPAWN_DELAY: Duration = Duration::from_secs(3);

/// Plugin do boneco de treino, alvo dos golpes do jogador.
pub struct TrainingDummyPlugin;

impl Plugin for TrainingDummyPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, spawn_dummy)
            // em ordem: o piscar volta à cor normal, o boneco cai se a vida zerou, e quem já
            // caiu conta o tempo até voltar
            .add_systems(Update, (end_flash, knock_out, respawn).chain());
    }
}

/// Marca a entidade do boneco de treino.
#[derive(Component)]
struct TrainingDummy;

/// O boneco está vermelho porque levou um golpe; volta à cor normal quando o timer termina.
#[derive(Component)]
struct DamageFlash {
    timer: Timer,
}

/// O boneco caiu (vida zero): fica invisível e sem colisor até o timer terminar.
#[derive(Component)]
struct Respawning {
    timer: Timer,
}

/// Cria o boneco: um cilindro laranja, estático, com vida, que pisca quando leva dano.
fn spawn_dummy(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    commands
        .spawn((
            TrainingDummy,
            Mesh3d(meshes.add(Cylinder::new(DUMMY_RADIUS, DUMMY_HEIGHT))),
            // material só dele: mudar a cor não afeta mais nada
            MeshMaterial3d(materials.add(DUMMY_COLOR)),
            Transform::from_translation(DUMMY_POSITION),
            // corpo estático: o jogador esbarra nele e ele não se move
            RigidBody::Static,
            // colisor do mesmo tamanho do cilindro
            Collider::cylinder(DUMMY_RADIUS, DUMMY_HEIGHT),
            Health::new(DUMMY_HEALTH),
        ))
        // o boneco também vê o `Damage` que chega nele; quem tira a vida é o `combat`
        .observe(start_flash);
}

/// Troca a cor do material do boneco.
fn set_color(
    materials: &mut Assets<StandardMaterial>,
    material: &MeshMaterial3d<StandardMaterial>,
    color: Color,
) {
    if let Some(mut material) = materials.get_mut(&material.0) {
        material.base_color = color;
    }
}

/// Ao levar dano, o boneco fica vermelho. Só mexe na cor, então não importa se roda antes ou
/// depois do observer do `combat` que tira a vida. Um golpe durante o piscar recomeça o timer.
fn start_flash(
    damage: On<Damage>,
    query: Query<&MeshMaterial3d<StandardMaterial>, Without<Respawning>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut commands: Commands,
) {
    // caído, o boneco não reage (e nem deveria ser atingido, pois está sem colisor)
    let Ok(material) = query.get(damage.entity) else {
        return;
    };
    set_color(&mut materials, material, FLASH_COLOR);
    // inserir de novo substitui o componente antigo, recomeçando o timer
    commands.entity(damage.entity).insert(DamageFlash {
        timer: Timer::new(FLASH_DURATION, TimerMode::Once),
    });
}

/// Quando o timer do piscar termina, o boneco volta à cor normal.
fn end_flash(
    mut query: Query<(Entity, &mut DamageFlash, &MeshMaterial3d<StandardMaterial>)>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut commands: Commands,
    time: Res<Time>,
) {
    for (entity, mut flash, material) in &mut query {
        if flash.timer.tick(time.delta()).is_finished() {
            set_color(&mut materials, material, DUMMY_COLOR);
            commands.entity(entity).remove::<DamageFlash>();
        }
    }
}

/// Filtro do `knock_out`: bonecos de pé cuja vida mudou neste frame.
type StandingDummyHealthChanged = (With<TrainingDummy>, Changed<Health>, Without<Respawning>);

/// Quando a vida chega a zero, o boneco some: fica invisível, com o colisor desligado (o
/// sensor do golpe deixa de vê-lo) e começa a contar o tempo para voltar. Olha o `Health` depois
/// de mudar, em vez do evento, porque a ordem entre os observers do `Damage` não é garantida.
/// O `Without<Respawning>` impede que um boneco já caído caia de novo. Se ainda estiver
/// piscando, o `end_flash` continua contando e devolve a cor normal enquanto ele está fora.
fn knock_out(query: Query<(Entity, &Health), StandingDummyHealthChanged>, mut commands: Commands) {
    for (entity, health) in &query {
        if health.current > 0.0 {
            continue;
        }
        commands.entity(entity).insert((
            Visibility::Hidden,
            ColliderDisabled,
            Respawning {
                timer: Timer::new(RESPAWN_DELAY, TimerMode::Once),
            },
        ));
        info!("boneco caiu");
    }
}

/// Depois do tempo fora, o boneco volta no mesmo lugar, visível, com colisor e vida cheia.
fn respawn(
    mut query: Query<(Entity, &mut Respawning, &mut Health)>,
    mut commands: Commands,
    time: Res<Time>,
) {
    for (entity, mut respawning, mut health) in &mut query {
        if !respawning.timer.tick(time.delta()).is_finished() {
            continue;
        }
        health.current = health.max;
        commands
            .entity(entity)
            .remove::<(Respawning, ColliderDisabled)>()
            .insert(Visibility::Inherited);
        info!(
            "boneco voltou: vida {:.0}/{:.0}",
            health.current, health.max
        );
    }
}
