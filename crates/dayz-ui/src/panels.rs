//! Play, Mods, Parameters, News and Settings tabs.

use std::path::PathBuf;


use dayz_core::launch::{self, LaunchMethod, LaunchPlan, LaunchRequest};
use dayz_core::util;
use dayz_core::webapi::{ServerSource, API_KEY_PAGE};

use crate::app::DayzApp;

// ------------------------------------------------------------------- Play tab

pub fn play(app: &mut DayzApp, ctx: &egui::Context, ui: &mut egui::Ui) {
    ui.add_space(8.0);
    if app.install.is_none() {
        ui.label(
            egui::RichText::new("未检测到 DayZ")
                .heading()
                .color(egui::Color32::from_rgb(235, 170, 90)),
        );
        ui.label("请先在 Steam 中安装 DayZ，或在「设置」里指定游戏安装目录。");
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            if ui.button("重新检测").clicked() {
                app.detect(ctx);
            }
            if ui.button("打开设置").clicked() {
                app.tab = crate::app::Tab::Settings;
            }
        });
        return;
    }

    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.horizontal_top(|ui| {
                // -------------------------------------------------- left column
                ui.allocate_ui_with_layout(
                    egui::vec2(ui.available_width() * 0.58, ui.available_height()),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| {
                        let install = app.install.clone().unwrap();
                        ui.label(egui::RichText::new("DayZ").size(28.0).strong());
                        ui.label(
                            egui::RichText::new(install.root.display().to_string())
                                .small()
                                .weak(),
                        );
                        ui.add_space(12.0);

                        let button = egui::Button::new(
                            egui::RichText::new("开始游戏").size(22.0).strong(),
                        )
                        .min_size(egui::vec2(260.0, 56.0));
                        if ui.add(button).clicked() {
                            app.launch(ctx, None, String::new());
                        }
                        ui.add_space(4.0);
                        ui.label(
                            egui::RichText::new(format!(
                                "{} · 已启用 {} 个模组",
                                crate::text::method_short(app.store.config.launch_method),
                                app.mods.enabled().len()
                            ))
                            .small()
                            .weak(),
                        );

                        ui.add_space(18.0);
                        ui.separator();
                        ui.add_space(6.0);
                        ui.label(egui::RichText::new("加入服务器").strong());
                        ui.horizontal(|ui| {
                            ui.add(
                                egui::TextEdit::singleline(&mut app.connect_addr)
                                    .hint_text("203.0.113.10:2302")
                                    .desired_width(200.0),
                            );
                            ui.add(
                                egui::TextEdit::singleline(&mut app.connect_password)
                                    .hint_text("密码")
                                    .password(true)
                                    .desired_width(110.0),
                            );
                            if ui.button("连接").clicked() {
                                app.connect_typed(ctx);
                            }
                        });
                        ui.label(
                            egui::RichText::new(
                                "支持 ip:port、域名:port 与 steam://connect/ip:port 三种写法",
                            )
                            .small()
                            .weak(),
                        );

                        ui.add_space(14.0);
                        ui.label(egui::RichText::new("最近进入的服务器").strong());
                        if app.store.config.history.is_empty() {
                            ui.label(
                                egui::RichText::new("暂无记录，进入一次服务器后就会出现在这里。")
                                    .small()
                                    .weak(),
                            );
                        }
                        let history = app.store.config.history.clone();
                        for entry in history.iter().take(8) {
                            ui.horizontal(|ui| {
                                let label = if entry.name.is_empty() {
                                    entry.addr.to_string()
                                } else {
                                    format!("{}  ·  {}", entry.name, entry.addr)
                                };
                                if ui.link(util::truncate_chars(&label, 60)).clicked() {
                                    app.request_join(ctx, entry.addr.clone(), String::new());
                                }
                                ui.label(
                                    egui::RichText::new(util::format_relative(entry.last_played))
                                        .small()
                                        .weak(),
                                );
                            });
                        }
                    },
                );

                // ------------------------------------------------- right column
                ui.allocate_ui_with_layout(
                    egui::vec2(ui.available_width(), ui.available_height()),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| {
                        ui.label(egui::RichText::new("启动配置").strong());
                        egui::Grid::new("play_summary")
                            .num_columns(2)
                            .spacing([10.0, 4.0])
                            .show(ui, |ui| {
                                ui.label(egui::RichText::new("启动方式").weak());
                                ui.label(crate::text::method_short(
                                    app.store.config.launch_method,
                                ));
                                ui.end_row();

                                ui.label(egui::RichText::new("玩家昵称").weak());
                                ui.label(if app.store.config.player_name.is_empty() {
                                    "幸存者"
                                } else {
                                    app.store.config.player_name.as_str()
                                });
                                ui.end_row();

                                ui.label(egui::RichText::new("配置目录").weak());
                                ui.label(if app.store.config.flags.profile_dir.is_empty() {
                                    "默认"
                                } else {
                                    app.store.config.flags.profile_dir.as_str()
                                });
                                ui.end_row();

                                ui.label(egui::RichText::new("模组").weak());
                                ui.label(format!("已启用 {} 个", app.mods.enabled().len()));
                                ui.end_row();

                                ui.label(egui::RichText::new("上次服务器").weak());
                                ui.label(match &app.store.config.last_server {
                                    Some(addr) => addr.to_string(),
                                    None => "—".to_string(),
                                });
                                ui.end_row();
                            });

                        ui.add_space(10.0);
                        ui.separator();
                        ui.add_space(6.0);
                        ui.label(egui::RichText::new("收藏的服务器").strong());
                        if app.store.config.favorites.is_empty() {
                            ui.label(
                                egui::RichText::new(
                                    "在服务器页面收藏后，就会固定显示在这里。",
                                )
                                .small()
                                .weak(),
                            );
                        }
                        let favorites = app.store.config.favorites.clone();
                        for addr in favorites.iter().take(8) {
                            ui.horizontal(|ui| {
                                if ui.link(addr.to_string()).clicked() {
                                    app.request_join(ctx, addr.clone(), String::new());
                                }
                                if ui.small_button("移除").clicked() {
                                    app.store.config.toggle_favorite(addr);
                                    app.store.mark_dirty();
                                }
                            });
                        }
                    },
                );
            });
        });
}

