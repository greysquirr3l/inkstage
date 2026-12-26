//! One camera that glides between a scene's shots and never holds quite still.

use bevy::{
    core_pipeline::tonemapping::{DebandDither, Tonemapping},
    prelude::*,
};
use inkstage_story::{Direction, Effect, Shot};

use crate::{
    Phase,
    assets::SceneAsset,
    director::Cue,
    stage::{Stage, smooth},
};

const GLIDE_SECONDS: f32 = 1.1;
const SHAKE_SECONDS: f32 = 0.5;
/// How far the view leans towards the pointer, in metres.
const LEAN: Vec2 = Vec2::new(0.45, 0.2);
/// Narrower windows than this widen the lens, so phones still see the actors.
const NARROWEST: f32 = 0.85;

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, |mut commands: Commands| {
        // No tonemapping: drawings should keep the exact colours they were painted in.
        commands.spawn((
            Camera3d::default(),
            Tonemapping::None,
            DebandDither::Disabled,
            Operator::default(),
        ));
    })
    .add_systems(Update, follow_cues.in_set(Phase::Act))
    .add_systems(Update, film.in_set(Phase::Draw));
}

#[derive(Component)]
struct Operator {
    from: Shot,
    to: Shot,
    glide: f32,
    shake: f32,
    lean: Vec2,
    openings_seen: u32,
}

impl Default for Operator {
    fn default() -> Self {
        let shot = Shot {
            eye: [0.0, 2.0, 8.0],
            target: [0.0, 1.5, 0.0],
            fov: 40.0,
        };
        Self {
            from: shot,
            to: shot,
            glide: 1.0,
            shake: 0.0,
            lean: Vec2::ZERO,
            openings_seen: 0,
        }
    }
}

impl Operator {
    fn framing(&self) -> Shot {
        let t = smooth(self.glide);
        let mix = |a: [f32; 3], b: [f32; 3]| Vec3::from(a).lerp(b.into(), t).to_array();
        Shot {
            eye: mix(self.from.eye, self.to.eye),
            target: mix(self.from.target, self.to.target),
            fov: self.from.fov.lerp(self.to.fov, t),
        }
    }
}

fn follow_cues(
    mut cues: MessageReader<Cue>,
    stage: Res<Stage>,
    scenes: Res<Assets<SceneAsset>>,
    mut operator: Single<&mut Operator>,
) {
    let scene = scenes.get(stage.scene());
    if !stage.is_changing()
        && operator.openings_seen != stage.openings()
        && let Some(wide) = scene.and_then(|scene| scene.spec.shots.get("wide"))
    {
        operator.openings_seen = stage.openings();
        operator.glide = 1.0;
        operator.from = *wide;
        operator.to = *wide;
    }
    for Cue(direction) in cues.read() {
        match direction {
            Direction::Shot(name) => {
                let Some(shot) = scene.and_then(|scene| scene.spec.shots.get(name)) else {
                    warn!("this scene has no shot `{name}`");
                    continue;
                };
                operator.from = operator.framing();
                operator.to = *shot;
                operator.glide = 0.0;
            }
            Direction::Fx(Effect::Shake) => operator.shake = SHAKE_SECONDS,
            _ => {}
        }
    }
}

fn film(
    time: Res<Time>,
    window: Single<&Window>,
    camera: Single<(&mut Operator, &mut Transform, &mut Projection)>,
) {
    let (mut operator, mut at, mut projection) = camera.into_inner();
    let (now, delta) = (time.elapsed_secs(), time.delta_secs());
    operator.glide = (operator.glide + delta / GLIDE_SECONDS).min(1.0);
    operator.shake = (operator.shake - delta).max(0.0);

    let pointer = window.cursor_position().map_or(Vec2::ZERO, |cursor| {
        (cursor / window.size().max(Vec2::ONE) - 0.5) * Vec2::new(2.0, -2.0)
    });
    operator.lean = operator.lean.lerp(pointer * LEAN, (delta * 4.0).min(1.0));

    let shot = operator.framing();
    let breath = Vec2::new((now * 0.37).sin() * 0.09, (now * 0.53).sin() * 0.04);
    let jolt = Vec2::new((now * 71.0).sin(), (now * 93.0).cos()) * operator.shake * 0.25;
    let eye = Vec3::from(shot.eye) + (operator.lean + breath + jolt).extend(0.0);
    let target = Vec3::from(shot.target) + (jolt * 0.6).extend(0.0);
    *at = Transform::from_translation(eye).looking_at(target, Vec3::Y);

    if let Projection::Perspective(lens) = projection.as_mut() {
        let aspect = window.width() / window.height().max(1.0);
        let widen = (NARROWEST / aspect.max(0.1)).max(1.0);
        lens.fov = 2.0 * ((shot.fov.to_radians() / 2.0).tan() * widen).atan();
    }
}
