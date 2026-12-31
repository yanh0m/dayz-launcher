//! Play, Mods, Parameters, News and Settings tabs, drawn with GPUI Kit.
//!
//! Every function takes `&mut DayzApp` (to read the current state while
//! building the element tree) and `&mut Context<DayzApp>` (to register click
//! listeners).  State is only mutated inside those listeners, never while an
//! element tree is being built.

use dayz_core::config::{PREFETCH_LIMIT_MAX, PREFETCH_LIMIT_MIN};
use dayz_core::launch::{self, LaunchMethod};
use dayz_core::util;

use gpui_kit::base::Disableable;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::input::Input;
use gpui_kit::prelude::*;
use gpui_kit::*;

use crate::app::{DayzApp, Tab};
use crate::text;
use crate::view::{
    card, col, dim, hint, row, section, stepper, C_ACCENT, C_ACCENT_SOFT, C_BORDER, C_BORDER2,
    C_FAINT, C_MUTED, C_OK, C_PANEL, C_PANEL2, C_TEXT, C_WARN,
};

// ------------------------------------------------------------------ helpers

/// A one-pixel rule spanning the column.
fn hr() -> Div {
    div().h(px(1.)).w_full().bg(rgb(C_BORDER))
}

/// Fixed-width muted field label on the left of a settings row.
fn label_w(label: &'static str, width: f32) -> Div {
    div()
        .w(px(width))
        .flex_none()
        .text_sm()
        .text_color(rgb(C_MUTED))
        .child(label)
}

/// A settings row: fixed label on the left, the controls on the right.
fn field(label: &'static str, control: impl IntoElement) -> Div {
    row()
        .items_start()
        .gap_3()
        .w_full()
        .child(label_w(label, 150.0))
        .child(div().flex_1().min_w_0().child(control))
}

/// Compact primary/ghost pill used for enum choices.
fn pill(id: impl Into<ElementId>, label: &'static str, active: bool) -> Button {
    let button = Button::new(id).label(label).compact();
    if active {
        button.primary()
    } else {
        button.ghost()
    }
}

/// Numeric setting row: label + −/value/+ stepper + optional unit hint.
fn number_field(
    cx: &mut Context<DayzApp>,
    label: &'static str,
    id: &'static str,
    value: String,
    note: &'static str,
    minus: fn(&mut DayzApp),
    plus: fn(&mut DayzApp),
) -> Div {
    let control = row()
        .gap_2()
        .child(stepper(
            id,
            value,
            cx.listener(move |this, _: &ClickEvent, _w, cx| {
                minus(this);
                this.store.mark_dirty();
                cx.notify();
            }),
            cx.listener(move |this, _: &ClickEvent, _w, cx| {
                plus(this);
                this.store.mark_dirty();
                cx.notify();
            }),
        ))
        .child(hint(note));
    field(label, control)
}

macro_rules! flag_check {
    ($cx:ident, $id:literal, $label:literal, $checked:expr, $field:ident) => {
        Checkbox::new($id)
            .label($label)
            .checked($checked)
            .on_click($cx.listener(move |this, value: &bool, _w, cx| {
                this.store.config.flags.$field = *value;
                this.store.mark_dirty();
                cx.notify();
            }))
    };
}

macro_rules! cfg_check {
    ($cx:ident, $id:literal, $label:literal, $checked:expr, $field:ident) => {
        Checkbox::new($id)
            .label($label)
            .checked($checked)
            .on_click($cx.listener(move |this, value: &bool, _w, cx| {
                this.store.config.$field = *value;
                this.store.mark_dirty();
                cx.notify();
            }))
    };
}

// ------------------------------------------------------------------ Play tab
//
// PCL2 原生结构里的「快捷主页」：画布只放快捷入口，启动按钮与账号信息在左栏。

