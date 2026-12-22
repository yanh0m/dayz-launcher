//! The «加入服务器» confirmation dialog.
//!
//! Before the launcher starts DayZ for a server, it shows the server's
//! required Workshop mods together with their local state (installed /
//! disabled / missing), so the player can fill in the gaps with SteamCMD
//! before joining instead of getting kicked on connect.

use dayz_core::modlist::ModState;
use dayz_core::server::ServerAddr;
use dayz_core::util;

use crate::app::DayzApp;

/// State of the dialog while it is open.
pub struct JoinDialog {
    pub addr: ServerAddr,
    pub password: String,
}

impl JoinDialog {
    pub fn new(addr: ServerAddr, password: String) -> Self {
        Self { addr, password }
    }
}

enum Action {
    None,
    Cancel,
    Join,
    Download(Vec<u64>),
    Rescan,
    RefreshMeta,
}

/// Draw the dialog for the current frame, if it is open.
pub fn show(app: &mut DayzApp, ctx: &egui::Context) {
    let Some(dialog) = app.join_dialog.as_ref() else {
        return;
    };
    let addr = dialog.addr.clone();
    let mut password = dialog.password.clone();
    let mut open = true;
    let mut action = Action::None;

    // Dim the rest of the window and swallow clicks behind the dialog.
    let screen = ctx.screen_rect();
    egui::Area::new(egui::Id::new("join_dialog_dim"))
        .order(egui::Order::Foreground)
        .fixed_pos(screen.min)
        .interactable(true)
        .show(ctx, |ui| {
            let (rect, _) = ui.allocate_exact_size(screen.size(), egui::Sense::click());
            ui.painter()
                .rect_filled(rect, 0.0, egui::Color32::from_black_alpha(150));
        });

    let list = app.server_mods(&addr);
    let rules_known = app.server_rules(&addr).is_some();
    let loading = !rules_known && app.details_busy;
    let name = app.server_name(&addr);
    let installing = app.mod_download_busy.is_some();
    let meta_busy = app.mod_meta_busy.is_some();
    let installs_found = app.install.is_some();

    egui::Window::new("加入服务器")
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .order(egui::Order::Foreground)
        .default_width(560.0)
        .open(&mut open)
        .show(ctx, |ui| {
            ui.set_max_width(560.0);

            ui.label(
                egui::RichText::new(util::truncate_chars(&name, 46))
                    .size(17.0)
                    .strong(),
            );
            ui.label(
                egui::RichText::new(addr.to_string())
                    .monospace()
                    .small()
                    .weak(),
            );
            ui.add_space(4.0);
            ui.separator();
            ui.add_space(2.0);

            if loading {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label("正在读取服务器的模组列表…");
                });
            } else if !rules_known {
                ui.label(
                    egui::RichText::new("这台服务器没有公布模组列表，无法在本地核对安装状态。")
                        .color(egui::Color32::from_rgb(235, 170, 90)),
                );
                ui.label(
                    egui::RichText::new(
                        "社区 API 没有收录它，它也没有响应 A2S_RULES。仍可尝试加入，\
                         但若服务器装了模组，可能会在连接时被踢出。",
                    )
                    .small()
                    .weak(),
                );
            } else if list.is_empty() {
                ui.label(
                    egui::RichText::new("原版服务器，无需任何创意工坊模组，可以直接加入。")
                        .color(egui::Color32::from_rgb(120, 200, 130)),
                );
            } else {
                // ---- summary line
                let installed = list
                    .mods
                    .iter()
                    .filter(|m| m.state == ModState::Installed)
                    .count();
                let missing = list
                    .mods
                    .iter()
                    .filter(|m| m.state == ModState::Missing)
                    .count();
                let disabled = list.mods.len() - installed - missing;
                let outdated = list.outdated_count();
                let mut summary = format!(
                    "所需模组 {} 个 · 已安装 {} · 缺失 {}",
                    list.mods.len(),
                    installed,
                    missing
                );
                if disabled > 0 {
                    summary.push_str(&format!(" · 已停用 {disabled}"));
                }
                if outdated > 0 {
                    summary.push_str(&format!(" · 可更新 {outdated}"));
                }
                if list.total_size() > 0 {
                    summary.push_str(&format!(" · 共 {}", util::format_bytes(list.total_size())));
                }
                let (ready_text, ready_color) = if !list.is_ready() {
                    (
                        "模组未齐，补齐后才能加入".to_string(),
                        egui::Color32::from_rgb(235, 170, 90),
                    )
                } else if outdated > 0 {
                    (
                        format!("模组齐全，但有 {outdated} 个可更新"),
                        egui::Color32::from_rgb(235, 170, 90),
                    )
                } else {
                    (
                        "全部就绪，可以加入".to_string(),
                        egui::Color32::from_rgb(120, 200, 130),
                    )
                };
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new(&summary).strong());
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(egui::RichText::new(ready_text).small().color(ready_color));
                    });
                });
                if meta_busy {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label(egui::RichText::new("正在读取工坊信息").small().weak());
                    });
                }

                // ---- the mod table
                ui.add_space(2.0);
                egui::ScrollArea::vertical()
                    .id_source("join_dialog_mods")
                    .max_height(280.0)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        egui::Grid::new("join_dialog_mod_grid")
                            .num_columns(5)
                            .spacing([8.0, 4.0])
                            .striped(true)
                            .show(ui, |ui| {
                                ui.label(egui::RichText::new("状态").small().weak());
                                ui.label(egui::RichText::new("模组").small().weak());
                                ui.label(egui::RichText::new("工坊 ID").small().weak());
                                ui.label(egui::RichText::new("大小").small().weak());
                                ui.label(egui::RichText::new("").small().weak());
                                ui.end_row();

                                for module in &list.mods {
                                    let (badge, color, tip) = if module.needs_update() {
                                        (
                                            "需更新",
                                            egui::Color32::from_rgb(235, 170, 90),
                                            "本地已安装，但创意工坊已有新版本；服务端会比对模组版本，建议先更新再加入",
                                        )
                                    } else {
                                        match module.state {
                                            ModState::Installed => (
                                                "已安装",
                                                egui::Color32::from_rgb(120, 200, 130),
                                                "本地已安装并启用",
                                            ),
                                            ModState::Disabled => (
                                                "已停用",
                                                egui::Color32::from_rgb(220, 180, 90),
                                                "本地已安装，但在「模组」页被停用",
                                            ),
                                            ModState::Missing => (
                                                "缺失",
                                                egui::Color32::from_rgb(220, 110, 100),
                                                "本地没有安装，需要下载",
                                            ),
                                        }
                                    };
                                    ui.add(
                                        egui::Label::new(
                                            egui::RichText::new(badge).small().color(color),
                                        )
                                        .sense(egui::Sense::hover()),
                                    )
                                    .on_hover_text(tip);
                                    ui.label(util::truncate_chars(&module.name, 30))
                                        .on_hover_text(&module.name);
                                    ui.label(
                                        egui::RichText::new(module.id.to_string())
                                            .monospace()
                                            .small()
                                            .weak(),
                                    );
                                    ui.label(
                                        egui::RichText::new(if module.size > 0 {
                                            util::format_bytes(module.size)
                                        } else {
                                            "—".to_string()
                                        })
                                        .small()
                                        .weak(),
                                    );
                                    if ui.small_button("工坊").clicked() {
                                        if let Err(err) = dayz_core::launch::open_external(
                                            &module.workshop_url(),
                                        ) {
                                            app.toast_error(format!(
                                                "无法打开创意工坊页面：{err}"
                                            ));
                                        }
                                    }
                                    ui.end_row();
                                }
                            });
                    });

                if !list.is_ready() {
                    ui.add_space(2.0);
                    ui.label(
                        egui::RichText::new(
                            "「下载缺失模组」使用 Valve 官方 SteamCMD 把模组下载到创意工坊\
                             缓存目录，效果等同于在 Steam 里订阅；下载完成后会自动重新扫描。",
                        )
                        .small()
                        .weak(),
                    );
                }

                if outdated > 0 {
                    ui.add_space(2.0);
                    ui.label(
                        egui::RichText::new(format!(
                            "有 {outdated} 个模组的本地版本比创意工坊旧：点「更新模组」后由 SteamCMD \
                             重新拉取这些条目（等同于在 Steam 里等待更新完成），结束后会自动重新扫描。"
                        ))
                        .small()
                        .color(egui::Color32::from_rgb(235, 170, 90)),
                    );
                }
            }

            if let Some(log) = &app.mod_download_log {
                ui.add_space(2.0);
                ui.label(
                    egui::RichText::new(util::truncate_chars(log, 300))
                        .small()
                        .color(egui::Color32::from_rgb(210, 200, 150)),
                );
            }
            if let Some(err) = &app.mod_meta_error {
                ui.label(
                    egui::RichText::new(format!("工坊信息读取失败：{err}"))
                        .small()
                        .color(egui::Color32::from_rgb(230, 160, 120)),
                );
            }
            if installing {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(egui::RichText::new("SteamCMD 正在下载模组…").small());
                });
            }

            // ---- password (only for servers that report one)
            let needs_password = app
                .details
                .as_ref()
                .filter(|d| d.addr == addr)
                .map(|d| d.password)
                .or_else(|| {
                    app.servers
                        .iter()
                        .find(|s| s.addr == addr)
                        .map(|s| s.password)
                })
                .unwrap_or(false);
            if needs_password {
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    ui.label("服务器密码");
                    ui.add(
                        egui::TextEdit::singleline(&mut password)
                            .password(true)
                            .desired_width(220.0),
                    );
                });
            }

            ui.add_space(6.0);
            ui.separator();
            ui.add_space(2.0);

            let to_download = list.to_download();
            let to_update = list.to_update();
            let can_download = !to_download.is_empty() && !installing;
            let can_update = !to_update.is_empty() && !installing;
            let can_join = list.is_ready() && installs_found;

            // Primary row: the two things that change the local install, then
            // the join button, with 取消 pinned to the right.
            ui.horizontal(|ui| {
                let join_button = egui::Button::new(
                    egui::RichText::new("加入服务器").size(16.0).strong(),
                )
                .min_size(egui::vec2(120.0, 32.0));
                let response = ui.add_enabled(can_join, join_button);
                let response = if !installs_found {
                    response.on_disabled_hover_text("没有找到 DayZ 安装目录，请先在「设置」里指定")
                } else if !list.is_ready() {
                    response.on_disabled_hover_text("请先补齐或启用缺失的模组")
                } else if can_update {
                    response.on_hover_text("有模组可更新，建议先点「更新模组」")
                } else {
                    response
                };
                if response.clicked() {
                    action = Action::Join;
                }

                let download_label = if to_download.is_empty() {
                    "下载缺失模组".to_string()
                } else {
                    format!("下载缺失模组（{}）", to_download.len())
                };
                if ui
                    .add_enabled(
                        can_download,
                        egui::Button::new(download_label).min_size(egui::vec2(130.0, 32.0)),
                    )
                    .on_disabled_hover_text(if installing {
                        "SteamCMD 正在运行"
                    } else {
                        "所有模组都已安装"
                    })
                    .clicked()
                {
                    action = Action::Download(to_download.clone());
                }

                let update_label = if to_update.is_empty() {
                    "更新模组".to_string()
                } else {
                    format!("更新模组（{}）", to_update.len())
                };
                if ui
                    .add_enabled(
                        can_update,
                        egui::Button::new(update_label).min_size(egui::vec2(110.0, 32.0)),
                    )
                    .on_disabled_hover_text(if installing {
                        "SteamCMD 正在运行"
                    } else {
                        "所有模组都是最新版本"
                    })
                    .clicked()
                {
                    action = Action::Download(to_update.clone());
                }

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("取消").clicked() {
                        action = Action::Cancel;
                    }
                });
            });

            // Secondary row: read-only helpers.
            ui.horizontal(|ui| {
                if ui
                    .add_enabled(!installing, egui::Button::new("重新扫描模组").small())
                    .clicked()
                {
                    action = Action::Rescan;
                }
                if ui
                    .add_enabled(
                        !meta_busy && rules_known && !list.is_empty(),
                        egui::Button::new("刷新工坊信息").small(),
                    )
                    .clicked()
                {
                    action = Action::RefreshMeta;
                }
            });

        });

    // Persist the edited password back so it survives a repaint.
    if let Some(dialog) = app.join_dialog.as_mut() {
        dialog.password = password.clone();
    }
    if !open {
        action = Action::Cancel;
    }

    match action {
        Action::None => {}
        Action::Cancel => {
            app.join_dialog = None;
        }
        Action::Join => {
            app.join_dialog = None;
            app.launch(ctx, Some(addr), password);
        }
        Action::Download(ids) => {
            app.download_server_mods(ctx, ids);
        }
        Action::Rescan => {
            app.rescan_mods(ctx);
        }
        Action::RefreshMeta => {
            app.mod_meta_error = None;
            app.fetch_mod_meta(ctx);
        }
    }
}
