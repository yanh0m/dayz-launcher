//! Headless smoke tests for the UI.
//!
//! egui can run without a window: `Context::run` lays out and tessellates a
//! frame and returns the paint output. That is enough to catch panics, ID
//! clashes, bad layout code and broken tab wiring on a CI machine without a
//! display or GPU.

use dayz_core::{Config, ConfigStore};
use dayz_ui::{DayzApp, Tab};

fn test_store() -> ConfigStore {
    let mut config = Config::default();
    // Keep the smoke test off the network and away from the real config file.
    config.news_enabled = false;
    config.close_on_launch = false;
    ConfigStore {
        path: std::env::temp_dir().join("dayz-launcher-ui-smoke.json"),
        config,
        dirty: false,
        warning: None,
    }
}

fn render(app: &mut DayzApp, ctx: &egui::Context) {
    let input = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(1280.0, 820.0),
        )),
        ..Default::default()
    };
    // Two frames: the first one measures, the second one uses the real sizes.
    let _ = ctx.run(input.clone(), |ctx| app.update_ui(ctx));
    let _ = ctx.run(input, |ctx| app.update_ui(ctx));
}

#[test]
fn every_tab_renders_without_panicking() {
    let ctx = egui::Context::default();
    let mut app = DayzApp::new(&ctx, test_store());

    for tab in [
        Tab::Play,
        Tab::Servers,
        Tab::Mods,
        Tab::Parameters,
        Tab::News,
        Tab::Settings,
    ] {
        app.tab = tab;
        render(&mut app, &ctx);
    }
}

#[test]
fn browser_filters_do_not_break_the_grid() {
    let ctx = egui::Context::default();
    let mut app = DayzApp::new(&ctx, test_store());
    app.tab = Tab::Servers;

    // A fully loaded filter row must still lay out.
    app.filter.search = "livonia".to_string();
    app.filter.map = "livonia".to_string();
    app.filter.hide_full = true;
    app.filter.hide_empty = true;
    app.filter.battleye_only = true;
    app.filter.first_person_only = true;
    app.sort = dayz_core::server::SortKey::Ping;
    app.sort_desc = true;
    render(&mut app, &ctx);

    // The empty state must render too.
    app.servers.clear();
    render(&mut app, &ctx);
}

#[test]
fn join_dialog_renders_with_mod_states() {
    let ctx = egui::Context::default();
    let mut app = DayzApp::new(&ctx, test_store());
    app.tab = Tab::Servers;

    let addr: dayz_core::ServerAddr = "203.0.113.10:2302".parse().unwrap();
    let mut rules = dayz_core::ServerRules::default();
    rules.mods = vec![
        dayz_core::DayzMod {
            hash: 1,
            workshop_id: 1559212036,
            name: "Community Framework".into(),
        },
        dayz_core::DayzMod {
            hash: 2,
            workshop_id: 2490100317,
            name: "Rearmed Pack".into(),
        },
    ];
    let rules_for_check = rules.clone();
    app.servers = vec![dayz_core::ServerInfo {
        addr: addr.clone(),
        name: "测试服务器".into(),
        rules: Some(rules),
        ..Default::default()
    }];
    app.selected = Some(addr.clone());

    // Dialog shown from a Play-tab history click: the server is not the
    // browser selection, only the dialog knows about it.
    app.join_dialog = Some(dayz_ui::JoinDialog::new(addr.clone(), String::new()));
    app.tab = Tab::Play;
    render(&mut app, &ctx);
    assert!(app.join_dialog.is_some(), "dialog stays open without a click");

    // Server with no published mod list must also lay out.
    app.join_dialog = Some(dayz_ui::JoinDialog::new(
        "198.51.100.7:2402".parse().unwrap(),
        String::new(),
    ));
    render(&mut app, &ctx);

    // An installed copy older than the Workshop revision renders the
    // 「需更新」 badge and the 「更新模组（N）」 button.
    let base = std::env::temp_dir().join(format!("dayz-ui-smoke-mods-{}", std::process::id()));
    let workshop = base.join("steamapps").join("workshop");
    let item = workshop.join("content").join("221100").join("1559212036");
    std::fs::create_dir_all(&item).unwrap();
    std::fs::create_dir_all(base.join("steamapps").join("common").join("DayZ")).unwrap();
    std::fs::write(
        workshop.join("appworkshop_221100.acf"),
        "\"AppWorkshop\"\n{\n\t\"appid\"\t\t\"221100\"\n\t\"WorkshopItemsInstalled\"\n\t{\n\t\t\"1559212036\"\n\t\t{\n\t\t\t\"timeupdated\"\t\t\"1650000000\"\n\t\t}\n\t}\n}\n",
    )
    .unwrap();
    let install = dayz_core::GameInstall {
        app_id: 221100,
        name: "DayZ".into(),
        root: base.join("steamapps").join("common").join("DayZ"),
        library: base.clone(),
        ..Default::default()
    };
    app.mods = dayz_core::ModLibrary::scan(&install, &dayz_core::ModSettings::default());
    app.install = Some(install);
    app.store.config.mod_metadata_enabled = false;
    for (id, title, size) in [
        (1559212036u64, "Community Framework", 538_560u64),
        (2490100317u64, "Rearmed Pack", 1024),
    ] {
        app.mod_meta.insert(dayz_core::workshop::WorkshopItem {
            id,
            title: title.into(),
            file_size: size,
            time_updated: 1_700_000_000,
            result: 1,
            ..Default::default()
        });
    }
    app.selected = Some(addr.clone());
    app.join_dialog = Some(dayz_ui::JoinDialog::new(addr.clone(), String::new()));
    app.tab = Tab::Servers;
    render(&mut app, &ctx);

    let list = dayz_core::build_mod_list(
        Some(&rules_for_check),
        &app.mods,
        Some(&app.mod_meta),
    );
    assert_eq!(list.outdated_count(), 1, "1559212036 is installed but stale");
    assert_eq!(list.to_update(), vec![1559212036]);
    assert_eq!(list.to_download(), vec![2490100317]);
    let _ = std::fs::remove_dir_all(&base);
}
