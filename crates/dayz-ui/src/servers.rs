//! Server browser tab: filters, the result grid and the details panel.

use dayz_core::server::{ServerAddr, ServerInfo, SortKey};
use dayz_core::{launch, util, workshop};

use crate::app::DayzApp;
use crate::text;

const MAPS: [(&str, &str); 7] = [
    ("全部地图", ""),
    ("切尔诺鲁斯", "chernarusplus"),
    ("利沃尼亚", "livonia"),
    ("萨哈林", "sakhal"),
    ("纳马尔斯克", "namalsk"),
    ("埃塞克", "essecker"),
    ("鹿岛", "deerisle"),
];

const SORT_KEYS: [SortKey; 5] = [
    SortKey::Players,
    SortKey::Ping,
    SortKey::Name,
    SortKey::Map,
    SortKey::Mods,
];

/// Fixed column widths for everything except the (flexible) server name.
const COL_PLAYERS: f32 = 62.0;
const COL_PING: f32 = 56.0;
const COL_MAP: f32 = 108.0;
const COL_MODS: f32 = 44.0;
const COL_VIEW: f32 = 46.0;
const COL_BE: f32 = 32.0;
const COL_PW: f32 = 32.0;
const ROW_HEIGHT: f32 = 20.0;
const ROW_GAP: f32 = 6.0;

fn fixed_width() -> f32 {
    COL_PLAYERS + COL_PING + COL_MAP + COL_MODS + COL_VIEW + COL_BE + COL_PW + ROW_GAP * 7.0
}

pub fn servers_tab(app: &mut DayzApp, ctx: &egui::Context, ui: &mut egui::Ui) {
    toolbar(app, ctx, ui);
    ui.add_space(2.0);

    let view = visible(app);
    let gap = 10.0;
    let detail_width = 400.0_f32.min(ui.available_width() * 0.42);
    let table_width = (ui.available_width() - detail_width - gap).max(340.0);

    ui.horizontal_top(|ui| {
        ui.allocate_ui_with_layout(
            egui::vec2(table_width, ui.available_height()),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                table(app, ctx, ui, &view);
            },
        );
        ui.add_space(gap);
        ui.separator();
        ui.allocate_ui_with_layout(
            egui::vec2(detail_width, ui.available_height()),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                egui::ScrollArea::vertical()
                    .id_source("details_scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| details(app, ctx, ui, &view));
            },
        );
    });
}

