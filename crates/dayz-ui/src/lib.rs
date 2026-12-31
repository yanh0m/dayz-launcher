//! The launcher's user interface.
//!
//! This crate owns all of the GPUI Kit code (the window chrome, the five tabs
//! and the background workers); the `dayz-launcher` binary is only a small
//! shell around [`DayzApp`]. Keeping the UI in a library makes it cheap to
//! type check and easy to embed in another host.

mod app;
mod panels;
mod servers;
mod tasks;
mod text;
mod view;

pub use app::{DayzApp, JoinDialog, SidebarSeg, Tab};
pub use tasks::Msg;