// ------------------------------------------------------------------- Mods tab

enum ModAction {
    Toggle(String, bool),
    Move(String, i32),
    Open(PathBuf),
    Workshop(u64),
    EnableAll(bool),
}

pub fn mods(app: &mut DayzApp, ctx: &egui::Context, ui: &mut egui::Ui) {
    ui.horizontal(|ui| {
        if ui.button("重新扫描").clicked() {
            app.rescan_mods(ctx);
        }
        if app.mods_busy {
            ui.spinner();
        }
        if ui.button("全部启用").clicked() {
            apply(app, ModAction::EnableAll(true));
        }
        if ui.button("全部禁用").clicked() {
            apply(app, ModAction::EnableAll(false));
        }
        ui.separator();
        ui.label(
            egui::RichText::new(format!(
                "模组 {} 个 · 占用 {} · 已启用 {} 个",
                app.mods.mods.len(),
                util::format_bytes(app.mods.total_size()),
                app.mods.enabled().len()
            ))
            .small(),
        );
    });
    ui.label(
        egui::RichText::new(
            "创意工坊内容由 Steam 负责安装；启动器只决定启用哪些模组、加载顺序以及 -mod= 列表。",
        )
        .small()
        .weak(),
    );
    ui.separator();

    if app.install.is_none() {
        ui.label("未检测到 DayZ，请在「设置」中指定游戏安装目录。");
        return;
    }
    if app.mods.mods.is_empty() {
        ui.add_space(20.0);
        ui.label(egui::RichText::new("没有已安装的模组").heading());
        ui.label("先在 Steam 创意工坊订阅模组，然后点击「重新扫描」。");
        return;
    }

    let mut order: Vec<usize> = (0..app.mods.mods.len()).collect();
    order.sort_by_key(|&index| {
        app.store
            .config
            .mods
            .order_of(&app.mods.mods[index].key())
    });

    let mut action: Option<ModAction> = None;
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            egui::Grid::new("mods_grid")
                .striped(true)
                .num_columns(6)
                .spacing([12.0, 4.0])
                .show(ui, |ui| {
                    ui.label(egui::RichText::new("启用").strong());
                    ui.label(egui::RichText::new("模组名称").strong());
                    ui.label(egui::RichText::new("来源").strong());
                    ui.label(egui::RichText::new("大小").strong());
                    ui.label(egui::RichText::new("顺序").strong());
                    ui.label(egui::RichText::new("操作").strong());
                    ui.end_row();

                    for (position, &index) in order.iter().enumerate() {
                        let module = &app.mods.mods[index];
                        let key = module.key();
                        let mut enabled = module.enabled;
                        if ui.checkbox(&mut enabled, "").changed() {
                            action = Some(ModAction::Toggle(key.clone(), enabled));
                        }
                        ui.label(util::truncate_chars(&module.name, 46))
                            .on_hover_text(module.path.display().to_string());
                        let source_label = crate::text::mod_source(module.source);
                        if source_label.is_empty() {
                            ui.label("");
                        } else {
                            ui.label(source_label);
                        }
                        ui.label(util::format_bytes(module.size));
                        ui.horizontal(|ui| {
                            if ui
                                .add_enabled(position > 0, egui::Button::new("上移").small())
                                .clicked()
                            {
                                action = Some(ModAction::Move(key.clone(), -1));
                            }
                            if ui
                                .add_enabled(
                                    position + 1 < order.len(),
                                    egui::Button::new("下移").small(),
                                )
                                .clicked()
                            {
                                action = Some(ModAction::Move(key.clone(), 1));
                            }
                        });
                        ui.horizontal(|ui| {
                            if ui.small_button("打开目录").clicked() {
                                action = Some(ModAction::Open(module.path.clone()));
                            }
                            if module.id > 0 && ui.small_button("工坊页面").clicked() {
                                action = Some(ModAction::Workshop(module.id));
                            }
                        });
                        ui.end_row();
                    }
                });
        });

    if let Some(action) = action {
        apply(app, action);
    }
}

