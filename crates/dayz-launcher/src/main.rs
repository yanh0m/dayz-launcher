//! DayZ 启动器 —— 原生桌面外壳。
//!
//! All UI code lives in `dayz-ui`; this binary only creates the window, keeps
//! the eframe loop alive and forwards frames to [`DayzApp`].

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use dayz_core::ConfigStore;
use dayz_ui::DayzApp;
use eframe::egui;

struct Shell(DayzApp);

impl eframe::App for Shell {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.0.update_ui(ctx);
    }
}

fn main() -> eframe::Result<()> {
    let store = ConfigStore::load();
    let width = store.config.window_width.clamp(960.0, 3840.0);
    let height = store.config.window_height.clamp(620.0, 2160.0);

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([width, height])
            .with_min_inner_size([900.0, 600.0])
            .with_title("DayZ 启动器"),
        ..Default::default()
    };

    eframe::run_native(
        "DayZ 启动器",
        options,
        Box::new(move |cc| {
            Ok(Box::new(Shell(DayzApp::new(&cc.egui_ctx, store))) as Box<dyn eframe::App>)
        }),
    )
}
