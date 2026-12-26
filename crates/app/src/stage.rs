//! Builds the drawn sets, moves their layers, and changes them behind a curtain.

use bevy::prelude::*;
use inkstage_story::{Blend, Id, Motion};

use crate::{
    Phase,
    assets::{SceneAsset, scene_path},
};

const CURTAIN_SECONDS: f32 = 0.35;

pub fn plugin(app: &mut App) {
    app.init_resource::<Stage>()
        .add_systems(Startup, (make_canvas, light_models))
        .add_systems(
            Update,
            (change_scene, rebuild_edited_set)
                .chain()
                .in_set(Phase::Act),
        )
        .add_systems(
            Update,
            (move_layers, fit_pictures).chain().in_set(Phase::Draw),
        );
}

#[derive(Resource, Default)]
pub struct Stage {
    scene: Handle<SceneAsset>,
    next: Option<Id>,
    curtain: Curtain,
    openings: u32,
}

#[derive(Default, Clone, Copy)]
enum Curtain {
    /// Closed, with no scene asked for yet. The show starts like this.
    #[default]
    Closed,
    /// Covering the page while the next set loads.
    Down,
    /// Falling, with this many seconds gone.
    Falling(f32),
    Rising(f32),
    Up,
}

impl Stage {
    pub fn change_to(&mut self, id: Id) {
        self.next = Some(id);
        self.curtain = match self.curtain {
            Curtain::Up | Curtain::Rising(_) => Curtain::Falling(0.0),
            Curtain::Closed => Curtain::Down,
            falling_or_down => falling_or_down,
        };
    }

    /// True until the new set stands. Actors can enter while the curtain is still rising.
    pub const fn is_changing(&self) -> bool {
        matches!(self.curtain, Curtain::Falling(_) | Curtain::Down)
    }

    /// Counts curtain-ups, so a return to the same set still counts as a new scene.
    pub const fn openings(&self) -> u32 {
        self.openings
    }

    pub const fn scene(&self) -> &Handle<SceneAsset> {
        &self.scene
    }

    /// The curtain's left edge as a percentage of the page: 100 before it falls, 0 when
    /// it covers everything, and -100 once it has swept past.
    pub fn curtain_left(&self) -> f32 {
        match self.curtain {
            Curtain::Closed | Curtain::Down => 0.0,
            Curtain::Falling(t) => 100.0 * (1.0 - smooth(t / CURTAIN_SECONDS)),
            Curtain::Rising(t) => -100.0 * smooth(t / CURTAIN_SECONDS),
            Curtain::Up => -100.0,
        }
    }
}

/// Eases 0 to 1 with a gentle start and stop.
pub fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * 2.0f32.mul_add(-t, 3.0)
}

/// Anything to clear away when the scene changes.
#[derive(Component)]
pub struct Prop;

#[derive(Component)]
struct SetPiece;

/// The one mesh every drawing uses: a unit square standing on its bottom edge.
#[derive(Resource)]
pub struct Canvas(pub Handle<Mesh>);

/// Stretches the canvas to the picture's proportions.
#[derive(Component)]
pub struct Picture {
    pub image: Handle<Image>,
    pub height: f32,
    pub mirrored: bool,
}

#[derive(Component)]
struct Moving {
    motion: Motion,
    home: Transform,
    height: f32,
    /// Keeps identical layers from moving in step.
    offset: f32,
}

fn make_canvas(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>) {
    let square = Rectangle::new(1.0, 1.0)
        .mesh()
        .build()
        .translated_by(Vec3::Y * 0.5);
    commands.insert_resource(Canvas(meshes.add(square)));
}

