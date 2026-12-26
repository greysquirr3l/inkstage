use std::{collections::HashMap, fs, io, path::Path};

use bladeink_compiler::{Compiler, CompilerError, CompilerOptions};

/// A compiled ink story, ready for a [`Narrator`](crate::Narrator).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Script {
    json: String,
}

#[derive(Debug, thiserror::Error)]
pub enum ScriptError {
    #[error("ink would not compile: {0}")]
    Ink(#[from] CompilerError),
    #[error("could not read {path}: {source}")]
    Read { path: String, source: io::Error },
}

impl Script {
    /// Compiles `source`. `includes` holds every file named by an `INCLUDE`, keyed by that name.
    pub fn compile<S: std::hash::BuildHasher>(
        file: &str,
        source: &str,
        includes: &HashMap<String, String, S>,
    ) -> Result<Self, ScriptError> {
        let options = CompilerOptions {
            source_filename: Some(file.to_owned()),
            ..Default::default()
        };
        let json = Compiler::with_options(options).compile_with_file_handler(source, |name| {
            includes.get(name.trim()).cloned().ok_or_else(|| {
                CompilerError::invalid_source(format!("INCLUDE file `{name}` was not found"))
            })
        })?;
        Ok(Self { json })
    }

    /// Reads and compiles a story from disk, along with everything it includes.
    pub fn open(path: &Path) -> Result<Self, ScriptError> {
        let folder = path.parent().unwrap_or_else(|| Path::new(""));
        let read = |path: &Path| {
            fs::read_to_string(path).map_err(|source| ScriptError::Read {
                path: path.display().to_string(),
                source,
            })
        };
        let main = read(path)?;
        let mut files = HashMap::new();
        let mut wanted: Vec<String> = include_names(&main).map(str::to_owned).collect();
        while let Some(name) = wanted.pop() {
            if !files.contains_key(&name) {
                let source = read(&folder.join(&name))?;
                wanted.extend(include_names(&source).map(str::to_owned));
                files.entry(name).or_insert(source);
            }
        }
        Self::compile(&path.display().to_string(), &main, &files)
    }

    pub(crate) fn json(&self) -> &str {
        &self.json
    }
}

/// The file names that `source` pulls in with `INCLUDE`.
pub fn include_names(source: &str) -> impl Iterator<Item = &str> {
    source
        .lines()
        .filter_map(|line| line.trim().strip_prefix("INCLUDE "))
        .map(str::trim)
}
