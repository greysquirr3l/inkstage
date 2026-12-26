//! Characters, for any tabletop game that has a module in [`systems`].
//!
//! A module implements [`System`] and [`Sheet`]. The app shows a sheet's [`View`] for the reader
//! to change, passes their [`Edit`]s back, and writes its [`Form`] into a PDF with [`fill_in`].
//! Nothing outside a module knows the rules of any particular game.

mod pdf;
mod sheet;
pub mod systems;

pub use pdf::{Filled, FormError, fill_in};
pub use sheet::{
    Adjust, Answer, Choice, Edit, Form, Score, Sheet, SheetError, Skill, Standing, Story, System,
    View,
};