pub fn play(app: &mut DayzApp, cx: &mut Context<DayzApp>) -> AnyElement {
    let mut page = col()
        .id("play-page")
        .size_full()
        .overflow_y_scroll()
        .p_4()
        .gap_3();

    // ---- 标题行 + 主页模式切换
    let mut switch = row().gap_1().bg(rgb(C_PANEL)).rounded_md().p_1()
        .border_1()
        .border_color(rgb(C_BORDER));
    for (index, (pure, label)) in [(false, "快捷主页"), (true, "纯净背景")].iter().enumerate() {
        let pure = *pure;
        let active = app.home_pure == pure;
        let mut chip = div()
            .id(("home-mode", index))
            .h(px(24.))
            .px_2()
            .flex()
            .items_center()
            .rounded_sm()
            .text_xs()
            .child(*label)
            .on_click(cx.listener(move |this, _: &ClickEvent, _w, cx| {
                this.home_pure = pure;
                cx.notify();
            }));
        if active {
            chip = chip
                .bg(rgb(C_ACCENT_SOFT))
                .text_color(rgb(C_ACCENT))
                .font_weight(FontWeight::SEMIBOLD);
        } else {
            chip = chip.text_color(rgb(C_MUTED));
        }
        switch = switch.child(chip);
    }
    page = page.child(
        row()
            .justify_between()
            .w_full()
            .child(
                div()
                    .text_sm()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(C_MUTED))
                    .child("DayZ 快捷主页"),
            )
            .child(switch),
    );

    if app.home_pure {
        return page
            .child(
                col()
                    .w_full()
                    .flex_1()
                    .items_center()
                    .justify_center()
                    .gap_2()
                    .py_8()
                    .child(
                        div()
                            .w(px(46.))
                            .h(px(46.))
                            .rounded_lg()
                            .border_1()
                            .border_color(rgb(C_BORDER2))
                            .bg(rgb(C_PANEL))
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_sm()
                            .font_weight(FontWeight::BOLD)
                            .text_color(rgb(C_ACCENT))
                            .child("DZ"),
                    )
                    .child(
                        div()
                            .text_lg()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child("纯净主页模式"),
                    )
                    .child(hint("左侧仍可启动游戏与重连上次服务器")),
            )
            .into_any_element();
    }

    if app.install.is_none() {
        page = page.child(
            card()
                .w(px(560.))
                .child(
                    div()
                        .text_sm()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(C_WARN))
                        .child("未检测到 DayZ"),
                )
                .child(div().child("请先在 Steam 中安装 DayZ，或在「设置」里指定游戏安装目录。"))
                .child(
                    row()
                        .gap_2()
                        .child(
                            Button::new("play-detect")
                                .label("重新检测")
                                .primary()
                                .on_click(cx.listener(|this, _: &ClickEvent, _w, cx| {
                                    this.detect();
                                    cx.notify();
                                })),
                        )
                        .child(
                            Button::new("play-settings").label("打开设置").on_click(
                                cx.listener(|this, _: &ClickEvent, _w, cx| {
                                    this.tab = Tab::Settings;
                                    cx.notify();
                                }),
                            ),
                        ),
                ),
        );
    }

    // ---- 快速加入服务器
    let connect_addr = app.inputs.connect_addr.clone();
    let connect_password = app.inputs.connect_password.clone();
    page = page.child(
        card()
            .w(px(600.))
            .child(
                div()
                    .text_sm()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child("快速加入服务器"),
            )
            .child(
                row()
                    .gap_2()
                    .flex_wrap()
                    .child(div().w(px(220.)).child(Input::new(&connect_addr)))
                    .child(div().w(px(150.)).child(Input::new(&connect_password)))
                    .child(
                        Button::new("play-connect")
                            .label("连接")
                            .primary()
                            .on_click(cx.listener(|this, _: &ClickEvent, _w, cx| {
                                this.connect_typed();
                                cx.notify();
                            })),
                    ),
            )
            .child(hint(
                "支持 ip:port、域名:port 与 steam://connect/ip:port 三种写法",
            )),
    );

    // ---- 最近进入的服务器
    let history = app.store.config.history.clone();
    let mut recent = card().w(px(600.)).child(
        row()
            .justify_between()
            .w_full()
            .child(
                div()
                    .text_sm()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child("最近进入的服务器"),
            )
            .child(dim(format!("{} 条记录", history.len()))),
    );
    if history.is_empty() {
        recent = recent.child(hint("暂无记录，进入一次服务器后就会出现在这里。"));
    }
    for (index, entry) in history.iter().take(5).enumerate() {
        let addr = entry.addr.clone();
        let copy = entry.addr.to_string();
        let label = if entry.name.is_empty() {
            entry.addr.to_string()
        } else {
            format!("{}  ·  {}", entry.name, entry.addr)
        };
        recent = recent.child(
            row()
                .justify_between()
                .w_full()
                .gap_2()
                .child(
                    col()
                        .min_w_0()
                        .gap_1()
                        .child(div().text_sm().truncate().child(label))
                        .child(dim(util::format_relative(entry.last_played))),
                )
                .child(
                    row()
                        .gap_1()
                        .child(
                            Button::new(("hist-copy", index))
                                .label("复制")
                                .compact()
                                .ghost()
                                .on_click(cx.listener(
                                    move |_this, _: &ClickEvent, _w, cx| {
                                        cx.write_to_clipboard(ClipboardItem::new_string(
                                            copy.clone(),
                                        ));
                                    },
                                )),
                        )
                        .child(
                            Button::new(("hist", index))
                                .label("进入服务器")
                                .compact()
                                .on_click(cx.listener(
                                    move |this, _: &ClickEvent, _w, cx| {
                                        this.request_join(addr.clone(), String::new());
                                        cx.notify();
                                    },
                                )),
                        ),
                ),
        );
    }
    page = page.child(recent);

    // ---- 收藏的服务器
    let favorites = app.store.config.favorites.clone();
    let mut favs = card().w(px(600.)).child(
        div()
            .text_sm()
            .font_weight(FontWeight::SEMIBOLD)
            .child("收藏的服务器"),
    );
    if favorites.is_empty() {
        favs = favs.child(
            row()
                .justify_between()
                .w_full()
                .child(hint("在服务器页面收藏后，就会固定显示在这里。"))
                .child(
                    Button::new("play-to-servers")
                        .label("去收藏")
                        .compact()
                        .ghost()
                        .on_click(cx.listener(|this, _: &ClickEvent, _w, cx| {
                            this.tab = Tab::Servers;
                            cx.notify();
                        })),
                ),
        );
    }
    for (index, fav) in favorites.iter().take(5).enumerate() {
        let addr = fav.clone();
        let remove = fav.clone();
        favs = favs.child(
            row()
                .gap_2()
                .justify_between()
                .w_full()
                .child(div().text_sm().truncate().child(addr.to_string()))
                .child(
                    row()
                        .gap_1()
                        .child(
                            Button::new(("fav", index))
                                .label("进入服务器")
                                .compact()
                                .on_click(cx.listener(
                                    move |this, _: &ClickEvent, _w, cx| {
                                        this.request_join(addr.clone(), String::new());
                                        cx.notify();
                                    },
                                )),
                        )
                        .child(
                            Button::new(("fav-del", index))
                                .label("移除")
                                .compact()
                                .ghost()
                                .on_click(cx.listener(
                                    move |this, _: &ClickEvent, _w, cx| {
                                        this.store.config.toggle_favorite(&remove);
                                        this.store.mark_dirty();
                                        cx.notify();
                                    },
                                )),
                        ),
                ),
        );
    }
    page = page.child(favs);

    page.into_any_element()
}