fn apply(app: &mut DayzApp, action: ModAction) {
    match action {
        ModAction::Toggle(key, value) => {
            app.store.config.mods.set_enabled(&key, value);
            if let Some(module) = app.mods.mods.iter_mut().find(|m| m.key() == key) {
                module.enabled = value;
            }
        }
        ModAction::Move(key, delta) => {
            app.store.config.mods.move_entry(&key, delta);
            app.store.config.mods.sync(&app.mods.mods);
        }
        ModAction::Open(path) => {
            if let Err(err) = dayz_core::launch::open_external(&path.display().to_string()) {
                app.toast_error(format!("无法打开该目录：{err}"));
            }
        }
        ModAction::Workshop(id) => {
            if let Err(err) = dayz_core::launch::open_external(&dayz_core::workshop::workshop_url(id))
            {
                app.toast_error(format!("无法打开创意工坊页面：{err}"));
            }
        }
        ModAction::EnableAll(value) => {
            for module in app.mods.mods.iter_mut() {
                module.enabled = value;
                app.store.config.mods.set_enabled(&module.key(), value);
            }
            app.store.config.mods.sync(&app.mods.mods);
        }
    }
    app.store.mark_dirty();
}

// ------------------------------------------------------------- Parameters tab

pub fn parameters(app: &mut DayzApp, _ctx: &egui::Context, ui: &mut egui::Ui) {
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("启动方式").strong());
                ui.radio_value(
                    &mut app.store.config.launch_method,
                    LaunchMethod::Steam,
                    crate::text::method(LaunchMethod::Steam),
                );
                ui.radio_value(
                    &mut app.store.config.launch_method,
                    LaunchMethod::Direct,
                    crate::text::method(LaunchMethod::Direct),
                );
            });
            ui.label(
                egui::RichText::new(
                    "「通过 Steam 启动」用于普通启动，会由 Steam 调起 DayZ；\
                     加入服务器时始终直接运行安装目录里的 DayZ_BE.exe / DayZ_x64.exe 并附加 \
                     -connect 参数，避免官方启动器接管后不进入服务器。",
                )
                .small()
                .weak(),
            );
            ui.separator();

            ui.label(egui::RichText::new("启动开关").strong());
            egui::Grid::new("flags_grid")
                .num_columns(3)
                .spacing([24.0, 4.0])
                .show(ui, |ui| {
                    let flags = &mut app.store.config.flags;
                    ui.checkbox(&mut flags.nosplash, "-nosplash");
                    ui.checkbox(&mut flags.no_pause, "-noPause");
                    ui.checkbox(&mut flags.windowed, "-window");
                    ui.end_row();

                    ui.checkbox(&mut flags.do_logs, "-dologs");
                    ui.checkbox(&mut flags.admin_log, "-adminlog");
                    ui.checkbox(&mut flags.net_log, "-netlog");
                    ui.end_row();

                    ui.checkbox(&mut flags.freeze_check, "-freezecheck");
                    ui.checkbox(&mut flags.script_debug, "-scriptDebug");
                    ui.checkbox(&mut flags.file_patching, "-filePatching");
                    ui.end_row();

                    ui.checkbox(&mut flags.new_errors_are_warnings, "-newErrorsAreWarnings=1");
                    ui.checkbox(&mut flags.no_logs, "-noLogs");
                    ui.checkbox(&mut flags.use_battleye, "直接运行时启用 BattlEye");
                    ui.end_row();
                });

            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.label("CPU 线程 (-cpuCount=)");
                let mut value = app.store.config.flags.cpu_count.unwrap_or(0);
                if ui
                    .add(egui::DragValue::new(&mut value).speed(1.0))
                    .changed()
                {
                    let value = value.min(64);
                    app.store.config.flags.cpu_count =
                        if value == 0 { None } else { Some(value) };
                }
                ui.label("内存上限 (MB)");
                let mut value = app.store.config.flags.max_mem.unwrap_or(0);
                if ui
                    .add(egui::DragValue::new(&mut value).speed(64.0))
                    .changed()
                {
                    let value = value.min(262_144);
                    app.store.config.flags.max_mem =
                        if value == 0 { None } else { Some(value) };
                }
                ui.label("显存上限 (MB)");
                let mut value = app.store.config.flags.max_vram.unwrap_or(0);
                if ui
                    .add(egui::DragValue::new(&mut value).speed(128.0))
                    .changed()
                {
                    let value = value.min(262_144);
                    app.store.config.flags.max_vram =
                        if value == 0 { None } else { Some(value) };
                }
            });

            ui.horizontal(|ui| {
                ui.label("配置目录 (-profiles=)");
                ui.add(
                    egui::TextEdit::singleline(&mut app.store.config.flags.profile_dir)
                        .hint_text("默认：DayZ profiles")
                        .desired_width(320.0),
                );
            });
            ui.horizontal(|ui| {
                ui.label("BattlEye 路径 (-BEpath=)");
                ui.add(
                    egui::TextEdit::singleline(&mut app.store.config.flags.battleye_path)
                        .hint_text("自动")
                        .desired_width(320.0),
                );
            });
            ui.horizontal(|ui| {
                ui.label("额外参数");
                ui.add(
                    egui::TextEdit::singleline(&mut app.extra_args_text)
                        .hint_text("-dologs -scriptDebug=true")
                        .desired_width(420.0),
                )
                .on_hover_text("支持引号：-mods=\"a b\" 会保持为一个参数。");
            });

            ui.separator();
            ui.label(egui::RichText::new("命令行预览").strong());
            let mut preview = preview_for(app);
            ui.add_enabled(
                false,
                egui::TextEdit::multiline(&mut preview)
                    .code_editor()
                    .desired_rows(4)
                    .desired_width(f32::INFINITY),
            );
            ui.horizontal(|ui| {
                if ui.button("复制").clicked() {
                    ui.output_mut(|out| out.copied_text = preview.clone());
                }
                if ui.button("保存设置").clicked() {
                    app.save_config();
                }
            });
        });
}

