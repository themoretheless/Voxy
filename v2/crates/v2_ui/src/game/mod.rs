//! The user interface of a game: components, their places, the player's clicks and the picture.
mod components;
mod draw;
mod input;
mod layout;

pub use components::*;
pub use draw::UiPainter;
pub use input::{UiKeys, UiPlayer, UiTaken, reacts, ui_changed, ui_clicked};
pub use layout::{Area, PlacedElement, UiFrame, contains, element_above, lay_out};