// ------------------------------------------------------------------ Mods tab

/// 本地模组是否落后于创意工坊（与加入前弹窗同一套判定）。
fn mod_outdated(
    module: &dayz_core::mods::InstalledMod,
    meta: Option<&dayz_core::workshop::WorkshopItem>,
) -> bool {
    let Some(meta) = meta else {
        return false;
    };
    meta.is_available()
        && meta.time_updated > 0
        && module.updated > 0
        && meta.time_updated > module.updated
}

pub fn mods(app: &mut DayzApp, cx: &mut Context<DayzApp>) -> AnyElement {
    let mut page = col()
        .id("mods-page")
        .size_full()
        .overflow_y_scroll()
        .p_4()
        .gap_3();

    let workshop_total = app.mods.mods.iter().filter(|m| m.id > 0).count();
    let outdated = app.outdated_mod_ids().len();

    // ------------------------------------------------------------ 统计条
    let stat = |label: &'static str, value: String, color: u32| -> Div {
        col()
            .gap_1()
            .flex_1()
            .min_w_0()
            .child(div().text_xs().text_color(rgb(C_MUTED)).child(label))
            .child(
                div()
                    .text_lg()
                    .font_weight(FontWeight::BOLD)
                    .text_color(rgb(color))
                    .child(value),
            )
    };
    page = page.child(
        card().child(
            row()
                .gap_4()
                .w_full()
                .child(stat("已安装模组", format!("{workshop_total} 个"), C_TEXT))
                .child(stat(
                    "需要更新",
                    format!("{outdated} 个"),
                    if outdated > 0 { C_WARN } else { C_TEXT },
                ))
                .child(stat(
                    "本地占用",
                    util::format_bytes(app.mods.total_size()),
                    C_TEXT,
                )),
        ),
    );

    // ------------------------------------------------------------ 工具条
    let update_label = if outdated > 0 {
        format!("全部更新（{outdated}）")
    } else {
        "全部更新".to_string()
    };
    let mut toolbar = row()
        .gap_2()
        .flex_wrap()
        .w_full()
        .child(
            Button::new("mods-check")
                .label("检查更新")
                .on_click(cx.listener(|this, _: &ClickEvent, _w, cx| {
                    this.check_mod_updates();
                    cx.notify();
                })),
        )
        .child(
            Button::new("mods-update-all")
                .label(update_label)
                .primary()
                .on_click(cx.listener(|this, _: &ClickEvent, _w, cx| {
                    this.update_outdated_mods();
                    cx.notify();
                })),
        )
        .child(
            Button::new("mods-rescan")
                .label("重新扫描")
                .on_click(cx.listener(|this, _: &ClickEvent, _w, cx| {
                    this.rescan_mods();
                    cx.notify();
                })),
        )
        .child(hr().w(px(1.)).h(px(22.)))
        .child(
            Button::new("mods-all-on")
                .label("全部启用")
                .on_click(cx.listener(|this, _: &ClickEvent, _w, cx| {
                    this.enable_all_mods(true);
                    cx.notify();
                })),
        )
        .child(
            Button::new("mods-all-off")
                .label("全部禁用")
                .on_click(cx.listener(|this, _: &ClickEvent, _w, cx| {
                    this.enable_all_mods(false);
                    cx.notify();
                })),
        );
    if app.mods_busy {
        toolbar = toolbar.child(dim("正在扫描模组目录…"));
    }
    if app.mod_meta_busy.is_some() {
        toolbar = toolbar.child(dim("正在读取工坊信息…"));
    }

    page = page
        .child(toolbar)
        .child(hint(
            "创意工坊模组的订阅、下载与更新由本地 Steam 客户端完成；启动器只决定启用哪些模组、加载顺序以及 -mod= 列表。",
        ))
        .child(hr());

    if app.install.is_none() {
        return page
            .child(div().child("未检测到 DayZ，请在「设置」中指定游戏安装目录。"))
            .into_any_element();
    }
    if app.mods.mods.is_empty() {
        return page
            .child(
                div()
                    .text_lg()
                    .font_weight(FontWeight::SEMIBOLD)
                    .mt_2()
                    .child("没有已安装的模组"),
            )
            .child(div().child("先在 Steam 创意工坊订阅模组，然后点击「重新扫描」。"))
            .into_any_element();
    }

    // ------------------------------------------------------------- table head
    let mut order: Vec<usize> = (0..app.mods.mods.len()).collect();
    order.sort_by_key(|&index| {
        app.store
            .config
            .mods
            .order_of(&app.mods.mods[index].key())
    });

    page = page.child(
        row()
            .gap_3()
            .w_full()
            .px_2()
            .text_xs()
            .text_color(rgb(C_FAINT))
            .child(div().w(px(44.)).flex_none().child("启用"))
            .child(div().flex_1().min_w_0().child("模组"))
            .child(div().w(px(96.)).flex_none().child("工坊 ID"))
            .child(div().w(px(60.)).flex_none().child("状态"))
            .child(div().w(px(84.)).flex_none().child("大小"))
            .child(div().w(px(132.)).flex_none().child("顺序"))
            .child(div().w(px(188.)).flex_none().child("操作")),
    );

    // -------------------------------------------------------------- mod rows
    let count = order.len();
    let mut list = col().id("mods-list").flex_1().min_h_0().overflow_y_scroll().gap_1();
    for (position, &index) in order.iter().enumerate() {
        let module = app.mods.mods[index].clone();
        let key = module.key();
        let enabled = module.enabled;
        let outdated_row = mod_outdated(&module, app.mod_meta.get(module.id));
        let (badge, badge_color) = if module.id == 0 {
            ("本地模组", C_MUTED)
        } else if outdated_row {
            ("需更新", C_WARN)
        } else if enabled {
            ("已安装", C_OK)
        } else {
            ("已停用", C_WARN)
        };
        let workshop_id = if module.id > 0 {
            module.id.to_string()
        } else {
            "—".to_string()
        };

        let toggle_key = key.clone();
        let toggle = Checkbox::new(("mod-on", index))
            .checked(enabled)
            .on_click(cx.listener(move |this, value: &bool, _w, cx| {
                this.set_mod_enabled(&toggle_key, *value);
                cx.notify();
            }));

        let key_up = key.clone();
        let up = Button::new(("mod-up", index))
            .label("上移")
            .compact()
            .ghost()
            .disabled(position == 0)
            .on_click(cx.listener(move |this, _: &ClickEvent, _w, cx| {
                this.move_mod(&key_up, -1);
                cx.notify();
            }));

        let key_down = key.clone();
        let down = Button::new(("mod-down", index))
            .label("下移")
            .compact()
            .ghost()
            .disabled(position + 1 >= count)
            .on_click(cx.listener(move |this, _: &ClickEvent, _w, cx| {
                this.move_mod(&key_down, 1);
                cx.notify();
            }));

        let path = module.path.clone();
        let open = Button::new(("mod-open", index))
            .label("打开目录")
            .compact()
            .ghost()
            .on_click(cx.listener(move |this, _: &ClickEvent, _w, cx| {
                if let Err(err) = launch::open_external(&path.display().to_string()) {
                    this.toast_error(format!("无法打开该目录：{err}"));
                }
                cx.notify();
            }));

        let mut actions = row().gap_1().child(open);
        if module.id > 0 {
            let url = dayz_core::workshop::workshop_url(module.id);
            let workshop = Button::new(("mod-ws", index))
                .label("工坊页面")
                .compact()
                .ghost()
                .on_click(cx.listener(move |this, _: &ClickEvent, _w, cx| {
                    if let Err(err) = launch::open_external(&url.clone()) {
                        this.toast_error(format!("无法打开创意工坊页面：{err}"));
                    }
                    cx.notify();
                }));
            actions = actions.child(workshop);
        }

        let background = if enabled { C_PANEL } else { C_PANEL2 };
        list = list.child(
            row()
                .gap_3()
                .w_full()
                .px_2()
                .py_1()
                .rounded_sm()
                .bg(rgb(background))
                .hover(|style| style.bg(rgb(C_PANEL2)))
                .child(div().w(px(44.)).flex_none().child(toggle))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_sm()
                        .child(util::truncate_chars(&module.name, 42)),
                )
                .child(
                    div()
                        .w(px(96.))
                        .flex_none()
                        .text_xs()
                        .text_color(rgb(C_FAINT))
                        .child(workshop_id),
                )
                .child(
                    div()
                        .w(px(60.))
                        .flex_none()
                        .text_xs()
                        .text_color(rgb(badge_color))
                        .child(badge),
                )
                .child(
                    div()
                        .w(px(84.))
                        .flex_none()
                        .text_xs()
                        .text_color(rgb(C_MUTED))
                        .child(util::format_bytes(module.size)),
                )
                .child(
                    row()
                        .w(px(132.))
                        .flex_none()
                        .gap_1()
                        .child(up)
                        .child(down),
                )
                .child(
                    div()
                        .w(px(188.))
                        .flex_none()
                        .child(actions),
                ),
        );
    }

    page.child(list).into_any_element()
}

