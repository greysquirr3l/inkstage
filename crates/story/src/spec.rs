use std::collections::BTreeMap;

use serde::Deserialize;

use crate::{Id, Side};

/// A drawn set: flat artwork standing at different depths in a 3D box, like a paper theatre.
///
/// Units are metres. `x` runs right, `y` up, and `z` towards the audience.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SceneSpec {
    /// Colour behind everything, as `#rrggbb`.
    pub backdrop: String,
    /// Actors to load along with the scene, so they never pop in late.
    #[serde(default)]
    pub cast: Vec<Id>,
    #[serde(default)]
    pub layers: Vec<Layer>,
    #[serde(default)]
    pub models: Vec<Model>,
    /// Named spots where an actor's feet can go.
    pub marks: BTreeMap<Id, [f32; 3]>,
    /// Named camera positions. Every scene opens on `wide`.
    pub shots: BTreeMap<Id, Shot>,
}

/// One flat drawing. Its width follows from the picture's own proportions.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Layer {
    /// File name inside the scene's folder.
    pub image: String,
    /// Middle of the drawing's bottom edge.
    pub position: [f32; 3],
    pub height: f32,
    /// Degrees around x, y and z, turning about the bottom edge. `[-90, 0, 0]` makes a floor.
    #[serde(default)]
    pub rotation: [f32; 3],
    #[serde(default)]
    pub blend: Blend,
    #[serde(default)]
    pub motion: Motion,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Blend {
    /// Crisp edges, for inked artwork.
    #[default]
    Cutout,
    /// See-through, for mist and shadow.
    Soft,
    /// Adds light, for flames and windows.
    Glow,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase", deny_unknown_fields)]
pub enum Motion {
    #[default]
    Still,
    /// Rocks from side to side by `amount` degrees, rooted at its bottom edge.
    Sway { amount: f32, speed: f32 },
    /// Like `sway`, but hanging from its top edge.
    Swing { amount: f32, speed: f32 },
    /// Slides left and right by `amount` metres.
    Drift { amount: f32, speed: f32 },
    /// Dims irregularly by up to `amount`, from 0 to 1.
    Flicker { amount: f32, speed: f32 },
}

/// A real 3D model standing among the drawings.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Model {
    /// A `.glb` or `.gltf` file inside the scene's folder.
    pub file: String,
    pub position: [f32; 3],
    #[serde(default)]
    pub rotation: [f32; 3],
    #[serde(default = "one")]
    pub scale: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Shot {
    pub eye: [f32; 3],
    pub target: [f32; 3],
    /// Vertical field of view in degrees.
    #[serde(default = "default_fov")]
    pub fov: f32,
}

/// A performer: a name for the balloon, and poses made of drawn frames.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ActorSpec {
    pub name: String,
    /// Height of the whole picture in metres.
    pub height: f32,
    /// The way the artwork faces. It is mirrored to look the other way.
    #[serde(default = "right")]
    pub faces: Side,
    /// Every actor needs `idle`. A pose called `walk` plays whenever they move.
    pub poses: BTreeMap<Id, Pose>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pose {
    /// File names inside the actor's folder, in order.
    pub frames: Vec<String>,
    #[serde(default = "default_fps")]
    pub fps: f32,
}

/// Where a pose has got to after some time.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Frame {
    pub index: usize,
    /// Whether every frame has been shown at least once.
    pub finished: bool,
}

#[derive(Debug, thiserror::Error)]
pub enum SpecError {
    #[error("{0}")]
    Toml(#[from] toml::de::Error),
    #[error("a scene needs a shot called `wide`")]
    NoWideShot,
    #[error("an actor needs a pose called `idle`")]
    NoIdlePose,
    #[error("pose `{0}` needs at least one frame and a speed above zero")]
    EmptyPose(Id),
    #[error("heights must be above zero")]
    Height,
}

impl SceneSpec {
    pub fn parse(source: &str) -> Result<Self, SpecError> {
        let spec: Self = toml::from_str(source)?;
        if !spec.shots.contains_key("wide") {
            return Err(SpecError::NoWideShot);
        }
        if spec.layers.iter().any(|layer| !is_positive(layer.height)) {
            return Err(SpecError::Height);
        }
        Ok(spec)
    }
}

impl ActorSpec {
    pub fn parse(source: &str) -> Result<Self, SpecError> {
        let spec: Self = toml::from_str(source)?;
        if !spec.poses.contains_key("idle") {
            return Err(SpecError::NoIdlePose);
        }
        if !is_positive(spec.height) {
            return Err(SpecError::Height);
        }
        let empty = spec
            .poses
            .iter()
            .find(|(_, p)| p.frames.is_empty() || !is_positive(p.fps));
        match empty {
            Some((id, _)) => Err(SpecError::EmptyPose(id.clone())),
            None => Ok(spec),
        }
    }
}

impl Pose {
    pub fn frame_at(&self, seconds: f32) -> Frame {
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "clamped to be non-negative; dropping the fraction is the point"
        )]
        let shown = (seconds.max(0.0) * self.fps) as usize;
        let count = self.frames.len().max(1);
        Frame {
            index: shown % count,
            finished: shown >= count,
        }
    }
}

impl<'de> Deserialize<'de> for Side {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        String::deserialize(deserializer)?
            .parse()
            .map_err(serde::de::Error::custom)
    }
}

fn is_positive(value: f32) -> bool {
    value.is_finite() && value > 0.0
}

const fn one() -> f32 {
    1.0
}

const fn default_fov() -> f32 {
    40.0
}

const fn default_fps() -> f32 {
    8.0
}

const fn right() -> Side {
    Side::Right
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frames_advance_loop_and_finish() {
        let pose = Pose {
            frames: vec!["a".into(), "b".into()],
            fps: 2.0,
        };
        assert_eq!(
            pose.frame_at(0.4),
            Frame {
                index: 0,
                finished: false
            }
        );
        assert_eq!(
            pose.frame_at(0.6),
            Frame {
                index: 1,
                finished: false
            }
        );
        assert_eq!(
            pose.frame_at(1.1),
            Frame {
                index: 0,
                finished: true
            }
        );
    }

    #[test]
    fn refuses_incomplete_specs() {
        assert!(matches!(
            SceneSpec::parse("backdrop = '#000000'\n[marks]\n[shots]"),
            Err(SpecError::NoWideShot)
        ));
        assert!(matches!(
            ActorSpec::parse("name = 'X'\nheight = 1.0\n[poses]"),
            Err(SpecError::NoIdlePose)
        ));
        assert!(matches!(
            ActorSpec::parse("name = 'X'\nheight = 1.0\n[poses.idle]\nframes = []"),
            Err(SpecError::EmptyPose(_))
        ));
    }
}
