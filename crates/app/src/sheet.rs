//! Saves the finished character as a filled-in PDF.

use crate::director::Hero;

/// Writes the sheet, and says in one line how that went.
#[cfg(not(target_family = "wasm"))]
pub fn write(hero: &Hero) -> String {
    match native::write(hero) {
        Ok(path) => format!("Saved as {}", path.display()),
        Err(problem) => {
            bevy::log::error!("{problem}");
            format!("No PDF yet: {problem}")
        }
    }
}

#[cfg(target_family = "wasm")]
pub fn write(_: &Hero) -> String {
    "The PDF sheet needs the desktop version.".to_owned()
}

#[cfg(not(target_family = "wasm"))]
mod native {
    use std::{fs, io, path::PathBuf};

    use bevy::asset::io::file::FileAssetReader;
    use inkstage_sheet::{FormError, fill_in};

    use crate::director::Hero;

    const BLANK_SHEETS: &str = "assets/sheet";
    const FOLDER: &str = "characters";

    #[derive(Debug, thiserror::Error)]
    pub enum SheetError {
        #[error("save the blank sheet as {BLANK_SHEETS}/{0} (see the README)")]
        NoBlankSheet(&'static str),
        #[error(transparent)]
        Form(#[from] FormError),
        #[error("could not save the sheet: {0}")]
        Save(#[from] io::Error),
    }

    pub fn write(hero: &Hero) -> Result<PathBuf, SheetError> {
        let home = FileAssetReader::get_base_path();
        let name = hero.system.blank_sheet();
        let blank = fs::read(home.join(BLANK_SHEETS).join(name))
            .map_err(|_| SheetError::NoBlankSheet(name))?;
        let filled = fill_in(&blank, &hero.sheet.form())?;
        if !filled.missing.is_empty() {
            bevy::log::warn!("the sheet has no fields called {:?}", filled.missing);
        }
        fs::create_dir_all(home.join(FOLDER))?;
        let relative = free_name(&home, hero.sheet.name());
        fs::write(home.join(&relative), filled.pdf)?;
        Ok(relative)
    }

    /// `characters/Mira.pdf`, or `Mira 2.pdf` and so on, so nobody's sheet is overwritten.
    fn free_name(home: &std::path::Path, name: &str) -> PathBuf {
        let safe: String = name
            .chars()
            .filter(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_'))
            .collect();
        let safe = if safe.trim().is_empty() {
            "Unnamed"
        } else {
            safe.trim()
        };
        let mut path = PathBuf::from(FOLDER).join(format!("{safe}.pdf"));
        let mut copy = 2;
        while home.join(&path).exists() {
            path = PathBuf::from(FOLDER).join(format!("{safe} {copy}.pdf"));
            copy += 1;
        }
        path
    }
}