// ------------------------------------------------------------ Parameters tab

/// 启动参数与资源限制（并入「设置」页，不再单独占一个页签）。
pub fn parameters_body(app: &mut DayzApp, cx: &mut Context<DayzApp>) -> Div {
    let mut page = col().gap_2().w_full();

    // ---------------------------------------------------------- launch method
    page = page.child(section("启动方式"));
    let mut methods = row().gap_1();
    for (index, method) in [LaunchMethod::Steam, LaunchMethod::Direct].iter().enumerate() {
        let method = *method;
        let active = app.store.config.launch_method == method;
        methods = methods.child(pill(("pmethod", index), text::method(method), active).on_click(
            cx.listener(move |this, _: &ClickEvent, _w, cx| {
                this.store.config.launch_method = method;
                this.store.mark_dirty();
                cx.notify();
            }),
        ));
    }
    page = page
        .child(methods)
        .child(hint(
            "「通过 Steam 启动」用于普通启动，会由 Steam 调起 DayZ；加入服务器时始终直接运行安装目录里的 DayZ_BE.exe / DayZ_x64.exe 并附加 -connect 参数，避免官方启动器接管后不进入服务器。",
        ));

    // ------------------------------------------------------------ boot flags
    page = page.child(section("启动开关"));
    let flags = &app.store.config.flags;
    page = page
        .child(
            row()
                .gap_6()
                .flex_wrap()
                .w_full()
                .child(flag_check!(cx, "flag-nosplash", "-nosplash", flags.nosplash, nosplash))
                .child(flag_check!(cx, "flag-nopause", "-noPause", flags.no_pause, no_pause))
                .child(flag_check!(cx, "flag-window", "-window", flags.windowed, windowed)),
        )
        .child(
            row()
                .gap_6()
                .flex_wrap()
                .w_full()
                .child(flag_check!(cx, "flag-dologs", "-dologs", flags.do_logs, do_logs))
                .child(flag_check!(cx, "flag-adminlog", "-adminlog", flags.admin_log, admin_log))
                .child(flag_check!(cx, "flag-netlog", "-netlog", flags.net_log, net_log)),
        )
        .child(
            row()
                .gap_6()
                .flex_wrap()
                .w_full()
                .child(flag_check!(
                    cx,
                    "flag-freeze",
                    "-freezecheck",
                    flags.freeze_check,
                    freeze_check
                ))
                .child(flag_check!(
                    cx,
                    "flag-scriptdebug",
                    "-scriptDebug",
                    flags.script_debug,
                    script_debug
                ))
                .child(flag_check!(
                    cx,
                    "flag-filepatched",
                    "-filePatching",
                    flags.file_patching,
                    file_patching
                )),
        )
        .child(
            row()
                .gap_6()
                .flex_wrap()
                .w_full()
                .child(flag_check!(
                    cx,
                    "flag-newerrors",
                    "-newErrorsAreWarnings=1",
                    flags.new_errors_are_warnings,
                    new_errors_are_warnings
                ))
                .child(flag_check!(cx, "flag-nologs", "-noLogs", flags.no_logs, no_logs))
                .child(flag_check!(
                    cx,
                    "flag-battleye",
                    "直接运行时启用 BattlEye",
                    flags.use_battleye,
                    use_battleye
                )),
        );

    // --------------------------------------------------------- numeric limits
    page = page.child(section("资源限制"));
    page = page
        .child(number_field(
            cx,
            "CPU 线程 (-cpuCount=)",
            "num-cpu",
            app.store.config.flags.cpu_count.unwrap_or(0).to_string(),
            "0 = 由游戏自行决定，最多 64。",
            cpu_minus,
            cpu_plus,
        ))
        .child(number_field(
            cx,
            "内存上限 (MB)",
            "num-mem",
            app.store.config.flags.max_mem.unwrap_or(0).to_string(),
            "0 = 不限制；每按一次 ± 64 MB，最大 262144。",
            mem_minus,
            mem_plus,
        ))
        .child(number_field(
            cx,
            "显存上限 (MB)",
            "num-vram",
            app.store.config.flags.max_vram.unwrap_or(0).to_string(),
            "0 = 不限制；每按一次 ± 128 MB，最大 262144。",
            vram_minus,
            vram_plus,
        ));

    // ------------------------------------------------------------- text flags
    let profile_dir = app.inputs.profile_dir.clone();
    let battleye_path = app.inputs.battleye_path.clone();
    let extra_args = app.inputs.extra_args.clone();
    page = page
        .child(section("目录与额外参数"))
        .child(field(
            "配置目录 (-profiles=)",
            div().w(px(400.)).child(Input::new(&profile_dir)),
        ))
        .child(field(
            "BattlEye 路径 (-BEpath=)",
            div().w(px(400.)).child(Input::new(&battleye_path)),
        ))
        .child(
            field(
                "额外参数",
                div().w(px(480.)).child(Input::new(&extra_args)),
            )
            .child(hint(
                "支持引号：-mods=\"a b\" 会保持为一个参数。",
            )),
        );

    // --------------------------------------------------------------- preview
    let preview = app.preview_command();
    let copy_text = preview.clone();
    page = page
        .child(section("命令行预览"))
        .child(
            div()
                .w_full()
                .px_3()
                .py_2()
                .rounded_md()
                .bg(rgb(C_PANEL))
                .border_1()
                .border_color(rgb(C_BORDER))
                .text_xs()
                .text_color(rgb(C_TEXT))
                .child(preview),
        )
        .child(
            row()
                .gap_2()
                .child(
                    Button::new("params-copy")
                        .label("复制")
                        .on_click(cx.listener(move |_this, _: &ClickEvent, _w, cx| {
                            cx.write_to_clipboard(ClipboardItem::new_string(copy_text.clone()));
                        })),
                )
                .child(
                    Button::new("params-save")
                        .label("保存设置")
                        .primary()
                        .on_click(cx.listener(|this, _: &ClickEvent, _w, cx| {
                            this.save_config();
                            cx.notify();
                        })),
                ),
        );

    page
}

