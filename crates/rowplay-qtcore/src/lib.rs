// SPDX-License-Identifier: GPL-3.0-or-later
//! The `QtCore` classes that the app uses and that Qt Bridges for Rust and
//! cxx-qt-lib do not bind (ADR 0001). Each module is a safe Rust interface
//! to one class. The C++ is in the header of the module.

mod locale;
mod messages;
mod settings;
pub mod standard_paths;

pub use locale::QtLocale;
pub use messages::QtMessages;
pub use settings::{Settings, SettingsError};
