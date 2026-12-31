//! DayZ 启动器 —— 原生桌面外壳。
//!
//! All UI code lives in `dayz-ui`; this binary only opens the GPUI Kit window
//! and hosts the [`DayzApp`] view.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use dayz_core::ConfigStore;
use dayz_ui::DayzApp;
use gpui_kit::*;

fn main() {
    let store = ConfigStore::load();
    let width = store.config.window_width.clamp(960.0, 3840.0);
    let height = store.config.window_height.clamp(620.0, 2160.0);

    gpui_kit::application()
        .with_assets(gpui_kit::assets::Assets)
        .run(move |cx| {
            gpui_kit::init(cx);

            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(Bounds::new(
                    point(px(0.), px(0.)),
                    size(px(width), px(height)),
                ))),
                titlebar: Some(TitlebarOptions {
                    title: Some("DayZ 启动器".into()),
                    // 隐藏系统标题栏（Windows / macOS），改用界面顶栏自绘的
                    // 最小化 / 最大化 / 关闭按钮与拖动区。
                    appears_transparent: true,
                    ..Default::default()
                }),
                // X11 / Wayland 上同样去掉系统装饰（Windows / macOS 忽略该字段）。
                window_decorations: Some(WindowDecorations::Client),
                // 自绘标题栏由应用自己负责拖动（见 dayz-ui 的 drag_window）。
                app_owns_titlebar_drag: true,
                window_min_size: Some(size(px(900.), px(600.))),
                ..Default::default()
            };

            gpui_kit::open_window(options, cx, move |window, cx| {
                cx.new(|cx| DayzApp::new(window, cx, store))
            })
            .detach_and_log_err(cx);
        });
}