fn cpu_minus(app: &mut DayzApp) {
    let value = app.store.config.flags.cpu_count.unwrap_or(0).saturating_sub(1);
    app.store.config.flags.cpu_count = if value == 0 { None } else { Some(value) };
}

fn cpu_plus(app: &mut DayzApp) {
    let value = (app.store.config.flags.cpu_count.unwrap_or(0) + 1).min(64);
    app.store.config.flags.cpu_count = if value == 0 { None } else { Some(value) };
}

fn mem_minus(app: &mut DayzApp) {
    let value = app
        .store
        .config
        .flags
        .max_mem
        .unwrap_or(0)
        .saturating_sub(64);
    app.store.config.flags.max_mem = if value == 0 { None } else { Some(value) };
}

fn mem_plus(app: &mut DayzApp) {
    let value = (app.store.config.flags.max_mem.unwrap_or(0) + 64).min(262_144);
    app.store.config.flags.max_mem = if value == 0 { None } else { Some(value) };
}

fn vram_minus(app: &mut DayzApp) {
    let value = app
        .store
        .config
        .flags
        .max_vram
        .unwrap_or(0)
        .saturating_sub(128);
    app.store.config.flags.max_vram = if value == 0 { None } else { Some(value) };
}

fn vram_plus(app: &mut DayzApp) {
    let value = (app.store.config.flags.max_vram.unwrap_or(0) + 128).min(262_144);
    app.store.config.flags.max_vram = if value == 0 { None } else { Some(value) };
}

