//! Drawn performers: they enter, walk, strike poses and flip through frames.

use bevy::prelude::*;
use inkstage_story::{Blend, Direction, Id, Place, Side};

use crate::{
    Phase,
    assets::{ActorAsset, SceneAsset, actor_path},
    director::{Cue, Director},
    stage::{Canvas, Picture, Prop, Stage, drawing, smooth},
};

const IDLE: &str = "idle";
const WALK: &str = "walk";
const TALK: &str = "talk";

pub fn plugin(app: &mut App) {
    // Entering is spawned first, so a `move` in the same breath finds the actor.
    app.add_systems(Update, (enter, take_direction).chain().in_set(Phase::Act))
        .add_systems(
            Update,
            (walk, perform, cast_shadows).chain().in_set(Phase::Draw),
        );
}

#[derive(Component)]
struct Actor {
    id: Id,
    sheet: Handle<ActorAsset>,
    side: Side,
    /// How they stand when nothing else is going on.
    stance: Option<Id>,
    /// A one-off animation, which gives way to the stance when it ends.
    act: Option<Id>,
    journey: Option<Journey>,
    showing: Option<Id>,
    clock: f32,
}

struct Journey {
    from: Vec3,
    to: Vec3,
    gone: f32,
    seconds: f32,
    then_leave: bool,
}

/// The soft patch of dark under an actor's feet.
#[derive(Component)]
struct ShadowOf(Entity);

/// Turns a place in the script into a spot on the current set.
fn find(place: &Place, scene: Option<&SceneAsset>, depth: f32) -> Vec3 {
    match place {
        Place::Point { x, y } => Vec3::new(*x, *y, depth),
        Place::Mark(mark) => {
            let spot = scene.and_then(|scene| scene.spec.marks.get(mark));
            spot.map_or_else(
                || {
                    warn!("this scene has no mark `{mark}`");
                    Vec3::new(0.0, 0.0, depth)
                },
                |spot| Vec3::from(*spot),
            )
        }
    }
}

fn enter(
    mut cues: MessageReader<Cue>,
    stage: Res<Stage>,
    scenes: Res<Assets<SceneAsset>>,
    assets: Res<AssetServer>,
    canvas: Res<Canvas>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut commands: Commands,
    actors: Query<(Entity, &Actor)>,
) {
    for Cue(direction) in cues.read() {
        let Direction::Enter { actor: id, at } = direction else {
            continue;
        };
        for (already_here, _) in actors.iter().filter(|(_, actor)| actor.id == *id) {
            commands.entity(already_here).despawn();
        }
        let spot = find(at, scenes.get(stage.scene()), 0.0);
        let actor = commands
            .spawn((
                Prop,
                Actor {
                    id: id.clone(),
                    sheet: assets.load(actor_path(id)),
                    // Face the middle of the stage.
                    side: if spot.x > 0.0 {
                        Side::Left
                    } else {
                        Side::Right
                    },
                    stance: None,
                    act: None,
                    journey: None,
                    showing: None,
                    clock: 0.0,
                },
                Mesh3d(canvas.0.clone()),
                MeshMaterial3d(materials.add(drawing(Handle::default(), Blend::Cutout))),
                Picture {
                    image: Handle::default(),
                    height: 1.0,
                    mirrored: false,
                },
                Transform::from_translation(spot),
                // Hidden until the first frame is chosen.
                Visibility::Hidden,
            ))
            .id();
        let shadow = assets.load("ui/shadow.png");
        commands.spawn((
            Prop,
            ShadowOf(actor),
            Mesh3d(canvas.0.clone()),
            MeshMaterial3d(materials.add(drawing(shadow, Blend::Soft))),
            Transform::from_rotation(Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2)),
        ));
    }
}

fn take_direction(
    mut cues: MessageReader<Cue>,
    stage: Res<Stage>,
    scenes: Res<Assets<SceneAsset>>,
    mut commands: Commands,
    mut actors: Query<(Entity, &mut Actor, &Transform)>,
) {
    for Cue(direction) in cues.read() {
        let (Direction::Move {
            actor: id,
            to: _,
            seconds: _,
        }
        | Direction::Exit {
            actor: id,
            to: _,
            seconds: _,
        }
        | Direction::Face { actor: id, side: _ }
        | Direction::Pose { actor: id, pose: _ }
        | Direction::Play { actor: id, pose: _ }) = direction
        else {
            continue;
        };
        let Some((entity, mut actor, at)) = actors.iter_mut().find(|(_, actor, _)| actor.id == *id)
        else {
            warn!("`{id}` is not on stage for {direction:?}");
            continue;
        };
        let scene = scenes.get(stage.scene());
        match direction {
            Direction::Move {
                actor: _,
                to,
                seconds,
            } => {
                let to = find(to, scene, at.translation.z);
                actor.set_off(at.translation, to, *seconds, false);
            }
            Direction::Exit {
                actor: _,
                to: Some(to),
                seconds,
            } => {
                let to = find(to, scene, at.translation.z);
                actor.set_off(at.translation, to, *seconds, true);
            }
            Direction::Exit {
                actor: _,
                to: None,
                seconds: _,
            } => commands.entity(entity).despawn(),
            Direction::Face { actor: _, side } => actor.side = *side,
            Direction::Pose { actor: _, pose } => actor.stance = Some(pose.clone()),
            Direction::Play { actor: _, pose } => {
                actor.act = Some(pose.clone());
                actor.showing = None;
            }
            _ => {}
        }
    }
}

