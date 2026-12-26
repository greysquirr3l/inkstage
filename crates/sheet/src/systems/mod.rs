//! The games the app knows. To add one, write a module and list it in [`ALL`].

mod dnd5e;

use crate::{SheetError, System};

/// Every game a story can choose.
pub const ALL: &[&dyn System] = &[&dnd5e::Dnd5e];

/// Finds the game named by a story's `VAR system`.
pub fn find(id: &str) -> Result<&'static dyn System, SheetError> {
    ALL.iter()
        .copied()
        .find(|system| system.id() == id)
        .ok_or_else(|| SheetError::Unknown {
            what: "system",
            value: id.to_owned(),
        })
}
