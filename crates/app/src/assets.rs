//! Loads ink, scene and actor files as Bevy assets, so all of them can be edited live.

use std::collections::HashMap;

use bevy::{
    asset::{AssetLoader, LoadContext, ReadAssetBytesError, io::Reader},
    prelude::*,
    world_serialization::WorldAsset,
};
use inkstage_story::{ActorSpec, Id, SceneSpec, Script, ScriptError, SpecError, include_names};

pub fn plugin(app: &mut App) {
    app.init_asset::<StoryAsset>()
        .init_asset::<SceneAsset>()
        .init_asset::<ActorAsset>()
        .init_asset_loader::<StoryLoader>()
        .init_asset_loader::<SceneLoader>()
        .init_asset_loader::<ActorLoader>();
}

pub fn scene_path(id: &Id) -> String {
    format!("scenes/{id}/scene.toml")
}

pub fn actor_path(id: &Id) -> String {
    format!("actors/{id}/actor.toml")
}

#[derive(Asset, TypePath)]
pub struct StoryAsset(pub Script);

/// A scene with its pictures and cast. It only counts as loaded once all of them are.
#[derive(Asset, TypePath)]
pub struct SceneAsset {
    pub spec: SceneSpec,
    /// One picture per layer, in the same order.
    #[dependency]
    pub images: Vec<Handle<Image>>,
    /// One model per `spec.models`, in the same order.
    #[dependency]
    pub models: Vec<Handle<WorldAsset>>,
    #[dependency]
    pub cast: Vec<Handle<ActorAsset>>,
}

#[derive(Asset, TypePath)]
pub struct ActorAsset {
    pub spec: ActorSpec,
    /// The frames of each pose, in the same order as the spec's file names.
    pub frames: HashMap<Id, Vec<Handle<Image>>>,
    #[dependency]
    images: Vec<Handle<Image>>,
}

#[derive(Debug, thiserror::Error)]
pub enum LoadError {
    #[error(transparent)]
    Io(#[from] std::io::Error),
    #[error("the file is not UTF-8 text")]
    Text(#[from] std::string::FromUtf8Error),
    #[error("INCLUDE failed: {0}")]
    Include(#[from] ReadAssetBytesError),
    #[error(transparent)]
    Script(#[from] ScriptError),
    #[error(transparent)]
    Spec(#[from] SpecError),
}

async fn read_text(reader: &mut dyn Reader) -> Result<String, LoadError> {
    let mut bytes = Vec::new();
    reader.read_to_end(&mut bytes).await?;
    Ok(String::from_utf8(bytes)?)
}

/// The path of a file sitting next to the one being loaded.
fn beside(context: &LoadContext<'_>, file: &str) -> String {
    let folder = context
        .path()
        .path()
        .parent()
        .unwrap_or_else(|| std::path::Path::new(""));
    folder.join(file).to_string_lossy().replace('\\', "/")
}

#[derive(Default, TypePath)]
struct StoryLoader;

impl AssetLoader for StoryLoader {
    type Asset = StoryAsset;
    type Settings = ();
    type Error = LoadError;

    async fn load(
        &self,
        reader: &mut dyn Reader,
        (): &(),
        context: &mut LoadContext<'_>,
    ) -> Result<StoryAsset, LoadError> {
        let source = read_text(reader).await?;
        let mut files = HashMap::new();
        let mut wanted: Vec<String> = include_names(&source).map(str::to_owned).collect();
        while let Some(name) = wanted.pop() {
            if files.contains_key(&name) {
                continue;
            }
            let path = beside(context, &name);
            let included = String::from_utf8(context.read_asset_bytes(path).await?)?;
            wanted.extend(include_names(&included).map(str::to_owned));
            files.insert(name, included);
        }
        let name = context.path().to_string();
        Ok(StoryAsset(Script::compile(&name, &source, &files)?))
    }

    fn extensions(&self) -> &[&str] {
        &["ink"]
    }
}

#[derive(Default, TypePath)]
struct SceneLoader;

impl AssetLoader for SceneLoader {
    type Asset = SceneAsset;
    type Settings = ();
    type Error = LoadError;

    async fn load(
        &self,
        reader: &mut dyn Reader,
        (): &(),
        context: &mut LoadContext<'_>,
    ) -> Result<SceneAsset, LoadError> {
        let spec = SceneSpec::parse(&read_text(reader).await?)?;
        let mut images = Vec::new();
        for layer in &spec.layers {
            let path = beside(context, &layer.image);
            images.push(context.load(path));
        }
        let mut models = Vec::new();
        for model in &spec.models {
            let path = beside(context, &model.file);
            models.push(context.load(GltfAssetLabel::Scene(0).from_asset(path)));
        }
        let cast = spec
            .cast
            .iter()
            .map(|id| context.load(actor_path(id)))
            .collect();
        Ok(SceneAsset {
            spec,
            images,
            models,
            cast,
        })
    }

    fn extensions(&self) -> &[&str] {
        &["scene.toml"]
    }
}

#[derive(Default, TypePath)]
struct ActorLoader;

impl AssetLoader for ActorLoader {
    type Asset = ActorAsset;
    type Settings = ();
    type Error = LoadError;

    async fn load(
        &self,
        reader: &mut dyn Reader,
        (): &(),
        context: &mut LoadContext<'_>,
    ) -> Result<ActorAsset, LoadError> {
        let spec = ActorSpec::parse(&read_text(reader).await?)?;
        let mut frames = HashMap::new();
        for (id, pose) in &spec.poses {
            let mut handles = Vec::new();
            for file in &pose.frames {
                let path = beside(context, file);
                handles.push(context.load(path));
            }
            frames.insert(id.clone(), handles);
        }
        let images = frames.values().flatten().cloned().collect();
        Ok(ActorAsset {
            spec,
            frames,
            images,
        })
    }

    fn extensions(&self) -> &[&str] {
        &["actor.toml"]
    }
}
