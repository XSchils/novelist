//! What every device shares: chapters, the library they are in and saving
//! them safely. It knows nothing about Windows, Android or screens, and has
//! no dependencies.

pub mod backup;
pub mod chapter;
pub mod document;
pub mod library;
pub mod save;