/// Drawings bring their own shading, so this only touches 3D models.
fn light_models(mut commands: Commands) {
    commands.spawn((
        DirectionalLight {
            illuminance: 2_200.0,
            ..default()
        },
        Transform::from_xyz(-3.0, 6.0, 5.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));
}

/// The material for one drawing.
pub fn drawing(image: Handle<Image>, blend: Blend) -> StandardMaterial {
    StandardMaterial {
        base_color_texture: Some(image),
        unlit: true,
        cull_mode: None,
        alpha_mode: match blend {
            Blend::Cutout => AlphaMode::AlphaToCoverage,
            Blend::Soft => AlphaMode::Blend,
            Blend::Glow => AlphaMode::Add,
        },
        ..default()
    }
}

fn change_scene(
    time: Res<Time>,
    assets: Res<AssetServer>,
    scenes: Res<Assets<SceneAsset>>,
    canvas: Res<Canvas>,
    mut stage: ResMut<Stage>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut clear: ResMut<ClearColor>,
    mut commands: Commands,
    props: Query<Entity, With<Prop>>,
) {
    match stage.curtain {
        Curtain::Falling(t) => {
            let t = t + time.delta_secs();
            stage.curtain = if t < CURTAIN_SECONDS {
                Curtain::Falling(t)
            } else {
                Curtain::Down
            };
        }
        Curtain::Rising(t) => {
            let t = t + time.delta_secs();
            stage.curtain = if t < CURTAIN_SECONDS {
                Curtain::Rising(t)
            } else {
                Curtain::Up
            };
        }
        Curtain::Down => {
            if let Some(id) = stage.next.take() {
                for prop in &props {
                    commands.entity(prop).despawn();
                }
                stage.scene = assets.load(scene_path(&id));
            }
            if assets.is_loaded_with_dependencies(&stage.scene)
                && let Some(scene) = scenes.get(&stage.scene)
            {
                build_set(scene, &canvas, &mut materials, &mut clear, &mut commands);
                stage.openings += 1;
                stage.curtain = Curtain::Rising(0.0);
            } else if assets.load_state(&stage.scene).is_failed() {
                // The asset server has already logged why. Play on against a bare stage.
                stage.curtain = Curtain::Rising(0.0);
            }
        }
        Curtain::Closed | Curtain::Up => {}
    }
}

/// When a scene file is saved, rebuilds the set around the actors.
fn rebuild_edited_set(
    mut changes: MessageReader<AssetEvent<SceneAsset>>,
    stage: Res<Stage>,
    scenes: Res<Assets<SceneAsset>>,
    canvas: Res<Canvas>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut clear: ResMut<ClearColor>,
    mut commands: Commands,
    pieces: Query<Entity, With<SetPiece>>,
) {
    let edited = changes
        .read()
        .any(|change| change.is_modified(&stage.scene));
    if let (true, false, Some(scene)) = (edited, stage.is_changing(), scenes.get(&stage.scene)) {
        for piece in &pieces {
            commands.entity(piece).despawn();
        }
        build_set(scene, &canvas, &mut materials, &mut clear, &mut commands);
    }
}

fn build_set(
    scene: &SceneAsset,
    canvas: &Canvas,
    materials: &mut Assets<StandardMaterial>,
    clear: &mut ClearColor,
    commands: &mut Commands,
) {
    match Srgba::hex(&scene.spec.backdrop) {
        Ok(colour) => clear.0 = colour.into(),
        Err(error) => warn!("backdrop `{}`: {error}", scene.spec.backdrop),
    }
    let mut offset = 0.0;
    for (layer, image) in scene.spec.layers.iter().zip(&scene.images) {
        offset += 1.7;
        let home = Transform::from_translation(layer.position.into())
            .with_rotation(degrees(layer.rotation));
        let mut piece = commands.spawn((
            Prop,
            SetPiece,
            Mesh3d(canvas.0.clone()),
            MeshMaterial3d(materials.add(drawing(image.clone(), layer.blend))),
            Picture {
                image: image.clone(),
                height: layer.height,
                mirrored: false,
            },
            home,
        ));
        if layer.motion != Motion::Still {
            piece.insert(Moving {
                motion: layer.motion,
                home,
                height: layer.height,
                offset,
            });
        }
    }
    for (model, handle) in scene.spec.models.iter().zip(&scene.models) {
        commands.spawn((
            Prop,
            SetPiece,
            WorldAssetRoot(handle.clone()),
            Transform::from_translation(model.position.into())
                .with_rotation(degrees(model.rotation))
                .with_scale(Vec3::splat(model.scale)),
        ));
    }
}

fn degrees([x, y, z]: [f32; 3]) -> Quat {
    Quat::from_euler(
        EulerRot::YXZ,
        y.to_radians(),
        x.to_radians(),
        z.to_radians(),
    )
}

fn move_layers(
    time: Res<Time>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut layers: Query<(&Moving, &mut Transform, &MeshMaterial3d<StandardMaterial>)>,
) {
    for (layer, mut at, material) in &mut layers {
        let wave = |speed: f32| time.elapsed_secs().mul_add(speed, layer.offset).sin();
        match layer.motion {
            Motion::Still => {}
            Motion::Sway { amount, speed } => {
                let tilt = Quat::from_rotation_z((amount * wave(speed)).to_radians());
                at.rotation = layer.home.rotation * tilt;
            }
            Motion::Swing { amount, speed } => {
                let tilt = Quat::from_rotation_z((amount * wave(speed)).to_radians());
                let hang = Vec3::Y * layer.height;
                at.rotation = layer.home.rotation * tilt;
                at.translation =
                    layer.home.translation + layer.home.rotation * hang - at.rotation * hang;
            }
            Motion::Drift { amount, speed } => {
                at.translation.x = amount.mul_add(wave(speed), layer.home.translation.x);
            }
            Motion::Flicker { amount, speed } => {
                // Two waves that never line up look like fire rather than a pulse.
                let flutter = 0.25f32.mul_add(wave(speed) + wave(speed * 2.7), 0.5);
                let light = amount.mul_add(-flutter, 1.0);
                if let Some(mut material) = materials.get_mut(&material.0) {
                    material.base_color = Color::srgba(light, light, light, light);
                }
            }
        }
    }
}

fn fit_pictures(images: Res<Assets<Image>>, mut pictures: Query<(&Picture, &mut Transform)>) {
    for (picture, mut at) in &mut pictures {
        let Some(image) = images.get(&picture.image) else {
            continue;
        };
        let width = picture.height * image.size_f32().x / image.size_f32().y.max(1.0);
        let side = if picture.mirrored { -1.0 } else { 1.0 };
        at.scale = Vec3::new(width * side, picture.height, 1.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_scene_can_be_asked_for() -> Result<(), inkstage_story::IdError> {
        let mut stage = Stage::default();
        assert!(!stage.is_changing(), "the director would wait for ever");
        stage.change_to("tavern".parse()?);
        assert!(stage.is_changing());
        Ok(())
    }
}