fn preview_for(app: &mut DayzApp) -> String {
    let Some(install) = app.install.clone() else {
        return "未检测到 DayZ：预览需要安装路径。".to_string();
    };
    let request = LaunchRequest {
        install,
        steam_exe: app.steam.as_ref().map(|s| s.steam_executable()),
        method: app.store.config.launch_method,
        flags: app.store.config.flags.clone(),
        player_name: app.store.config.player_name.clone(),
        server: None,
        mod_paths: app.mods.mod_paths(),
    };
    match LaunchPlan::build(&request) {
        Ok(plan) => plan.preview,
        Err(err) => format!("<{err}>"),
    }
}

// ------------------------------------------------------------------- News tab

pub fn news(app: &mut DayzApp, ctx: &egui::Context, ui: &mut egui::Ui) {
    ui.horizontal(|ui| {
        if ui.button("刷新").clicked() {
            app.reload_news(ctx);
        }
        if app.news_busy {
            ui.spinner();
        }
        ui.label(
            egui::RichText::new("来源：DayZ 的 Steam 新闻（App 221100）")
                .small()
                .weak(),
        );
    });
    ui.separator();

    if app.news.is_empty() {
        ui.label(if app.news_busy {
            "正在加载…"
        } else {
            "还没有新闻，点击「刷新」加载。"
        });
        return;
    }

    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            for item in &app.news {
                ui.label(egui::RichText::new(&item.title).strong().size(16.0));
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new(util::format_datetime(item.date))
                            .small()
                            .weak(),
                    );
                    if !item.author.is_empty() {
                        ui.label(egui::RichText::new(&item.author).small().weak());
                    }
                    if ui.small_button("打开").clicked() {
                        let _ = dayz_core::launch::open_external(&item.url);
                    }
                });
                let preview: String = item
                    .contents
                    .lines()
                    .filter(|line| !line.trim().is_empty())
                    .take(4)
                    .collect::<Vec<_>>()
                    .join(" ");
                if !preview.trim().is_empty() {
                    ui.label(util::truncate_chars(&preview, 420));
                }
                ui.add_space(8.0);
                ui.separator();
            }
        });
}

