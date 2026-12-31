//! Headless smoke tests for the GPUI Kit UI.
//!
//! `#[gpui_kit::test]` opens a real (offscreen) window backed by a test
//! platform: laying out and painting every tab catches panics, duplicate
//! element IDs and broken tab wiring on a CI machine without a display.

use dayz_core::server::{ServerAddr, SortKey};
use dayz_core::{Config, ConfigStore};
use dayz_ui::{DayzApp, JoinDialog, Tab};

fn test_store() -> ConfigStore {
    // Keep the smoke test off the network and away from the real config file.
    let config = Config {
        news_enabled: false,
        auto_fetch_mods: false,
        close_on_launch: false,
        ..Default::default()
    };
    ConfigStore {
        path: std::env::temp_dir().join("dayz-launcher-ui-smoke.json"),
        config,
        dirty: false,
        warning: None,
    }
}

fn build(cx: &mut gpui_kit::TestAppContext) -> (gpui_kit::Entity<DayzApp>, &mut gpui_kit::VisualTestContext) {
    cx.update(gpui_kit::init);
    cx.add_window_view(|window, cx| DayzApp::new(window, cx, test_store()))
}

fn draw(cx: &mut gpui_kit::VisualTestContext) {
    cx.run_until_parked();
    cx.update(|window, cx| {
        window.draw(cx).clear(cx);
    });
}

#[gpui_kit::test]
fn every_tab_renders_without_panicking(cx: &mut gpui_kit::TestAppContext) {
    let (view, cx) = build(cx);

    for (tab, _) in Tab::ALL {
        view.update(cx, |app, cx| {
            app.tab = tab;
            cx.notify();
        });
        draw(cx);
    }
}

#[gpui_kit::test]
fn browser_filters_do_not_break_the_grid(cx: &mut gpui_kit::TestAppContext) {
    let (view, cx) = build(cx);

    view.update(cx, |app, cx| {
        app.tab = Tab::Servers;
        // A fully loaded filter row must still lay out.
        app.filter.search = "livonia".to_string();
        app.filter.map = "livonia".to_string();
        app.filter.hide_full = true;
        app.filter.hide_empty = true;
        app.filter.battleye_only = true;
        app.filter.first_person_only = true;
        app.sort = SortKey::Ping;
        app.sort_desc = true;
        app.rebuild_view();
        cx.notify();
    });
    draw(cx);

    // The empty state must render too.
    view.update(cx, |app, cx| {
        app.servers.clear();
        app.rebuild_view();
        cx.notify();
    });
    draw(cx);
}

#[gpui_kit::test]
fn join_dialog_renders_with_mod_states(cx: &mut gpui_kit::TestAppContext) {
    let (view, cx) = build(cx);

    view.update(cx, |app, cx| {
        app.tab = Tab::Servers;
        app.join_dialog = Some(JoinDialog::new(
            ServerAddr::new("203.0.113.10", 2302),
            String::new(),
        ));
        cx.notify();
    });
    draw(cx);

    view.update(cx, |app, cx| {
        app.join_dialog = None;
        cx.notify();
    });
    draw(cx);
}

#[gpui_kit::test]
fn pcl2_shell_renders_sidebar_and_home_states(cx: &mut gpui_kit::TestAppContext) {
    let (view, cx) = build(cx);

    // 顶栏导航为 PCL2 原生结构：启动 / 服务器 / 模组 / 设置 / 更多。
    assert_eq!(Tab::ALL.len(), 5);

    // 左栏「配置」分段 + 启动页「纯净背景」模式。
    view.update(cx, |app, cx| {
        app.tab = Tab::Play;
        app.sidebar_seg = dayz_ui::SidebarSeg::Config;
        app.home_pure = true;
        cx.notify();
    });
    draw(cx);

    // 左栏玩家卡片的昵称就地编辑态（保存 / 取消按钮）。
    view.update(cx, |app, cx| {
        app.sidebar_seg = dayz_ui::SidebarSeg::Player;
        app.home_pure = false;
        app.nick_backup = app.store.config.player_name.clone();
        app.nick_editing = true;
        cx.notify();
    });
    draw(cx);

    view.update(cx, |app, cx| {
        app.nick_editing = false;
        cx.notify();
    });
    draw(cx);
}

#[gpui_kit::test]
fn window_controls_render_in_the_top_bar(cx: &mut gpui_kit::TestAppContext) {
    use gpui_kit::test::TestWindowExt;

    let (_view, cx) = build(cx);
    draw(cx);

    // 系统标题栏已隐藏，顶栏右侧必须有自绘的最小化 / 最大化 / 关闭三个按钮。
    cx.update(|window, _cx| {
        for (id, label) in [
            ("win-min", "最小化"),
            ("win-max", "最大化"),
            ("win-close", "关闭"),
        ] {
            let button = window
                .try_find(id)
                .unwrap_or_else(|| panic!("顶栏缺少窗口按钮 {id}"));
            assert_eq!(button.label(), Some(label), "{id} 的无障碍标签不对");
        }
    });
}