fn toolbar(app: &mut DayzApp, ctx: &egui::Context, ui: &mut egui::Ui) {
    // ---- row 1: search, map, sort, refresh
    ui.horizontal(|ui| {
        ui.label("搜索");
        ui.add(
            egui::TextEdit::singleline(&mut app.filter.search)
                .hint_text("服务器名 / 地图 / 关键词")
                .desired_width(190.0),
        );

        ui.add_space(4.0);
        ui.label("地图");
        let current = MAPS
            .iter()
            .find(|(_, value)| *value == app.filter.map.as_str())
            .map(|(label, _)| *label)
            .unwrap_or("全部地图");
        egui::ComboBox::from_id_source("map_filter")
            .selected_text(current)
            .width(120.0)
            .show_ui(ui, |ui| {
                for (label, value) in MAPS {
                    if ui
                        .selectable_label(app.filter.map == value, label)
                        .clicked()
                    {
                        app.filter.map = value.to_string();
                    }
                }
            });

        ui.add_space(4.0);
        ui.label("排序");
        egui::ComboBox::from_id_source("sort_key")
            .selected_text(text::sort(app.sort))
            .width(110.0)
            .show_ui(ui, |ui| {
                for key in SORT_KEYS {
                    if ui.selectable_label(app.sort == key, text::sort(key)).clicked() {
                        app.sort = key;
                    }
                }
            });
        ui.checkbox(&mut app.sort_desc, "降序");

        ui.add_space(6.0);
        ui.separator();

        if app.browser_busy {
            ui.spinner();
            let progress = if app.browser_total > 0 {
                format!("{} / {} 已测速", app.browser_done, app.browser_total)
            } else {
                "正在请求服务器列表…".to_string()
            };
            ui.label(egui::RichText::new(progress).small().weak());
        } else if ui
            .add(egui::Button::new(if app.servers.is_empty() {
                "获取服务器列表"
            } else {
                "刷新列表"
            }))
            .clicked()
        {
            app.refresh_servers(ctx);
        }

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(
                egui::RichText::new(format!("已加载 {} 个", app.servers.len()))
                    .small()
                    .weak(),
            );
        });
    });

    // ---- row 2: filters, grouped so they stay readable on narrow windows
    ui.horizontal_wrapped(|ui| {
        ui.label(egui::RichText::new("筛选").small().weak());
        ui.checkbox(&mut app.filter.hide_full, "隐藏满员");
        ui.checkbox(&mut app.filter.hide_empty, "隐藏空服");
        ui.checkbox(&mut app.filter.hide_password, "无需密码");
        ui.separator();
        ui.checkbox(&mut app.filter.first_person_only, "仅第一人称");
        ui.separator();
        ui.checkbox(&mut app.filter.modded_only, "有模组");
        ui.checkbox(&mut app.filter.hide_modded, "仅原版");
        ui.separator();
        ui.checkbox(&mut app.filter.battleye_only, "BattlEye");
        ui.checkbox(&mut app.filter.official_only, "官方服");
        ui.checkbox(&mut app.filter.community_only, "社区服");
        if ui.small_button("重置筛选").clicked() {
            let search = std::mem::take(&mut app.filter.search);
            app.filter = Default::default();
            app.filter.search = search;
        }
    });
    ui.separator();
}

fn visible(app: &DayzApp) -> Vec<usize> {
    let mut view: Vec<usize> = (0..app.servers.len())
        .filter(|&index| app.filter.matches(&app.servers[index]))
        .collect();
    let key = app.sort;
    let desc = app.sort_desc;
    view.sort_by(|&a, &b| {
        let (left, right) = (&app.servers[a], &app.servers[b]);
        let ordering = match key {
            SortKey::Players => left.players.cmp(&right.players),
            SortKey::Ping => right.ping_ms.cmp(&left.ping_ms),
            SortKey::Name => left
                .name
                .to_lowercase()
                .cmp(&right.name.to_lowercase()),
            SortKey::Map => left.map.to_lowercase().cmp(&right.map.to_lowercase()),
            SortKey::Mods => left.mod_count().cmp(&right.mod_count()),
        };
        if desc {
            ordering.reverse()
        } else {
            ordering
        }
    });
    view
}

