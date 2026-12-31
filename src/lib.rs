//! Novelist's testable core. `main.rs` stays a thin Win32 shell around it.

pub use novelist_core::{backup, chapter, document, library, save};

pub mod caret;
pub mod count;
pub mod history;
pub mod ime;
pub mod keys;
pub mod layout;
pub mod paper;
pub mod scroll;
pub mod state;
