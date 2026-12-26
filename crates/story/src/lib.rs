//! Everything inkstage knows about stories, without a game engine attached.
//!
//! * [`Script`] compiles `.ink` source, following `INCLUDE`s.
//! * [`Narrator`] plays it one [`Line`] at a time.
//! * [`Direction`] is a typed stage direction parsed from an ink `# tag`.
//! * [`SceneSpec`] and [`ActorSpec`] describe drawn sets and drawn performers.

mod direction;
mod id;
mod narrator;
mod script;
mod spec;

pub use direction::{Direction, DirectionError, Effect, Place, Side};
pub use id::{Id, IdError};
pub use narrator::{Line, Narrator, NarratorError};
pub use script::{Script, ScriptError, include_names};
pub use spec::{ActorSpec, Blend, Frame, Layer, Model, Motion, Pose, SceneSpec, Shot, SpecError};