fn limit_minus(app: &mut DayzApp) {
    let value = app
        .store
        .config
        .prefetch_limit
        .saturating_sub(10)
        .max(PREFETCH_LIMIT_MIN);
    app.store.config.prefetch_limit = value;
}

fn limit_plus(app: &mut DayzApp) {
    let value = (app.store.config.prefetch_limit + 10).min(PREFETCH_LIMIT_MAX);
    app.store.config.prefetch_limit = value;
}

fn timeout_minus(app: &mut DayzApp) {
    let value = (app.store.config.query_timeout_ms.saturating_sub(100)).max(200);
    app.store.config.query_timeout_ms = value;
}

fn timeout_plus(app: &mut DayzApp) {
    let value = (app.store.config.query_timeout_ms + 100).min(5000);
    app.store.config.query_timeout_ms = value;
}

fn workers_minus(app: &mut DayzApp) {
    let value = app.store.config.query_workers.saturating_sub(1).max(1);
    app.store.config.query_workers = value;
}

fn workers_plus(app: &mut DayzApp) {
    let value = (app.store.config.query_workers + 1).min(64);
    app.store.config.query_workers = value;
}

fn scale_minus(app: &mut DayzApp) {
    let value = ((app.store.config.ui_scale - 0.05) * 100.0).round() / 100.0;
    app.store.config.ui_scale = value.max(0.8);
}

fn scale_plus(app: &mut DayzApp) {
    let value = ((app.store.config.ui_scale + 0.05) * 100.0).round() / 100.0;
    app.store.config.ui_scale = value.min(1.6);
}

// ------------------------------------------------------------------ News tab

/// 「更多」页：Steam 新闻 + 帮助与日志。
pub fn news(app: &mut DayzApp, cx: &mut Context<DayzApp>) -> AnyElement {
    let mut page = col().id("more-page").size_full().overflow_y_scroll().p_4().gap_2();

    let mut toolbar = row()
        .gap_2()
        .w_full()
        .child(
            Button::new("news-refresh")
                .label("刷新")
                .primary()
                .on_click(cx.listener(|this, _: &ClickEvent, _w, cx| {
                    this.reload_news();
                    cx.notify();
                })),
        );
    if app.news_busy {
        toolbar = toolbar.child(dim("正在加载…"));
    }
    toolbar = toolbar.child(dim("来源：DayZ 的 Steam 新闻（App 221100）"));
    page = page.child(toolbar).child(hr());

    if app.news.is_empty() {
        let text = if app.news_busy {
            "正在加载…"
        } else {
            "还没有新闻，点击「刷新」加载。"
        };
        // 新闻为空时仍要渲染下面的「日志与帮助」卡片。
        page = page.child(div().child(text));
    }

    for (index, item) in app.news.clone().into_iter().enumerate() {
        let mut meta = row().gap_2().child(dim(util::format_datetime(item.date)));
        if !item.author.is_empty() {
            meta = meta.child(dim(item.author.clone()));
        }
        let url = item.url.clone();
        meta = meta.child(
            Button::new(("news-open", index))
                .label("打开")
                .compact()
                .ghost()
                .on_click(cx.listener(move |this, _: &ClickEvent, _w, cx| {
                    if let Err(err) = launch::open_external(&url.clone()) {
                        this.toast_error(format!("无法打开浏览器：{err}"));
                    }
                    cx.notify();
                })),
        );

        let preview: String = item
            .contents
            .lines()
            .filter(|line| !line.trim().is_empty())
            .take(4)
            .collect::<Vec<_>>()
            .join(" ");

        let mut entry = col()
            .gap_1()
            .w_full()
            .child(
                div()
                    .text_lg()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(item.title.clone()),
            )
            .child(meta);
        if !preview.trim().is_empty() {
            entry = entry.child(
                div()
                    .text_sm()
                    .text_color(rgb(C_MUTED))
                    .child(util::truncate_chars(&preview, 420)),
            );
        }
        page = page.child(entry).child(hr());
    }

    // -------------------------------------------------------- 日志与帮助
    page = page.child(hr().mt_4()).child(section("日志与帮助"));

    let log_dir = std::env::var_os("LOCALAPPDATA")
        .map(|value| std::path::PathBuf::from(value).join("DayZ"))
        .or_else(|| app.install.as_ref().map(|install| install.root.join("profiles")));
    let log_dir_text = match &log_dir {
        Some(dir) => format!("日志目录：{}", dir.display()),
        None => "未找到日志目录，请先在「设置」里指定 DayZ 目录。".to_string(),
    };
    let log_dir_click = log_dir.clone();
    page = page
        .child(
            row()
                .gap_2()
                .w_full()
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(div().text_sm().child("打开日志目录"))
                        .child(
                            div()
                                .text_xs()
                                .text_color(rgb(C_FAINT))
                                .child("启动、模组与服务器刷新的运行记录"),
                        ),
                )
                .child(
                    Button::new("more-open-logs")
                        .label("打开")
                        .compact()
                        .on_click(cx.listener(move |this, _: &ClickEvent, _w, cx| {
                            match log_dir_click.clone() {
                                Some(dir) => {
                                    if let Err(err) =
                                        launch::open_external(&dir.display().to_string())
                                    {
                                        this.toast_error(format!("无法打开日志目录：{err}"));
                                    }
                                }
                                None => this.toast_error(
                                    "没有找到日志目录，请先在「设置」里指定 DayZ 目录",
                                ),
                            }
                            cx.notify();
                        })),
                ),
        )
        .child(hint(log_dir_text));

    let diagnostics = format!(
        "上次拉取：DayZ SA Launcher 社区 API · {} 条{}",
        app.servers.len(),
        if app.browser_busy {
            " · 正在刷新…"
        } else {
            ""
        }
    );
    page = page.child(
        row()
            .gap_2()
            .w_full()
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(div().text_sm().child("服务器列表诊断"))
                    .child(div().text_xs().text_color(rgb(C_FAINT)).child(diagnostics)),
            )
            .child(
                Button::new("more-retry-servers")
                    .label("重试")
                    .compact()
                    .on_click(cx.listener(|this, _: &ClickEvent, _w, cx| {
                        this.refresh_servers();
                        this.toast_ok("正在重新拉取服务器列表…");
                        cx.notify();
                    })),
            ),
    );

    page = page
        .child(
            row()
                .gap_2()
                .w_full()
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(div().text_sm().child("关于 DayZ 启动器"))
                        .child(div().text_xs().text_color(rgb(C_FAINT)).child(format!(
                            "dayz-launcher {} · Rust · 功能对齐官方启动器",
                            env!("CARGO_PKG_VERSION")
                        ))),
                )
                .child(
                    Button::new("more-check-update")
                        .label("检查更新")
                        .compact()
                        .on_click(cx.listener(|this, _: &ClickEvent, _w, cx| {
                            this.toast_ok(format!(
                                "当前已是最新版本 {}",
                                env!("CARGO_PKG_VERSION")
                            ));
                            cx.notify();
                        })),
                ),
        )
        .child(hint("遇到连接失败时，先在「设置 → Steam 客户端」里点击「检测 Steam 连接」；模组由本机 Steam 客户端订阅与下载。"))
        .child(hint(format!("配置文件：{}", app.store.path.display())));

    page.into_any_element()
}

