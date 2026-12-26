//! A motion-comic player: ink tells the story, Bevy stages it.
//!
//! The [`director`] reads the story and sends stage directions out as [`director::Cue`]s.
//! The set, the actors and the camera each act on the cues meant for them.
#![expect(
    clippy::needless_pass_by_value,
    clippy::too_many_arguments,
    clippy::type_complexity,
    reason = "Bevy systems take many parameters, by value, and queries have long types"
)]

mod actors;
mod assets;
mod camera;
mod director;
mod page;
mod review;
mod sheet;
mod stage;

use bevy::{asset::AssetMetaCheck, prelude::*};

/// The order things happen in each frame, so a cue is acted on in the frame it is given.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
enum Phase {
    Input,
    Direct,
    Act,
    Draw,
}

/// Opens the window and plays `assets/story/main.ink`.
pub fn run() {
    let window = Window {
        title: "inkstage".to_owned(),
        fit_canvas_to_parent: true,
        prevent_default_event_handling: true,
        ..default()
    };
    App::new()
        .add_plugins(
            DefaultPlugins
                .set(WindowPlugin {
                    primary_window: Some(window),
                    ..default()
                })
                // Browsers would otherwise ask for a `.meta` file beside every picture.
                .set(AssetPlugin {
                    meta_check: AssetMetaCheck::Never,
                    ..default()
                }),
        )
        .configure_sets(
            Update,
            (Phase::Input, Phase::Direct, Phase::Act, Phase::Draw).chain(),
        )
        .add_plugins((
            assets::plugin,
            director::plugin,
            stage::plugin,
            actors::plugin,
            camera::plugin,
            page::plugin,
            review::plugin,
        ))
        .run();
}