// --------------------------------------------------------------- Settings tab

pub fn settings(app: &mut DayzApp, ctx: &egui::Context, ui: &mut egui::Ui) {
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            // ---------------------------------------------------- 安装位置
            section(ui, "安装位置");
            egui::Grid::new("settings_paths")
                .num_columns(2)
                .spacing([12.0, 6.0])
                .show(ui, |ui| {
                    ui.label("Steam 目录");
                    ui.horizontal(|ui| {
                        ui.add(
                            egui::TextEdit::singleline(&mut app.steam_root_text)
                                .hint_text(r"C:\Program Files (x86)\Steam")
                                .desired_width(360.0),
                        );
                        if ui.button("重新检测").clicked() {
                            app.store.config.steam_root = Some(PathBuf::from(
                                app.steam_root_text.trim(),
                            ));
                            app.detect(ctx);
                        }
                    });
                    ui.end_row();

                    ui.label("DayZ 目录");
                    ui.horizontal(|ui| {
                        ui.add(
                            egui::TextEdit::singleline(&mut app.dayz_root_text)
                                .hint_text(
                                    r"C:\Program Files (x86)\Steam\steamapps\common\DayZ",
                                )
                                .desired_width(360.0),
                        );
                        if ui.button("应用").clicked() {
                            app.store.config.dayz_root = Some(PathBuf::from(
                                app.dayz_root_text.trim(),
                            ));
                            app.detect(ctx);
                        }
                    });
                    ui.end_row();
                });
            hint(
                ui,
                "两项都留空时，启动器会自动查询 Windows 注册表、Steam 的 libraryfolders.vdf \
                 以及常见的默认路径。",
            );

            // -------------------------------------------------- 游戏与身份
            section(ui, "游戏与身份");
            ui.horizontal(|ui| {
                ui.label("游戏版本");
                let mut stable = app.store.config.app_id == dayz_core::DAYZ_APP_ID;
                if ui
                    .radio_value(&mut stable, true, "DayZ 正式版（221100）")
                    .clicked()
                {
                    app.store.config.app_id = dayz_core::DAYZ_APP_ID;
                    app.detect(ctx);
                }
                if ui
                    .radio_value(&mut stable, false, "DayZ 实验版（1024020）")
                    .clicked()
                {
                    app.store.config.app_id = dayz_core::DAYZ_EXPERIMENTAL_APP_ID;
                    app.detect(ctx);
                }
            });
            ui.horizontal(|ui| {
                ui.label("玩家昵称");
                ui.add(
                    egui::TextEdit::singleline(&mut app.store.config.player_name)
                        .hint_text("幸存者")
                        .desired_width(220.0),
                );
                hint(ui, "会作为 -name= 参数传给游戏");
            });

            // ------------------------------------------------ 服务器浏览器
            section(ui, "服务器浏览器");
            egui::Grid::new("settings_browser")
                .num_columns(2)
                .spacing([12.0, 8.0])
                .show(ui, |ui| {
                    ui.label("数据源");
                    ui.horizontal(|ui| {
                        let current = app.store.config.server_source;
                        egui::ComboBox::from_id_source("server_source")
                            .selected_text(crate::text::source(current))
                            .width(240.0)
                            .show_ui(ui, |ui| {
                                for source in ServerSource::ALL {
                                    if ui
                                        .selectable_label(
                                            current == source,
                                            crate::text::source(source),
                                        )
                                        .clicked()
                                    {
                                        app.store.config.server_source = source;
                                    }
                                }
                            });
                        hint(
                            ui,
                            "Web API 直接返回服务器名、地图与人数，无需等待 UDP 探测。",
                        );
                    });
                    ui.end_row();

                    ui.label("Web API 密钥");
                    ui.horizontal(|ui| {
                        ui.add(
                            egui::TextEdit::singleline(&mut app.store.config.web_api_key)
                                .password(true)
                                .hint_text("32 位十六进制字符串")
                                .desired_width(280.0),
                        );
                        if ui.button("测试").clicked() {
                            app.test_web_api_key(ctx);
                        }
                        if app.key_check_busy {
                            ui.spinner();
                        }
                        if ui.button("免费申请").clicked() {
                            if let Err(err) = launch::open_external(API_KEY_PAGE) {
                                app.toast_error(format!("无法打开浏览器：{err}"));
                            }
                        }
                        let has_key = app.store.config.has_web_api_key();
                        let (text, color) = if has_key {
                            ("已填写密钥", egui::Color32::from_rgb(120, 200, 120))
                        } else {
                            (
                                "未填写密钥 — Web API 数据源无法使用",
                                egui::Color32::from_rgb(235, 170, 90),
                            )
                        };
                        ui.label(egui::RichText::new(text).small().color(color));
                    });
                    ui.end_row();

                    ui.label("预取条数");
                    ui.horizontal(|ui| {
                        let mut limit = app.store.config.web_api_limit;
                        if ui
                            .add(
                                egui::Slider::new(
                                    &mut limit,
                                    dayz_core::config::WEB_API_LIMIT_MIN
                                        ..=dayz_core::config::WEB_API_LIMIT_MAX,
                                )
                                .step_by(10.0),
                            )
                            .changed()
                        {
                            app.store.config.web_api_limit = limit;
                        }
                        hint(
                            ui,
                            "作为请求的 limit 参数发送，范围 10–200 台，上限越大返回越慢。",
                        );
                    });
                    ui.end_row();
                });
            hint(
                ui,
                &format!(
                    "密钥可免费申请：{API_KEY_PAGE}。也可以设置环境变量 STEAM_WEB_API_KEY，\
                     但配置文件里的值优先；与其他设置一样，密钥以明文 JSON 保存。"
                ),
            );

            // ------------------------------------------ 模组下载（SteamCMD）
            section(ui, "模组下载（SteamCMD）");
            egui::Grid::new("settings_steamcmd")
                .num_columns(2)
                .spacing([12.0, 8.0])
                .show(ui, |ui| {
                    ui.label("steamcmd 路径");
                    ui.horizontal(|ui| {
                        let edited = ui.add(
                            egui::TextEdit::singleline(&mut app.store.config.steamcmd_path)
                                .hint_text(
                                    "填 steamcmd.exe 的完整路径，或它所在的文件夹；留空则自动检测",
                                )
                                .desired_width(320.0),
                        );
                        if edited.changed() {
                            app.store.mark_dirty();
                        }
                        if ui.button("检测").clicked() {
                            app.check_steamcmd(ctx);
                        }
                        if app.steamcmd_check_busy {
                            ui.spinner();
                        }
                    });
                    ui.end_row();

                    ui.label("");
                    hint(
                        ui,
                        "可以粘贴「C:\\steamcmd\\steamcmd.exe」这样的完整路径，也可以只填文件夹\
                         「C:\\steamcmd」——启动器会自动在里面找 steamcmd.exe / steamcmd.sh；\
                         从资源管理器「复制文件地址」带引号的路径同样可以。",
                    );
                    ui.end_row();

                    ui.label("SteamCMD 账号");
                    ui.horizontal(|ui| {
                        let edited = ui.add(
                            egui::TextEdit::singleline(&mut app.store.config.steamcmd_login)
                                .hint_text("留空 = 匿名登录（anonymous）")
                                .desired_width(220.0),
                        );
                        if edited.changed() {
                            app.store.mark_dirty();
                        }
                        hint(ui, "DayZ 工坊物品通常要求使用拥有游戏的账号。");
                    });
                    ui.end_row();

                    let named_login = {
                        let name = app.store.config.steamcmd_login.trim();
                        !name.is_empty() && !name.eq_ignore_ascii_case("anonymous")
                    };
                    ui.label("SteamCMD 密码");
                    ui.horizontal(|ui| {
                        let edited = ui.add_enabled(
                            named_login,
                            egui::TextEdit::singleline(&mut app.store.config.steamcmd_password)
                                .password(true)
                                .hint_text("使用账号登录时填写密码")
                                .desired_width(220.0),
                        );
                        if edited.changed() {
                            app.store.mark_dirty();
                        }
                        hint(ui, "密码以明文保存在本机 config.json。");
                    });
                    ui.end_row();

                    ui.label("Steam 令牌验证码");
                    ui.horizontal(|ui| {
                        ui.add_enabled(
                            named_login,
                            egui::TextEdit::singleline(&mut app.steamcmd_guard)
                                .hint_text("一次性验证码，仅在账号启用 Steam 令牌时需要")
                                .desired_width(220.0),
                        );
                        hint(ui, "不会保存；每次下载完成后自动清空。");
                    });
                    ui.end_row();

                    ui.label("下载行为");
                    ui.horizontal(|ui| {
                        ui.checkbox(
                            &mut app.store.config.mod_metadata_enabled,
                            "显示工坊信息（名称 / 大小 / 更新时间）",
                        );
                        ui.checkbox(
                            &mut app.store.config.auto_fetch_mods,
                            "选中服务器时自动下载缺失模组",
                        );
                    });
                    ui.end_row();
                });

            if let Some(status) = &app.steamcmd_status {
                let bad = status.starts_with("未找到");
                ui.label(
                    egui::RichText::new(status)
                        .small()
                        .color(if bad {
                            egui::Color32::from_rgb(235, 170, 90)
                        } else {
                            egui::Color32::from_rgb(120, 200, 120)
                        }),
                );
            }

            hint(
                ui,
                "Steam Web API 只能读取工坊物品信息（GetPublishedFileDetails，无需密钥）；\
                 替账号「订阅」需要发行商密钥的 SubscribePublishedFile 接口，第三方程序无法调用。\
                 因此缺失模组改用 Valve 官方 SteamCMD 下载到本机的创意工坊缓存目录，\
                 下载完成后 DayZ 会把它当成已订阅的模组读取。\
                 DayZ 的工坊物品通常不接受匿名下载：请填写拥有 DayZ 的 Steam 账号、密码，\
                 启用了 Steam 令牌时再填一次性验证码；下载失败时启动器会备份工坊缓存并逐项重试一次。\
                 Linux 需要先安装 32 位运行库：sudo apt install lib32gcc-s1 libc6:i386。",
            );
            hint(
                ui,
                "命令行等价写法：dayz mods --server 1.2.3.4:2302 --download",
            );

            // -------------------------------------------------- 网络与行为
            section(ui, "网络与行为");
            egui::Grid::new("settings_network")
                .num_columns(2)
                .spacing([12.0, 8.0])
                .show(ui, |ui| {
                    ui.label("探测超时");
                    ui.horizontal(|ui| {
                        let mut value = app.store.config.query_timeout_ms as u32;
                        if ui
                            .add(egui::Slider::new(&mut value, 200..=5000).suffix(" ms"))
                            .changed()
                        {
                            app.store.config.query_timeout_ms = value as u64;
                        }
                        hint(ui, "单台服务器 A2S 查询的最长等待时间。");
                    });
                    ui.end_row();

                    ui.label("并发线程");
                    ui.horizontal(|ui| {
                        let mut workers = app.store.config.query_workers as u32;
                        if ui.add(egui::Slider::new(&mut workers, 1..=64)).changed() {
                            app.store.config.query_workers = workers as usize;
                        }
                        hint(ui, "同时探测的服务器数量，过大容易被路由器丢包。");
                    });
                    ui.end_row();

                    ui.label("启动行为");
                    ui.horizontal(|ui| {
                        ui.checkbox(&mut app.store.config.news_enabled, "启动时加载新闻");
                        ui.checkbox(
                            &mut app.store.config.close_on_launch,
                            "启动游戏后关闭启动器",
                        );
                    });
                    ui.end_row();
                });

            // ------------------------------------------------------ 界面
            section(ui, "界面");
            egui::Grid::new("settings_ui")
                .num_columns(2)
                .spacing([12.0, 8.0])
                .show(ui, |ui| {
                    ui.label("界面缩放");
                    ui.horizontal(|ui| {
                        let mut scale = app.store.config.ui_scale;
                        if ui
                            .add(egui::Slider::new(&mut scale, 0.8..=1.6).step_by(0.05))
                            .changed()
                        {
                            app.store.config.ui_scale = scale;
                        }
                        hint(ui, "4K 屏幕上可适当放大。");
                    });
                    ui.end_row();

                    ui.label("中文字体");
                    ui.label(match &app.cjk_font {
                        Some(font) => {
                            let index = if font.index == 0 {
                                String::new()
                            } else {
                                format!("#{}", font.index)
                            };
                            format!("{}{}", font.path, index)
                        }
                        None => "未找到，汉字可能显示为方块".to_string(),
                    });
                    ui.end_row();
                });

            // ------------------------------------------------------ 保存
            ui.add_space(12.0);
            ui.separator();
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if ui
                    .add(egui::Button::new(
                        egui::RichText::new("保存设置").strong(),
                    ))
                    .clicked()
                {
                    if app.store.config.steam_root.is_none()
                        && !app.steam_root_text.trim().is_empty()
                    {
                        app.store.config.steam_root =
                            Some(PathBuf::from(app.steam_root_text.trim()));
                    }
                    if app.store.config.dayz_root.is_none()
                        && !app.dayz_root_text.trim().is_empty()
                    {
                        app.store.config.dayz_root =
                            Some(PathBuf::from(app.dayz_root_text.trim()));
                    }
                    app.save_config();
                    app.detect(ctx);
                }
                if ui.button("复制配置路径").clicked() {
                    ui.output_mut(|out| out.copied_text = app.store.path.display().to_string());
                }
                if ui.button("重新执行检测").clicked() {
                    app.detect(ctx);
                }
            });
            hint(
                ui,
                &format!("配置文件：{}", app.store.path.display()),
            );
        });
}

/// Section heading: strong text plus a separator, one per settings group.
fn section(ui: &mut egui::Ui, title: &str) {
    ui.add_space(10.0);
    ui.label(egui::RichText::new(title).strong().size(15.0));
    ui.add_space(2.0);
    ui.separator();
}

/// Secondary explanatory text, dimmed and small.
fn hint(ui: &mut egui::Ui, text: &str) {
    ui.label(egui::RichText::new(text).small().weak());
}