fn table(app: &mut DayzApp, ctx: &egui::Context, ui: &mut egui::Ui, view: &[usize]) {
    if app.servers.is_empty() {
        ui.add_space(32.0);
        ui.vertical_centered(|ui| {
            ui.label(egui::RichText::new("还没有服务器").heading());
            ui.add_space(4.0);
            ui.label(
                egui::RichText::new(
                    "点击上方按钮，启动器会向 Steam Web API 或 DayZ SA Launcher 社区 API\
                     请求全部 DayZ 服务器（含名称、人数与模组列表），再逐台测速。",
                )
                .small()
                .weak(),
            );
            ui.add_space(12.0);
            if ui.button("浏览服务器").clicked() && !app.browser_busy {
                app.refresh_servers(ctx);
            }
        });
        return;
    }

    let total_width = ui.available_width();
    let name_width = (total_width - fixed_width() - 12.0).max(140.0);

    // ---- header
    ui.horizontal(|ui| {
        let strong = |text: &str| egui::RichText::new(text).strong().small();
        ui.add_sized(
            [name_width, ROW_HEIGHT],
            egui::Label::new(strong("服务器名称")).truncate(),
        );
        ui.add_sized([COL_PLAYERS, ROW_HEIGHT], egui::Label::new(strong("玩家")));
        ui.add_sized([COL_PING, ROW_HEIGHT], egui::Label::new(strong("延迟")));
        ui.add_sized(
            [COL_MAP, ROW_HEIGHT],
            egui::Label::new(strong("地图")).truncate(),
        );
        ui.add_sized([COL_MODS, ROW_HEIGHT], egui::Label::new(strong("模组")));
        ui.add_sized([COL_VIEW, ROW_HEIGHT], egui::Label::new(strong("视角")));
        ui.add_sized([COL_BE, ROW_HEIGHT], egui::Label::new(strong("BE")));
        ui.add_sized([COL_PW, ROW_HEIGHT], egui::Label::new(strong("密码")));
    });
    ui.separator();

    let mut clicked: Option<ServerAddr> = None;
    egui::ScrollArea::vertical()
        .id_source("server_rows")
        .auto_shrink([false, false])
        .show_rows(ui, ROW_HEIGHT, view.len(), |ui, range| {
            for row in range {
                let index = view[row];
                let server = &app.servers[index];
                let selected = app.selected.as_ref() == Some(&server.addr);
                ui.horizontal(|ui| {
                    let label = egui::RichText::new(util::truncate_chars(&server.name, 56));
                    if ui
                        .add_sized(
                            [name_width, ROW_HEIGHT],
                            egui::SelectableLabel::new(selected, label),
                        )
                        .on_hover_text(server.addr.to_string())
                        .clicked()
                    {
                        clicked = Some(server.addr.clone());
                    }
                    ui.add_sized(
                        [COL_PLAYERS, ROW_HEIGHT],
                        egui::Label::new(server.slots_label()),
                    );
                    let ping = server.ping_ms;
                    let ping_color = if ping == 0 {
                        egui::Color32::GRAY
                    } else if ping < 80 {
                        egui::Color32::from_rgb(130, 200, 140)
                    } else if ping < 160 {
                        egui::Color32::from_rgb(220, 200, 120)
                    } else {
                        egui::Color32::from_rgb(220, 130, 110)
                    };
                    ui.add_sized(
                        [COL_PING, ROW_HEIGHT],
                        egui::Label::new(
                            egui::RichText::new(if ping == 0 {
                                "—".to_string()
                            } else {
                                format!("{ping} ms")
                            })
                            .color(ping_color),
                        ),
                    );
                    ui.add_sized(
                        [COL_MAP, ROW_HEIGHT],
                        egui::Label::new(util::truncate_chars(&server.map, 16)).truncate(),
                    );
                    ui.add_sized(
                        [COL_MODS, ROW_HEIGHT],
                        egui::Label::new(if server.mod_count() == 0 {
                            "—".to_string()
                        } else {
                            server.mod_count().to_string()
                        }),
                    );
                    ui.add_sized(
                        [COL_VIEW, ROW_HEIGHT],
                        egui::Label::new(text::perspective_tag(server.perspective())),
                    );
                    ui.add_sized(
                        [COL_BE, ROW_HEIGHT],
                        egui::Label::new(if server.tags.battleye { "✔" } else { "—" }),
                    );
                    ui.add_sized(
                        [COL_PW, ROW_HEIGHT],
                        egui::Label::new(if server.password { "🔒" } else { "—" }),
                    );
                });
            }
        });

    if let Some(addr) = clicked {
        app.select_server(ctx, addr);
    }
}

/// One-line state summary for the required-mod section.
fn mod_summary(list: &dayz_core::modlist::ServerModList) -> String {
    if list.unknown {
        return "未公布".to_string();
    }
    if list.is_empty() {
        return "无需模组".to_string();
    }
    let installed = list
        .mods
        .iter()
        .filter(|m| m.state == dayz_core::modlist::ModState::Installed)
        .count();
    let missing = list
        .mods
        .iter()
        .filter(|m| m.state == dayz_core::modlist::ModState::Missing)
        .count();
    let disabled = list.mods.len() - installed - missing;
    let mut text = format!(
        "共 {} · 已装 {} · 缺失 {}",
        list.mods.len(),
        installed,
        missing
    );
    if disabled > 0 {
        text.push_str(&format!(" · 停用 {disabled}"));
    }
    let outdated = list.outdated_count();
    if outdated > 0 {
        text.push_str(&format!(" · 可更新 {outdated}"));
    }
    if list.total_size() > 0 {
        text.push_str(&format!(" · {}", util::format_bytes(list.total_size())));
    }
    text
}