impl Actor {
    fn set_off(&mut self, from: Vec3, to: Vec3, seconds: f32, then_leave: bool) {
        if (to.x - from.x).abs() > 0.05 {
            self.side = if to.x < from.x {
                Side::Left
            } else {
                Side::Right
            };
        }
        self.journey = Some(Journey {
            from,
            to,
            gone: 0.0,
            seconds,
            then_leave,
        });
    }

    /// What to play now: a one-off act, then walking, then talking, then the stance.
    fn choose_pose(&self, sheet: &ActorAsset, talking: bool) -> Id {
        let has = |name: &str| sheet.frames.get_key_value(name).map(|(id, _)| id.clone());
        let stance = self
            .stance
            .as_ref()
            .and_then(|id| has(id.as_str()))
            .or_else(|| has(IDLE));
        let at_ease = stance.as_ref().is_none_or(|id| id.as_str() == IDLE);
        self.act
            .as_ref()
            .and_then(|id| has(id.as_str()))
            .or_else(|| self.journey.as_ref().and_then(|_| has(WALK)))
            .or_else(|| (talking && at_ease).then(|| has(TALK)).flatten())
            .or(stance)
            .or_else(|| sheet.frames.keys().next().cloned())
            .unwrap_or_else(|| self.id.clone())
    }
}

fn walk(
    time: Res<Time>,
    mut commands: Commands,
    mut actors: Query<(Entity, &mut Actor, &mut Transform)>,
) {
    for (entity, mut actor, mut at) in &mut actors {
        let Some(journey) = actor.journey.as_mut() else {
            continue;
        };
        journey.gone += time.delta_secs();
        let progress = journey.gone / journey.seconds.max(f32::EPSILON);
        at.translation = journey.from.lerp(journey.to, smooth(progress));
        if progress >= 1.0 {
            if journey.then_leave {
                commands.entity(entity).despawn();
            }
            actor.journey = None;
        }
    }
}

/// Picks each actor's pose and frame, and puts that picture up.
fn perform(
    time: Res<Time>,
    director: Res<Director>,
    sheets: Res<Assets<ActorAsset>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut actors: Query<(
        &mut Actor,
        &mut Picture,
        &mut Visibility,
        &MeshMaterial3d<StandardMaterial>,
    )>,
) {
    for (mut actor, mut picture, mut visibility, material) in &mut actors {
        let Some(sheet) = sheets.get(&actor.sheet) else {
            continue;
        };
        let talking = director.is_talking() && director.line.speaker.as_ref() == Some(&actor.id);
        let pose = actor.choose_pose(sheet, talking);
        if actor.showing.as_ref() == Some(&pose) {
            actor.clock += time.delta_secs();
        } else {
            actor.clock = 0.0;
            actor.showing = Some(pose.clone());
        }
        let Some(frame) = sheet.spec.poses.get(&pose).map(|p| p.frame_at(actor.clock)) else {
            warn!("`{}` has nothing to show for `{pose}`", actor.id);
            continue;
        };
        if frame.finished {
            actor.act = None;
        }
        let Some(image) = sheet
            .frames
            .get(&pose)
            .and_then(|frames| frames.get(frame.index))
        else {
            continue;
        };
        picture.height = sheet.spec.height;
        picture.mirrored = actor.side != sheet.spec.faces;
        if picture.image != *image {
            picture.image = image.clone();
            if let Some(mut material) = materials.get_mut(&material.0) {
                material.base_color_texture = Some(image.clone());
            }
        }
        *visibility = Visibility::Inherited;
    }
}

fn cast_shadows(
    mut commands: Commands,
    actors: Query<(&Transform, &Picture), With<Actor>>,
    mut shadows: Query<(Entity, &ShadowOf, &mut Transform), Without<Actor>>,
) {
    for (shadow, of, mut at) in &mut shadows {
        let Ok((actor, picture)) = actors.get(of.0) else {
            commands.entity(shadow).despawn();
            continue;
        };
        let size = picture.height * 0.55;
        at.scale = Vec3::new(size, size * 0.4, 1.0);
        // The canvas grows away from its edge, so start it in front of the feet.
        at.translation = actor.translation + Vec3::new(0.0, 0.02, size * 0.2);
    }
}
