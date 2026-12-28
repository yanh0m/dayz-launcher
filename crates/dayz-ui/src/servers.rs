//! Server browser tab: filters, the result table and the details panel.

use std::rc::Rc;

use dayz_core::modlist::ModState;
use dayz_core::server::SortKey;
use dayz_core::{launch, util, workshop};

use gpui_kit::base::v_virtual_list;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::input::Input;
use gpui_kit::prelude::*;
use gpui_kit::*;

use crate::app::DayzApp;
use crate::text;
use crate::view::{
    col, dim, hint, row, C_BORDER, C_ERR, C_FAINT, C_MUTED, C_OK, C_PANEL, C_PANEL2, C_SELECTED,
    C_TEXT, C_WARN,
};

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

const ROW_HEIGHT: f32 = 26.0;

const W_PLAYERS: f32 = 60.0;
const W_PING: f32 = 54.0;
const W_MAP: f32 = 98.0;
const W_MODS: f32 = 40.0;
const W_VIEW: f32 = 44.0;
const W_BE: f32 = 30.0;
const W_PW: f32 = 34.0;

pub fn tab(app: &mut DayzApp, cx: &mut Context<DayzApp>) -> AnyElement {
    let list: AnyElement = table(app, cx);
    let side: AnyElement = details(app, cx);

    col()
        .size_full()
        .min_h_0()
        .child(toolbar(app, cx))
        .child(
            div()
                .flex()
                .flex_row()
                .flex_1()
                .min_h_0()
                .w_full()
                .gap_3()
                .px_4()
                .pt_2()
                .pb_3()
                .child(div().flex_1().min_w_0().h_full().child(list))
                .child(
                    div()
                        .w(px(380.))
                        .h_full()
                        .bg(rgb(C_PANEL))
                        .border_1()
                        .border_color(rgb(C_BORDER))
                        .rounded_lg()
                        .child(side),
                ),
        )
        .into_any_element()
}

// ------------------------------------------------------------------ toolbar