fn details(app: &mut DayzApp, ctx: &egui::Context, ui: &mut egui::Ui, view: &[usize]) {
    let Some(addr) = app.selected.clone() else {
        ui.add_space(8.0);
        ui.label(
            egui::RichText::new("选择一个服务器")
                .heading()
                .color(egui::Color32::GRAY),
        );
        ui.add_space(2.0);
        ui.label(
            egui::RichText::new(
                "这里会显示地图、在线人数、BattlEye 状态、存档类型、版本号以及完整的模组列表。",
            )
            .small()
            .weak(),
        );
        ui.add_space(12.0);
        ui.separator();
        ui.label(egui::RichText::new("按地址直连").strong());
        ui.add_space(2.0);
        ui.label(
            egui::RichText::new("已知服务器地址时，可以直接进入，无需等待列表加载。")
                .small()
                .weak(),
        );
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut app.connect_addr)
                    .hint_text("203.0.113.10:2302")
                    .desired_width(170.0),
            );
            if ui.button("连接").clicked() {
                app.connect_typed(ctx);
            }
        });
        return;
    };

    let info: Option<&ServerInfo> = app
        .details
        .as_ref()
        .filter(|d| d.addr == addr)
        .or_else(|| app.servers.iter().find(|s| s.addr == addr));
    let Some(info) = info.cloned() else {
        ui.label("该服务器已不在列表中。");
        return;
    };

    ui.horizontal(|ui| {
        ui.heading(util::truncate_chars(&info.name, 30));
        if app.details_busy {
            ui.spinner();
        }
    });
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new(info.addr.to_string()).monospace().small());
        if ui.small_button("复制").clicked() {
            ctx.output_mut(|out| out.copied_text = info.addr.to_string());
        }
        if ui.small_button("刷新").clicked() {
            app.refresh_details(ctx);
        }
    });

    ui.add_space(6.0);
    let join_button = egui::Button::new(
        egui::RichText::new("加入服务器").size(16.0).strong(),
    )
    .min_size(egui::vec2(150.0, 34.0));
    if ui
        .add(join_button)
        .on_hover_text("先显示这台服务器的模组列表和本地安装状态，确认后再启动 DayZ")
        .clicked()
    {
        app.request_join(ctx, info.addr.clone(), String::new());
    }

    ui.add_space(6.0);
    egui::Grid::new("server_facts")
        .num_columns(2)
        .spacing([12.0, 4.0])
        .show(ui, |ui| {
            ui.label(egui::RichText::new("在线人数").weak().small());
            ui.label(info.slots_label());
            ui.end_row();

            ui.label(egui::RichText::new("延迟").weak().small());
            ui.label(if info.ping_ms == 0 {
                "未测速".to_string()
            } else {
                format!("{} ms", info.ping_ms)
            });
            ui.end_row();

            ui.label(egui::RichText::new("地图").weak().small());
            ui.label(if info.map.is_empty() {
                "未知".to_string()
            } else {
                info.map.clone()
            });
            ui.end_row();

            ui.label(egui::RichText::new("视角").weak().small());
            ui.label(text::perspective(info.perspective()));
            ui.end_row();

            ui.label(egui::RichText::new("BattlEye").weak().small());
            ui.label(if info.tags.battleye { "已启用" } else { "未启用" });
            ui.end_row();

            ui.label(egui::RichText::new("密码").weak().small());
            ui.label(if info.password { "需要密码" } else { "无" });
            ui.end_row();

            ui.label(egui::RichText::new("存档").weak().small());
            ui.label(if info.tags.private_hive {
                "私有存档"
            } else if info.tags.external {
                "社区存档"
            } else {
                "公共存档"
            });
            ui.end_row();

            if let Some(rules) = info.rules.as_ref() {
                ui.label(egui::RichText::new("服务器版本").weak().small());
                ui.label(if rules.required_version.is_empty() {
                    "未知".to_string()
                } else {
                    rules.required_version.clone()
                });
                ui.end_row();
                if !rules.island.is_empty() {
                    ui.label(egui::RichText::new("地图岛屿").weak().small());
                    ui.label(rules.island.clone());
                    ui.end_row();
                }
            }
            if let Some(time) = &info.tags.time {
                ui.label(egui::RichText::new("服务器时间").weak().small());
                ui.label(time.clone());
                ui.end_row();
            }

            if let Some(reported) = info.reported_app_id {
                ui.label(egui::RichText::new("上报的 App ID").weak().small());
                if info.reported_app_id_ok() == Some(true) {
                    ui.label(format!("{reported}（正常）"));
                } else if reported == 0 && info.reported_game_id.is_none() {
                    ui.label(
                        egui::RichText::new("未上报（A2S 为 0）")
                            .color(egui::Color32::from_rgb(235, 170, 90)),
                    );
                } else {
                    ui.label(
                        egui::RichText::new(format!("{reported}（异常）"))
                            .color(egui::Color32::from_rgb(235, 170, 90)),
                    );
                }
                ui.end_row();

                if info.reported_app_id_ok() == Some(false) {
                    ui.label("");
                    ui.label(
                        egui::RichText::new(
                            "这台服务器没有正确上报 DayZ 的 app id，经 Steam 的 \
                             steam://connect 链接或 Steam 服务器浏览器连接时，Steam 会报\
                             「服务器指定的 app id 无效」。请用上方「加入服务器」按钮，\
                             本启动器走 -connect= 参数直连，不经过该链接。",
                        )
                        .small()
                        .weak(),
                    );
                    ui.end_row();
                }
            }
        });

    if !info.keywords.is_empty() {
        ui.add_space(6.0);
        ui.label(egui::RichText::new("关键词").weak().small());
        ui.label(egui::RichText::new(&info.keywords).monospace().small());
        if info.tags.no_third {
            ui.label(
                egui::RichText::new(
                    "该服务器声明了 no3rd。DayZ 1.30 的已知问题（DZG-1327）会让部分主机上的\
                     这个标记反向显示，请以游戏内实际视角为准。",
                )
                .small()
                .weak(),
            );
        }
    }

    ui.add_space(10.0);
    let mod_list = app.server_mods(&addr);
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new("所需模组").strong());
        let color = if mod_list.is_ready() {
            egui::Color32::from_rgb(120, 200, 130)
        } else if mod_list.unknown {
            egui::Color32::from_rgb(200, 200, 200)
        } else {
            egui::Color32::from_rgb(235, 170, 90)
        };
        ui.label(
            egui::RichText::new(mod_summary(&mod_list))
                .small()
                .color(color),
        );
        if app.mod_meta_busy.is_some() {
            ui.spinner();
            ui.label(egui::RichText::new("正在读取工坊信息").small().weak());
        }
    });

    if mod_list.unknown {
        ui.label(
            egui::RichText::new(
                "社区 API 没有收录这台服务器的模组列表，它也没有响应 A2S_RULES。\
                 可按地址直连，或在「模组」页手动核对工坊 ID。",
            )
            .small()
            .weak(),
        );
    } else if mod_list.is_empty() {
        ui.label(
            egui::RichText::new("原版服务器，无需任何创意工坊模组。")
                .small()
                .weak(),
        );
    } else {
        let to_download = mod_list.to_download();
        ui.horizontal(|ui| {
            let busy = app.mod_download_busy.is_some();
            let label = if to_download.is_empty() {
                "模组齐全".to_string()
            } else {
                format!("下载/补齐 {} 个模组", to_download.len())
            };
            if ui
                .add_enabled(!busy && !to_download.is_empty(), egui::Button::new(label))
                .on_hover_text(
                    "通过 Valve 官方 SteamCMD 把模组下载到创意工坊缓存目录，\
                     等同于在 Steam 客户端里订阅后的结果。",
                )
                .clicked()
            {
                app.download_server_mods(ctx, to_download.clone());
            }
            let to_update = mod_list.to_update();
            if !to_update.is_empty() {
                let label = format!("更新 {} 个模组", to_update.len());
                if ui
                    .add_enabled(!busy, egui::Button::new(label))
                    .on_hover_text(
                        "本地已安装但版本较旧的模组，同样用 SteamCMD 重新拉取最新版本。",
                    )
                    .clicked()
                {
                    app.download_server_mods(ctx, to_update.clone());
                }
            }
            if busy {
                ui.spinner();
                ui.label(egui::RichText::new("SteamCMD 正在下载").small().weak());
            }
            if ui.small_button("刷新信息").clicked() {
                app.mod_meta_error = None;
                app.fetch_mod_meta(ctx);
            }
            if ui.small_button("创意工坊页").clicked() {
                if let Err(err) = launch::open_external(&workshop::workshop_url(
                    mod_list.mods.first().map(|m| m.id).unwrap_or(0),
                )) {
                    let _ = err;
                }
            }
        });

        egui::ScrollArea::vertical()
            .id_source("server_mods")
            .max_height(190.0)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for module in &mod_list.mods {
                    ui.horizontal(|ui| {
                        let (marker, color) = if module.needs_update() {
                            ("可更新", egui::Color32::from_rgb(235, 170, 90))
                        } else {
                            match module.state {
                                dayz_core::modlist::ModState::Installed => {
                                    ("已装", egui::Color32::from_rgb(120, 200, 130))
                                }
                                dayz_core::modlist::ModState::Disabled => {
                                    ("停用", egui::Color32::from_rgb(220, 180, 90))
                                }
                                dayz_core::modlist::ModState::Missing => {
                                    ("缺失", egui::Color32::from_rgb(220, 110, 100))
                                }
                            }
                        };
                        ui.label(egui::RichText::new(marker).small().color(color));
                        ui.label(
                            egui::RichText::new(util::truncate_chars(&module.name, 22)).small(),
                        )
                        .on_hover_text(format!("{}\n工坊 ID：{}", module.name, module.id));
                        if module.size > 0 {
                            ui.label(
                                egui::RichText::new(util::format_bytes(module.size))
                                    .small()
                                    .weak(),
                            );
                        }
                        if module.updated > 0 {
                            ui.label(
                                egui::RichText::new(util::format_relative(module.updated))
                                    .small()
                                    .weak(),
                            )
                            .on_hover_text(util::format_datetime(module.updated));
                        }
                        if ui.small_button("工坊").clicked() {
                            if let Err(err) = launch::open_external(&module.workshop_url()) {
                                let _ = err;
                            }
                        }
                    });
                }
            });

        let missing_names: Vec<String> = mod_list
            .mods
            .iter()
            .filter(|m| m.state != dayz_core::modlist::ModState::Installed)
            .map(|m| m.name.clone())
            .collect();
        if !missing_names.is_empty() {
            ui.label(
                egui::RichText::new(format!(
                    "启动器只读取工坊信息，订阅需要 Steam 账号；因此这里用官方 SteamCMD \
                     直接把模组下载到本机，效果与订阅一致。共 {} 个待处理：{}",
                    missing_names.len(),
                    util::truncate_chars(&missing_names.join("、"), 60)
                ))
                .small()
                .weak(),
            );
        }
    }

    if let Some(log) = &app.mod_download_log {
        ui.add_space(4.0);
        ui.label(
            egui::RichText::new(log)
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

    ui.add_space(6.0);
    ui.label(
        egui::RichText::new(format!(
            "当前筛选命中 {} 个，共已知 {} 个",
            view.len(),
            app.servers.len()
        ))
        .small()
        .weak(),
    );
}