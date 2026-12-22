//! The launcher's user interface.
//!
//! This crate owns all of the egui code and the background workers; the
//! `dayz-launcher` binary is only an eframe shell around [`DayzApp`]. Keeping
//! the UI free of eframe makes it cheap to type check and easy to embed in
//! another host (a test harness, a future wgpu shell, …).

mod app;
mod fonts;
pub mod joindialog;
mod panels;
mod servers;
mod tasks;
mod text;

pub use app::{DayzApp, Tab};
pub use joindialog::JoinDialog;
pub use tasks::Msg;