fn pill(id: (&'static str, usize), label: &'static str, active: bool) -> Button {
    let button = Button::new(id).label(label).compact();
    if active {
        button.primary()
    } else {
        button.ghost()
    }
}

fn toolbar(app: &mut DayzApp, cx: &mut Context<DayzApp>) -> Div {
    // ---- row 1: search, map, sort, refresh
    let search = app.inputs.search.clone();
    let mut first = row()
        .gap_2()
        .w_full()
        .px_4()
        .pt_3()
        .child(dim("搜索"))
        .child(div().w(px(200.)).child(Input::new(&search)))
        .child(div().w(px(8.)));

    let mut maps = row().gap_1();
    for (index, (label, value)) in MAPS.iter().enumerate() {
        let value = (*value).to_string();
        maps = maps.child(pill(("map", index), label, app.filter.map == value).on_click(
            cx.listener(move |this, _: &ClickEvent, _w, cx| {
                this.filter.map = value.clone();
                this.rebuild_view();
                cx.notify();
            }),
        ));
    }
    let mut sorts = row().gap_1();
    for (index, key) in SORT_KEYS.iter().enumerate() {
        let key = *key;
        sorts = sorts.child(pill(("sort", index), text::sort(key), app.sort == key).on_click(
            cx.listener(move |this, _: &ClickEvent, _w, cx| {
                this.sort = key;
                this.rebuild_view();
                cx.notify();
            }),
        ));
    }
    let sort_desc = app.sort_desc;
    let desc_box = Checkbox::new("sort-desc")
        .label("降序")
        .checked(sort_desc)
        .on_click(cx.listener(|this, value: &bool, _w, cx| {
            this.sort_desc = *value;
            this.rebuild_view();
            cx.notify();
        }));

    first = first.child(maps).child(sorts).child(desc_box);

    if app.browser_busy {
        let progress = if app.browser_total > 0 {
            format!("{} / {} 已测速", app.browser_done, app.browser_total)
        } else {
            "正在请求服务器列表…".to_string()
        };
        first = first.child(div().text_xs().text_color(rgb(C_WARN)).child(progress));
    } else {
        let label = if app.servers.is_empty() {
            "获取服务器列表"
        } else {
            "刷新列表"
        };
        first = first.child(Button::new("refresh").label(label).primary().on_click(
            cx.listener(|this, _: &ClickEvent, _w, cx| {
                this.refresh_servers();
                cx.notify();
            }),
        ));
    }
    first = first
        .child(div().flex_1())
        .child(dim(format!("已加载 {} 个", app.servers.len())));

    // ---- row 2: filters, wrapped so they stay readable on narrow windows
    let mut second = row().gap_2().flex_wrap().px_4().pt_2();
    second = second.child(dim("筛选"));
    second = second.child(filter_box(
        cx,
        "f-full",
        "隐藏满员",
        app.filter.hide_full,
        |filter, value| filter.hide_full = value,
    ));
    second = second.child(filter_box(
        cx,
        "f-empty",
        "隐藏空服",
        app.filter.hide_empty,
        |filter, value| filter.hide_empty = value,
    ));
    second = second.child(filter_box(
        cx,
        "f-pw",
        "无需密码",
        app.filter.hide_password,
        |filter, value| filter.hide_password = value,
    ));
    second = second.child(filter_box(
        cx,
        "f-1pp",
        "仅第一人称",
        app.filter.first_person_only,
        |filter, value| filter.first_person_only = value,
    ));
    second = second.child(filter_box(
        cx,
        "f-mods",
        "有模组",
        app.filter.modded_only,
        |filter, value| filter.modded_only = value,
    ));
    second = second.child(filter_box(
        cx,
        "f-vanilla",
        "仅原版",
        app.filter.hide_modded,
        |filter, value| filter.hide_modded = value,
    ));
    second = second.child(filter_box(
        cx,
        "f-be",
        "BattlEye",
        app.filter.battleye_only,
        |filter, value| filter.battleye_only = value,
    ));
    second = second.child(filter_box(
        cx,
        "f-official",
        "官方服",
        app.filter.official_only,
        |filter, value| filter.official_only = value,
    ));
    second = second.child(filter_box(
        cx,
        "f-community",
        "社区服",
        app.filter.community_only,
        |filter, value| filter.community_only = value,
    ));
    second = second.child(
        Button::new("f-reset")
            .label("重置筛选")
            .compact()
            .ghost()
            .on_click(cx.listener(|this, _: &ClickEvent, _w, cx| {
                let search = std::mem::take(&mut this.filter.search);
                this.filter = Default::default();
                this.filter.search = search;
                this.rebuild_view();
                cx.notify();
            })),
    );

    col()
        .flex_none()
        .w_full()
        .gap_1()
        .pb_2()
        .border_b_1()
        .border_color(rgb(C_BORDER))
        .child(first)
        .child(second)
}

fn filter_box(
    cx: &mut Context<DayzApp>,
    id: &'static str,
    label: &'static str,
    checked: bool,
    apply: fn(&mut dayz_core::server::ServerFilter, bool),
) -> Checkbox {
    Checkbox::new(id)
        .label(label)
        .checked(checked)
        .on_click(cx.listener(move |this, value: &bool, _w, cx| {
            apply(&mut this.filter, *value);
            this.rebuild_view();
            cx.notify();
        }))
}

// -------------------------------------------------------------------- table

fn header() -> Div {
    row()
        .h(px(ROW_HEIGHT))
        .px_2()
        .gap_2()
        .w_full()
        .text_xs()
        .text_color(rgb(C_MUTED))
        .font_weight(FontWeight::SEMIBOLD)
        .child(div().flex_1().min_w_0().child("服务器名称"))
        .child(div().w(px(W_PLAYERS)).child("玩家"))
        .child(div().w(px(W_PING)).child("延迟"))
        .child(div().w(px(W_MAP)).child("地图"))
        .child(div().w(px(W_MODS)).child("模组"))
        .child(div().w(px(W_VIEW)).child("视角"))
        .child(div().w(px(W_BE)).child("BE"))
        .child(div().w(px(W_PW)).child("密码"))
}

fn table(app: &mut DayzApp, cx: &mut Context<DayzApp>) -> AnyElement {
    if app.servers.is_empty() {
        return col()
            .size_full()
            .items_center()
            .justify_center()
            .gap_2()
            .child(div().text_lg().child("还没有服务器"))
            .child(div().max_w(px(460.)).child(hint(
                "点击上方按钮，启动器会向 Steam Web API 或 DayZ SA Launcher 社区 API 请求全部 DayZ 服务器（含名称、人数与模组列表），再逐台测速。",
            )))
            .child(
                Button::new("browse-empty")
                    .label("浏览服务器")
                    .primary()
                    .on_click(cx.listener(|this, _: &ClickEvent, _w, cx| {
                        this.refresh_servers();
                        cx.notify();
                    })),
            )
            .into_any_element();
    }

    let item_sizes: Rc<Vec<Size<Pixels>>> =
        Rc::new(vec![size(px(0.), px(ROW_HEIGHT + 2.)); app.view.len()]);
    let list = v_virtual_list(
        cx.entity(),
        "server-rows",
        item_sizes,
        |this, range, _window, cx| {
            let mut rows: Vec<AnyElement> = Vec::with_capacity(range.len());
            for order in range {
                let Some(&index) = this.view.get(order) else {
                    continue;
                };
                let Some(server) = this.servers.get(index) else {
                    continue;
                };
                let addr = server.addr.clone();
                let selected = this.selected.as_ref() == Some(&addr);
                let name = util::truncate_chars(&server.name, 56);
                let slots = server.slots_label();
                let ping = server.ping_ms;
                let ping_text = if ping == 0 {
                    "—".to_string()
                } else {
                    format!("{ping} ms")
                };
                let ping_color = if ping == 0 {
                    C_FAINT
                } else if ping < 80 {
                    C_OK
                } else if ping < 160 {
                    C_WARN
                } else {
                    C_ERR
                };
                let map = util::truncate_chars(&server.map, 18);
                let mods = if server.mod_count() == 0 {
                    "—".to_string()
                } else {
                    server.mod_count().to_string()
                };
                let view_tag = text::perspective_tag(server.perspective());
                let be = if server.tags.battleye { "✔" } else { "—" };
                let pw = if server.password { "🔒" } else { "—" };

                let mut element = row()
                    .h(px(ROW_HEIGHT))
                    .px_2()
                    .gap_2()
                    .w_full()
                    .rounded_sm()
                    .id(SharedString::from(format!("srv-{addr}")))
                    .hover(|style| style.bg(rgb(C_PANEL2)))
                    .on_click(cx.listener(move |this, _: &ClickEvent, _w, cx| {
                        this.select_server(addr.clone());
                        cx.notify();
                    }));
                if selected {
                    element = element.bg(rgb(C_SELECTED));
                }

                rows.push(
                    element
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .text_sm()
                                .child(name),
                        )
                        .child(
                            div()
                                .w(px(W_PLAYERS))
                                .text_xs()
                                .text_color(rgb(C_MUTED))
                                .child(slots),
                        )
                        .child(
                            div()
                                .w(px(W_PING))
                                .text_xs()
                                .text_color(rgb(ping_color))
                                .child(ping_text),
                        )
                        .child(
                            div()
                                .w(px(W_MAP))
                                .truncate()
                                .text_xs()
                                .text_color(rgb(C_MUTED))
                                .child(map),
                        )
                        .child(div().w(px(W_MODS)).text_xs().child(mods))
                        .child(
                            div()
                                .w(px(W_VIEW))
                                .text_xs()
                                .text_color(rgb(C_MUTED))
                                .child(view_tag),
                        )
                        .child(div().w(px(W_BE)).text_xs().child(be))
                        .child(div().w(px(W_PW)).text_xs().child(pw))
                        .into_any_element(),
                );
            }
            rows
        },
    );

    col()
        .size_full()
        .gap_1()
        .child(header())
        .child(div().h(px(1.)).w_full().bg(rgb(C_BORDER)))
        .child(div().flex_1().min_h_0().w_full().child(list))
        .into_any_element()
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
        .filter(|m| m.state == ModState::Installed)
        .count();
    let missing = list
        .mods
        .iter()
        .filter(|m| m.state == ModState::Missing)
        .count();
    let disabled = list.mods.len() - installed - missing;
    let mut text = format!("共 {} · 已装 {} · 缺失 {}", list.mods.len(), installed, missing);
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

// ------------------------------------------------------------------ details

fn fact(label: &'static str, value: String) -> Div {
    row()
        .items_start()
        .gap_2()
        .w_full()
        .child(
            div()
                .w(px(84.))
                .flex_none()
                .text_xs()
                .text_color(rgb(C_FAINT))
                .child(label),
        )
        .child(div().flex_1().min_w_0().text_xs().child(value))
}

fn details(app: &mut DayzApp, cx: &mut Context<DayzApp>) -> AnyElement {
    let Some(addr) = app.selected.clone() else {
        let connect = app.inputs.connect_addr.clone();
        return col()
            .id("details-empty")
            .size_full()
            .overflow_y_scroll()
            .gap_2()
            .p_3()
            .child(div().text_lg().text_color(rgb(C_MUTED)).child("选择一个服务器"))
            .child(hint(
                "这里会显示地图、在线人数、BattlEye 状态、存档类型、版本号以及完整的模组列表。",
            ))
            .child(div().h(px(1.)).w_full().bg(rgb(C_BORDER)).mt_2())
            .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).child("按地址直连"))
            .child(hint("已知服务器地址时，可以直接进入，无需等待列表加载。"))
            .child(
                row().gap_2().w_full()
                    .child(div().flex_1().child(Input::new(&connect)))
                    .child(Button::new("connect-empty").label("连接").on_click(
                        cx.listener(|this, _: &ClickEvent, _w, cx| {
                            this.connect_typed();
                            cx.notify();
                        }),
                    )),
            )
            .into_any_element();
    };

    let info = app
        .details
        .as_ref()
        .filter(|d| d.addr == addr)
        .or_else(|| app.servers.iter().find(|s| s.addr == addr))
        .cloned();
    let Some(info) = info else {
        return col()
            .size_full()
            .p_3()
            .child(dim("该服务器已不在列表中。"))
            .into_any_element();
    };

    let mut body = col().gap_2().w_full().child(
        row()
            .justify_between()
            .gap_2()
            .w_full()
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_lg()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(util::truncate_chars(&info.name, 30)),
            )
            .child(if app.details_busy {
                dim("读取中…")
            } else {
                div()
            }),
    );

    let addr_text = info.addr.to_string();
    body = body.child(
        row().gap_2().w_full()
            .child(dim(addr_text.clone()))
            .child(Button::new("copy-addr").label("复制").compact().ghost().on_click(
                move |_: &ClickEvent, _: &mut Window, cx: &mut App| {
                    cx.write_to_clipboard(ClipboardItem::new_string(addr_text.clone()));
                },
            ))
            .child(Button::new("refresh-details").label("刷新").compact().ghost().on_click(
                cx.listener(|this, _: &ClickEvent, _w, cx| {
                    this.refresh_details();
                    cx.notify();
                }),
            )),
    );

    let join_addr = info.addr.clone();
    body = body.child(
        Button::new("details-join")
            .label("加入服务器")
            .primary()
            .on_click(cx.listener(move |this, _: &ClickEvent, _w, cx| {
                this.request_join(join_addr.clone(), String::new());
                cx.notify();
            })),
    );

    // ---- facts
    let mut facts = col().gap_1().w_full();
    facts = facts.child(fact("在线人数", info.slots_label()));
    facts = facts.child(fact(
        "延迟",
        if info.ping_ms == 0 {
            "未测速".to_string()
        } else {
            format!("{} ms", info.ping_ms)
        },
    ));
    facts = facts.child(fact(
        "地图",
        if info.map.is_empty() {
            "未知".to_string()
        } else {
            info.map.clone()
        },
    ));
    facts = facts.child(fact("视角", text::perspective(info.perspective()).to_string()));
    facts = facts.child(fact(
        "BattlEye",
        if info.tags.battleye { "已启用" } else { "未启用" }.to_string(),
    ));
    facts = facts.child(fact(
        "密码",
        if info.password { "需要密码" } else { "无" }.to_string(),
    ));
    facts = facts.child(fact(
        "存档",
        if info.tags.private_hive {
            "私有存档".to_string()
        } else if info.tags.external {
            "社区存档".to_string()
        } else {
            "公共存档".to_string()
        },
    ));
    if let Some(rules) = info.rules.as_ref() {
        facts = facts.child(fact(
            "服务器版本",
            if rules.required_version.is_empty() {
                "未知".to_string()
            } else {
                rules.required_version.clone()
            },
        ));
        if !rules.island.is_empty() {
            facts = facts.child(fact("地图岛屿", rules.island.clone()));
        }
    }
    if let Some(time) = info.tags.time.clone() {
        facts = facts.child(fact("服务器时间", time));
    }
    if let Some(reported) = info.reported_app_id {
        let (text, color) = if info.reported_app_id_ok() == Some(true) {
            (format!("{reported}（正常）"), C_TEXT)
        } else if reported == 0 && info.reported_game_id.is_none() {
            ("未上报（A2S 为 0）".to_string(), C_WARN)
        } else {
            (format!("{reported}（异常）"), C_WARN)
        };
        facts = facts.child(
            row()
                .items_start()
                .gap_2()
                .w_full()
                .child(
                    div()
                        .w(px(84.))
                        .flex_none()
                        .text_xs()
                        .text_color(rgb(C_FAINT))
                        .child("上报的 App ID"),
                )
                .child(div().flex_1().min_w_0().text_xs().text_color(rgb(color)).child(text)),
        );
        if info.reported_app_id_ok() == Some(false) {
            facts = facts.child(hint(
                "这台服务器没有正确上报 DayZ 的 app id，经 Steam 的 steam://connect 链接或 Steam 服务器浏览器连接时，Steam 会报「服务器指定的 app id 无效」。请用上方「加入服务器」按钮，本启动器走 -connect= 参数直连，不经过该链接。",
            ));
        }
    }
    body = body.child(facts);

    if !info.keywords.is_empty() {
        body = body.child(
            col().gap_1().w_full().mt_2()
                .child(div().text_xs().text_color(rgb(C_FAINT)).child("关键词"))
                .child(div().text_xs().text_color(rgb(C_MUTED)).child(info.keywords.clone())),
        );
        if info.tags.no_third {
            body = body.child(hint(
                "该服务器声明了 no3rd。DayZ 1.30 的已知问题（DZG-1327）会让部分主机上的这个标记反向显示，请以游戏内实际视角为准。",
            ));
        }
    }

    // ---- required mods
    let mod_list = app.server_mods(&addr);
    let summary_color = if mod_list.is_ready() {
        C_OK
    } else if mod_list.unknown {
        C_MUTED
    } else {
        C_WARN
    };
    body = body.child(
        row()
            .gap_2()
            .w_full()
            .mt_3()
            .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).child("所需模组"))
            .child(
                div()
                    .text_xs()
                    .text_color(rgb(summary_color))
                    .child(mod_summary(&mod_list)),
            )
            .child(if app.mod_meta_busy.is_some() {
                dim("正在读取工坊信息")
            } else {
                div()
            }),
    );

    if mod_list.unknown {
        body = body.child(hint(
            "社区 API 没有收录这台服务器的模组列表，它也没有响应 A2S_RULES。可按地址直连，或在「模组」页手动核对工坊 ID。",
        ));
    } else if mod_list.is_empty() {
        body = body.child(hint("原版服务器，无需任何创意工坊模组。"));
    } else {
        let to_download = mod_list.to_download();
        let to_update = mod_list.to_update();
        let busy = app.mod_download_busy.is_some();
        let dl_label = if to_download.is_empty() {
            "模组齐全".to_string()
        } else {
            format!("下载/补齐 {} 个模组", to_download.len())
        };
        let dl_ids = to_download.clone();
        let up_ids = to_update.clone();

        let mut actions = row().gap_2().flex_wrap().w_full().child(
            Button::new("dl-mods")
                .label(dl_label)
                .compact()
                .on_click(cx.listener(move |this, _: &ClickEvent, _w, cx| {
                    let ids = dl_ids.clone();
                    if ids.is_empty() || this.mod_download_busy.is_some() {
                        return;
                    }
                    this.download_server_mods(ids);
                    cx.notify();
                })),
        );
        if !to_update.is_empty() {
            actions = actions.child(
                Button::new("up-mods")
                    .label(format!("更新 {} 个模组", to_update.len()))
                    .compact()
                    .on_click(cx.listener(move |this, _: &ClickEvent, _w, cx| {
                        let ids = up_ids.clone();
                        if ids.is_empty() || this.mod_download_busy.is_some() {
                            return;
                        }
                        this.download_server_mods(ids);
                        cx.notify();
                    })),
            );
        }
        if busy {
            let progress = app
                .mod_download_progress
                .map(|(ready, total)| {
                    format!("Steam 正在下载模组…（已就绪 {ready} / {total}）")
                })
                .unwrap_or_else(|| "Steam 正在下载模组…".to_string());
            actions = actions.child(dim(progress));
        }
        let workshop_addr = info.addr.clone();
        actions = actions
            .child(
                Button::new("meta-refresh")
                    .label("刷新信息")
                    .compact()
                    .ghost()
                    .on_click(cx.listener(|this, _: &ClickEvent, _w, cx| {
                        this.mod_meta_error = None;
                        this.fetch_mod_meta();
                        cx.notify();
                    })),
            )
            .child(
                Button::new("meta-workshop")
                    .label("创意工坊页")
                    .compact()
                    .ghost()
                    .on_click(cx.listener(move |this, _: &ClickEvent, _w, cx| {
                        let id = this
                            .server_mods(&workshop_addr)
                            .mods
                            .first()
                            .map(|m| m.id)
                            .unwrap_or(0);
                        let _ = launch::open_external(&workshop::workshop_url(id));
                        cx.notify();
                    })),
            );
        body = body.child(actions);

        let mut rows = col().id("detail-mods").max_h(px(190.)).overflow_y_scroll().gap_1().w_full();
        for module in &mod_list.mods {
            let (marker, color) = if module.needs_update() {
                ("可更新", C_WARN)
            } else {
                match module.state {
                    ModState::Installed => ("已装", C_OK),
                    ModState::Disabled => ("停用", C_WARN),
                    ModState::Missing => ("缺失", C_ERR),
                }
            };
            let mut line = row().gap_2().w_full().child(
                div()
                    .w(px(42.))
                    .flex_none()
                    .text_xs()
                    .text_color(rgb(color))
                    .child(marker),
            );
            line = line.child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_xs()
                    .child(util::truncate_chars(&module.name, 26)),
            );
            if module.size > 0 {
                line = line.child(
                    div()
                        .text_xs()
                        .text_color(rgb(C_FAINT))
                        .child(util::format_bytes(module.size)),
                );
            }
            if module.updated > 0 {
                line = line.child(
                    div()
                        .text_xs()
                        .text_color(rgb(C_FAINT))
                        .child(util::format_relative(module.updated)),
                );
            }
            let url = module.workshop_url();
            line = line.child(
                Button::new(SharedString::from(format!("detail-ws-{}", module.id)))
                    .label("工坊")
                    .compact()
                    .ghost()
                    .on_click(move |_: &ClickEvent, _: &mut Window, _cx: &mut App| {
                        let _ = launch::open_external(&url.clone());
                    }),
            );
            rows = rows.child(line);
        }
        body = body.child(rows);

        let missing_names: Vec<String> = mod_list
            .mods
            .iter()
            .filter(|m| m.state != ModState::Installed)
            .map(|m| m.name.clone())
            .collect();
        if !missing_names.is_empty() {
            body = body.child(hint(format!(
                "缺失或可更新的模组会交给本机 Steam 客户端订阅并下载，效果与在 Steam 里点「订阅」一致（需要已启动并登录 Steam）。共 {} 个待处理：{}",
                missing_names.len(),
                util::truncate_chars(&missing_names.join("、"), 60)
            )));
        }
    }

    if let Some(log) = app.mod_download_log.clone() {
        body = body.child(
            div()
                .text_xs()
                .text_color(rgb(0xd2c896))
                .child(log),
        );
    }
    if let Some(err) = app.mod_meta_error.clone() {
        body = body.child(
            div()
                .text_xs()
                .text_color(rgb(0xe6a078))
                .child(format!("工坊信息读取失败：{err}")),
        );
    }

    body = body.child(dim(format!(
        "当前筛选命中 {} 个，共已知 {} 个",
        app.view.len(),
        app.servers.len()
    )));

    col()
        .id("details-scroll")
        .size_full()
        .overflow_y_scroll()
        .p_3()
        .child(body)
        .into_any_element()
}