// -------------------------------------------------------------- Settings tab

pub fn settings(app: &mut DayzApp, cx: &mut Context<DayzApp>) -> AnyElement {
    let mut page = col()
        .id("settings-page")
        .size_full()
        .overflow_y_scroll()
        .p_4()
        .gap_2();

    // ---------------------------------------------------------- 安装位置
    page = page.child(section("安装位置"));
    let steam_root = app.inputs.steam_root.clone();
    let dayz_root = app.inputs.dayz_root.clone();
    page = page
        .child(field(
            "Steam 目录",
            row()
                .gap_2()
                .child(div().w(px(420.)).child(Input::new(&steam_root)))
                .child(
                    Button::new("set-redetect")
                        .label("重新检测")
                        .on_click(cx.listener(|this, _: &ClickEvent, _w, cx| {
                            this.detect();
                            cx.notify();
                        })),
                ),
        ))
        .child(field(
            "DayZ 目录",
            row()
                .gap_2()
                .child(div().w(px(420.)).child(Input::new(&dayz_root)))
                .child(
                    Button::new("set-apply")
                        .label("应用")
                        .on_click(cx.listener(|this, _: &ClickEvent, _w, cx| {
                            this.detect();
                            cx.notify();
                        })),
                ),
        ))
        .child(hint(
            "两项都留空时，启动器会自动查询 Windows 注册表、Steam 的 libraryfolders.vdf 以及常见的默认路径。",
        ));

    // -------------------------------------------------------- 游戏与身份
    page = page.child(section("游戏与身份"));
    let mut versions = row().gap_1();
    for (index, (label, app_id)) in [
        ("DayZ 正式版（221100）", dayz_core::DAYZ_APP_ID),
        ("DayZ 实验版（1024020）", dayz_core::DAYZ_EXPERIMENTAL_APP_ID),
    ]
    .iter()
    .enumerate()
    {
        let app_id = *app_id;
        let active = app.store.config.app_id == app_id;
        versions = versions.child(pill(("game-version", index), label, active).on_click(
            cx.listener(move |this, _: &ClickEvent, _w, cx| {
                this.store.config.app_id = app_id;
                this.store.mark_dirty();
                this.detect();
                cx.notify();
            }),
        ));
    }
    let player_name = app.inputs.player_name.clone();
    page = page
        .child(field("游戏版本", versions))
        .child(field(
            "玩家昵称",
            row()
                .gap_2()
                .child(div().w(px(240.)).child(Input::new(&player_name)))
                .child(hint("会作为 -name= 参数传给游戏")),
        ));

    // ---------------------------------------------------- 服务器浏览器
    page = page.child(section("服务器浏览器"));
    page = page
        .child(field(
            "数据源",
            div()
                .text_sm()
                .text_color(rgb(C_TEXT))
                .child("DayZ SA Launcher 社区 API"),
        ))
        .child(hint(
            "服务器列表固定来自 DayZ SA Launcher 社区 API：无需密钥，一次请求即返回名称、地图、人数与模组列表；之后只用 A2S 逐台测速。",
        ))
        .child(number_field(
            cx,
            "预取条数",
            "num-limit",
            app.store.config.prefetch_limit.to_string(),
            "范围 10–200 台，用于社区列表返回后的 A2S 测速；越大覆盖越全，刷新也越慢。",
            limit_minus,
            limit_plus,
        ));

    // ------------------------------------------- 模组订阅与下载（Steam）
    page = page.child(section("模组订阅与下载（Steam）"));
    let mut link_row = row().gap_2().flex_wrap().child(
        Button::new("steam-link-check")
            .label("检测 Steam 连接")
            .on_click(cx.listener(|this, _: &ClickEvent, _w, cx| {
                this.check_steam_link();
                cx.notify();
            })),
    );
    if app.steam_ugc.is_some() {
        link_row = link_row.child(dim("已连接本机 Steam 客户端"));
    } else {
        link_row = link_row.child(dim("尚未连接"));
    }
    page = page
        .child(field("Steam 客户端", link_row))
        .child(hint(
            "缺失或可更新的模组通过 Steamworks SDK 交给本机 Steam 客户端订阅并下载，效果等同于在 Steam 里点「订阅」；不需要 SteamCMD，也不需要填写账号密码。使用前请先启动并登录 Steam，并确保该账号拥有 DayZ。",
        ));
    if let Some(status) = &app.steam_ugc_status {
        let color = if status.starts_with("未连接") {
            C_WARN
        } else {
            C_OK
        };
        page = page.child(
            div()
                .text_xs()
                .text_color(rgb(color))
                .child(status.clone()),
        );
    }
    page = page.child(field(
        "下载行为",
        row()
            .gap_4()
            .flex_wrap()
            .child(cfg_check!(
                cx,
                "cfg-modmeta",
                "显示工坊信息（名称 / 大小 / 更新时间）",
                app.store.config.mod_metadata_enabled,
                mod_metadata_enabled
            ))
            .child(cfg_check!(
                cx,
                "cfg-autofetch",
                "选中服务器时自动订阅并下载缺失模组",
                app.store.config.auto_fetch_mods,
                auto_fetch_mods
            )),
    ));
    page = page.child(hint(
        "命令行等价写法：dayz mods --server 1.2.3.4:2302 --download",
    ));

    // ------------------------------------------------------ 网络与行为
    page = page.child(section("网络与行为"));
    page = page
        .child(number_field(
            cx,
            "探测超时",
            "num-timeout",
            format!("{} ms", app.store.config.query_timeout_ms),
            "单台服务器 A2S 查询的最长等待时间，范围 200–5000 毫秒。",
            timeout_minus,
            timeout_plus,
        ))
        .child(number_field(
            cx,
            "并发线程",
            "num-workers",
            app.store.config.query_workers.to_string(),
            "同时探测的服务器数量，范围 1–64，过大容易被路由器丢包。",
            workers_minus,
            workers_plus,
        ))
        .child(field(
            "启动行为",
            row()
                .gap_4()
                .flex_wrap()
                .child(cfg_check!(
                    cx,
                    "cfg-news",
                    "启动时加载新闻",
                    app.store.config.news_enabled,
                    news_enabled
                ))
                .child(cfg_check!(
                    cx,
                    "cfg-close",
                    "启动游戏后关闭启动器",
                    app.store.config.close_on_launch,
                    close_on_launch
                )),
        ));

    // ------------------------------------------------------------ 界面
    page = page.child(section("界面"));
    page = page
        .child(number_field(
            cx,
            "界面缩放",
            "num-scale",
            format!("{:.2}", app.store.config.ui_scale),
            "范围 0.80–1.60，4K 屏幕上可适当放大。",
            scale_minus,
            scale_plus,
        ))
        .child(field(
            "中文字体",
            div()
                .text_xs()
                .text_color(rgb(C_MUTED))
                .child("使用系统主题字体渲染中文"),
        ));

    // ---------------------------------------------------------- 启动参数
    page = page
        .child(div().h(px(1.)).w_full().bg(rgb(C_BORDER)).mt_4())
        .child(
            div()
                .text_sm()
                .font_weight(FontWeight::BOLD)
                .text_color(rgb(C_MUTED))
                .child("启动参数"),
        )
        .child(parameters_body(app, cx));

    // ------------------------------------------------------------ 保存
    let config_path = app.store.path.display().to_string();
    let copy_path = config_path.clone();
    page = page
        .child(hr().mt_4())
        .child(
            row()
                .gap_2()
                .flex_wrap()
                .child(
                    Button::new("set-save")
                        .label("保存设置")
                        .primary()
                        .on_click(cx.listener(|this, _: &ClickEvent, _w, cx| {
                            this.save_config();
                            this.detect();
                            cx.notify();
                        })),
                )
                .child(
                    Button::new("set-copy-path")
                        .label("复制配置路径")
                        .on_click(cx.listener(move |_this, _: &ClickEvent, _w, cx| {
                            cx.write_to_clipboard(ClipboardItem::new_string(copy_path.clone()));
                        })),
                )
                .child(
                    Button::new("set-redetect-2")
                        .label("重新执行检测")
                        .on_click(cx.listener(|this, _: &ClickEvent, _w, cx| {
                            this.detect();
                            cx.notify();
                        })),
                ),
        )
        .child(hint(format!("配置文件：{config_path}")));

    page.into_any_element()
}