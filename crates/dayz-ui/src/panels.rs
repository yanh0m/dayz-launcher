//! Play, Mods, Parameters, News and Settings tabs, drawn with GPUI Kit.
//!
//! Every function takes `&mut DayzApp` (to read the current state while
//! building the element tree) and `&mut Context<DayzApp>` (to register click
//! listeners).  State is only mutated inside those listeners, never while an
//! element tree is being built.

use dayz_core::config::{WEB_API_LIMIT_MAX, WEB_API_LIMIT_MIN};
use dayz_core::launch::{self, LaunchMethod};
use dayz_core::util;
use dayz_core::webapi::{ServerSource, API_KEY_PAGE};

use gpui_kit::base::Disableable;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::input::Input;
use gpui_kit::prelude::*;
use gpui_kit::*;

use crate::app::{DayzApp, Tab};
use crate::text;
use crate::view::{
    card, col, dim, hint, row, section, stepper, C_BORDER, C_FAINT, C_MUTED, C_OK, C_PANEL,
    C_PANEL2, C_TEXT, C_WARN,
};

// ------------------------------------------------------------------ helpers

/// A one-pixel rule spanning the column.
fn hr() -> Div {
    div().h(px(1.)).w_full().bg(rgb(C_BORDER))
}

/// Two-column "label — value" line used in the Play tab summary cards.
fn kv(label: &'static str, value: impl Into<SharedString>) -> Div {
    row()
        .justify_between()
        .gap_3()
        .w_full()
        .child(dim(label))
        .child(div().text_sm().child(value.into()))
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

pub fn play(app: &mut DayzApp, cx: &mut Context<DayzApp>) -> AnyElement {
    let Some(install) = app.install.clone() else {
        return col()
            .id("play-page")
            .size_full()
            .overflow_y_scroll()
            .p_4()
            .gap_2()
            .child(
                div()
                    .text_xl()
                    .font_weight(FontWeight::BOLD)
                    .text_color(rgb(C_WARN))
                    .child("未检测到 DayZ"),
            )
            .child(div().child("请先在 Steam 中安装 DayZ，或在「设置」里指定游戏安装目录。"))
            .child(
                row()
                    .gap_2()
                    .mt_2()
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
            )
            .into_any_element();
    };

    let connect_addr = app.inputs.connect_addr.clone();
    let connect_password = app.inputs.connect_password.clone();

    // ------------------------------------------------------------ left column
    let mut left = col()
        .flex_1()
        .min_w_0()
        .gap_2()
        .child(div().text_2xl().font_weight(FontWeight::BOLD).child("DayZ"))
        .child(
            div()
                .text_xs()
                .text_color(rgb(C_FAINT))
                .child(install.root.display().to_string()),
        )
        .child(
            div().mt_2().child(
                Button::new("play-start")
                    .label("开始游戏")
                    .primary()
                    .on_click(cx.listener(|this, _: &ClickEvent, _w, cx| {
                        this.launch(None, String::new());
                        cx.notify();
                    })),
            ),
        )
        .child(dim(format!(
            "{} · 已启用 {} 个模组",
            text::method_short(app.store.config.launch_method),
            app.mods.enabled().len()
        )))
        .child(hr().mt_2())
        .child(
            div()
                .text_sm()
                .font_weight(FontWeight::SEMIBOLD)
                .child("加入服务器"),
        )
        .child(
            row()
                .gap_2()
                .flex_wrap()
                .child(div().w(px(220.)).child(Input::new(&connect_addr)))
                .child(div().w(px(130.)).child(Input::new(&connect_password)))
                .child(
                    Button::new("play-connect")
                        .label("连接")
                        .on_click(cx.listener(|this, _: &ClickEvent, _w, cx| {
                            this.connect_typed();
                            cx.notify();
                        })),
                ),
        )
        .child(hint(
            "支持 ip:port、域名:port 与 steam://connect/ip:port 三种写法",
        ))
        .child(hr().mt_2())
        .child(
            div()
                .text_sm()
                .font_weight(FontWeight::SEMIBOLD)
                .child("最近进入的服务器"),
        );

    let history = app.store.config.history.clone();
    if history.is_empty() {
        left = left.child(hint("暂无记录，进入一次服务器后就会出现在这里。"));
    }
    for (index, entry) in history.iter().take(8).enumerate() {
        let addr = entry.addr.clone();
        let label = if entry.name.is_empty() {
            entry.addr.to_string()
        } else {
            format!("{}  ·  {}", entry.name, entry.addr)
        };
        left = left.child(
            row()
                .gap_2()
                .child(
                    Button::new(("hist", index))
                        .label(util::truncate_chars(&label, 60))
                        .link()
                        .on_click(cx.listener(move |this, _: &ClickEvent, _w, cx| {
                            this.request_join(addr.clone(), String::new());
                            cx.notify();
                        })),
                )
                .child(dim(util::format_relative(entry.last_played))),
        );
    }

    // ----------------------------------------------------------- right column
    let config = &app.store.config;
    let mut summary = card()
        .w(px(420.))
        .flex_none()
        .gap_2()
        .child(
            div()
                .text_sm()
                .font_weight(FontWeight::SEMIBOLD)
                .child("启动配置"),
        )
        .child(kv(
            "启动方式",
            text::method_short(config.launch_method),
        ))
        .child(kv(
            "玩家昵称",
            if config.player_name.is_empty() {
                "幸存者".to_string()
            } else {
                config.player_name.clone()
            },
        ))
        .child(kv(
            "配置目录",
            if config.flags.profile_dir.is_empty() {
                "默认".to_string()
            } else {
                config.flags.profile_dir.clone()
            },
        ))
        .child(kv(
            "模组",
            format!("已启用 {} 个", app.mods.enabled().len()),
        ))
        .child(kv(
            "上次服务器",
            match &config.last_server {
                Some(addr) => addr.to_string(),
                None => "—".to_string(),
            },
        ))
        .child(hr())
        .child(
            div()
                .text_sm()
                .font_weight(FontWeight::SEMIBOLD)
                .child("收藏的服务器"),
        );

    let favorites = app.store.config.favorites.clone();
    if favorites.is_empty() {
        summary = summary.child(hint("在服务器页面收藏后，就会固定显示在这里。"));
    }
    for (index, fav) in favorites.iter().take(8).enumerate() {
        let addr = fav.clone();
        let remove = fav.clone();
        summary = summary.child(
            row()
                .gap_2()
                .justify_between()
                .w_full()
                .child(
                    Button::new(("fav", index))
                        .label(addr.to_string())
                        .link()
                        .on_click(cx.listener(move |this, _: &ClickEvent, _w, cx| {
                            this.request_join(addr.clone(), String::new());
                            cx.notify();
                        })),
                )
                .child(
                    Button::new(("fav-del", index))
                        .label("移除")
                        .compact()
                        .ghost()
                        .on_click(cx.listener(move |this, _: &ClickEvent, _w, cx| {
                            this.store.config.toggle_favorite(&remove);
                            this.store.mark_dirty();
                            cx.notify();
                        })),
                ),
        );
    }

    col()
        .id("play-page")
        .size_full()
        .overflow_y_scroll()
        .p_4()
        .gap_4()
        .child(
            row()
                .items_start()
                .gap_4()
                .w_full()
                .child(left)
                .child(summary),
        )
        .into_any_element()
}

// ------------------------------------------------------------------ Mods tab

pub fn mods(app: &mut DayzApp, cx: &mut Context<DayzApp>) -> AnyElement {
    let mut page = col().id("mods-page").size_full().p_4().gap_2();

    let mut toolbar = row()
        .gap_2()
        .flex_wrap()
        .w_full()
        .child(
            Button::new("mods-rescan")
                .label("重新扫描")
                .primary()
                .on_click(cx.listener(|this, _: &ClickEvent, _w, cx| {
                    this.rescan_mods();
                    cx.notify();
                })),
        );
    if app.mods_busy {
        toolbar = toolbar.child(dim("正在扫描模组目录…"));
    }
    toolbar = toolbar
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
        )
        .child(hr().w(px(1.)).h(px(22.)))
        .child(dim(format!(
            "模组 {} 个 · 占用 {} · 已启用 {} 个",
            app.mods.mods.len(),
            util::format_bytes(app.mods.total_size()),
            app.mods.enabled().len()
        )));

    page = page
        .child(toolbar)
        .child(hint(
            "创意工坊内容由 Steam 负责安装；启动器只决定启用哪些模组、加载顺序以及 -mod= 列表。",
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
            .child(div().flex_1().min_w_0().child("模组名称"))
            .child(div().w(px(72.)).flex_none().child("来源"))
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
        let source = text::mod_source(module.source);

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
                        .child(util::truncate_chars(&module.name, 46)),
                )
                .child(
                    div()
                        .w(px(72.))
                        .flex_none()
                        .text_xs()
                        .text_color(rgb(C_MUTED))
                        .child(source),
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

pub fn parameters(app: &mut DayzApp, cx: &mut Context<DayzApp>) -> AnyElement {
    let mut page = col().id("params-page").size_full().overflow_y_scroll().p_4().gap_2();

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

    page.into_any_element()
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
        .web_api_limit
        .saturating_sub(10)
        .max(WEB_API_LIMIT_MIN);
    app.store.config.web_api_limit = value;
}

fn limit_plus(app: &mut DayzApp) {
    let value = (app.store.config.web_api_limit + 10).min(WEB_API_LIMIT_MAX);
    app.store.config.web_api_limit = value;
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

pub fn news(app: &mut DayzApp, cx: &mut Context<DayzApp>) -> AnyElement {
    let mut page = col().id("news-page").size_full().overflow_y_scroll().p_4().gap_2();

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
        return page.child(div().child(text)).into_any_element();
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
        versions = versions.child(pill(("game-version", index), *label, active).on_click(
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
    let current_source = app.store.config.server_source;
    let mut sources = row().gap_1().flex_wrap();
    for (index, source) in ServerSource::ALL.iter().enumerate() {
        let source = *source;
        sources = sources.child(
            pill(("source", index), text::source(source), current_source == source).on_click(
                cx.listener(move |this, _: &ClickEvent, _w, cx| {
                    this.store.config.server_source = source;
                    this.store.mark_dirty();
                    cx.notify();
                }),
            ),
        );
    }

    let web_api_key = app.inputs.web_api_key.clone();
    let has_key = app.store.config.has_web_api_key();
    let (key_status, key_color) = if has_key {
        ("已填写密钥", C_OK)
    } else {
        ("未填写密钥 — Web API 数据源无法使用", C_WARN)
    };
    let mut key_row = row()
        .gap_2()
        .flex_wrap()
        .child(div().w(px(300.)).child(Input::new(&web_api_key)))
        .child(
            Button::new("webapi-test")
                .label("测试")
                .on_click(cx.listener(|this, _: &ClickEvent, _w, cx| {
                    this.test_web_api_key();
                    cx.notify();
                })),
        );
    if app.key_check_busy {
        key_row = key_row.child(dim("正在测试密钥…"));
    }
    key_row = key_row
        .child(
            Button::new("webapi-apply")
                .label("免费申请")
                .on_click(cx.listener(|this, _: &ClickEvent, _w, cx| {
                    if let Err(err) = launch::open_external(API_KEY_PAGE) {
                        this.toast_error(format!("无法打开浏览器：{err}"));
                    }
                    cx.notify();
                })),
        )
        .child(
            div()
                .text_xs()
                .text_color(rgb(key_color))
                .child(key_status),
        );

    page = page
        .child(field("数据源", sources))
        .child(hint(
            "Web API 直接返回服务器名、地图与人数，无需等待 UDP 探测。",
        ))
        .child(field("Web API 密钥", key_row))
        .child(number_field(
            cx,
            "预取条数",
            "num-limit",
            app.store.config.web_api_limit.to_string(),
            "范围 10–200 台，作为请求的 limit 参数发送；上限越大返回越慢。",
            limit_minus,
            limit_plus,
        ))
        .child(hint(format!(
            "密钥可免费申请：{API_KEY_PAGE}。也可以设置环境变量 STEAM_WEB_API_KEY，但配置文件里的值优先；与其他设置一样，密钥以明文 JSON 保存。"
        )));

    // ------------------------------------------- 模组下载（SteamCMD）
    page = page.child(section("模组下载（SteamCMD）"));
    let steamcmd_path = app.inputs.steamcmd_path.clone();
    let steamcmd_login = app.inputs.steamcmd_login.clone();
    let steamcmd_password = app.inputs.steamcmd_password.clone();
    let steamcmd_guard = app.inputs.steamcmd_guard.clone();
    let named_login = {
        let name = app.store.config.steamcmd_login.trim();
        !name.is_empty() && !name.eq_ignore_ascii_case("anonymous")
    };

    let mut cmd_row = row()
        .gap_2()
        .flex_wrap()
        .child(div().w(px(360.)).child(Input::new(&steamcmd_path)))
        .child(
            Button::new("steamcmd-check")
                .label("检测")
                .on_click(cx.listener(|this, _: &ClickEvent, _w, cx| {
                    this.check_steamcmd();
                    cx.notify();
                })),
        );
    if app.steamcmd_check_busy {
        cmd_row = cmd_row.child(dim("正在检测…"));
    }

    page = page
        .child(field("steamcmd 路径", cmd_row))
        .child(hint(
            "可以粘贴「C:\\steamcmd\\steamcmd.exe」这样的完整路径，也可以只填文件夹「C:\\steamcmd」——启动器会自动在里面找 steamcmd.exe / steamcmd.sh；从资源管理器「复制文件地址」带引号的路径同样可以。",
        ))
        .child(field(
            "SteamCMD 账号",
            row()
                .gap_2()
                .child(div().w(px(240.)).child(Input::new(&steamcmd_login)))
                .child(hint("DayZ 工坊物品通常要求使用拥有游戏的账号。")),
        ))
        .child(field(
            "SteamCMD 密码",
            row()
                .gap_2()
                .child(
                    div()
                        .w(px(240.))
                        .child(Input::new(&steamcmd_password).disabled(!named_login)),
                )
                .child(hint("密码以明文保存在本机 config.json。")),
        ))
        .child(field(
            "Steam 令牌验证码",
            row()
                .gap_2()
                .child(
                    div()
                        .w(px(240.))
                        .child(Input::new(&steamcmd_guard).disabled(!named_login)),
                )
                .child(hint("不会保存；每次下载完成后自动清空。")),
        ));

    page = page
        .child(field(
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
                    "选中服务器时自动下载缺失模组",
                    app.store.config.auto_fetch_mods,
                    auto_fetch_mods
                )),
        ));

    if let Some(status) = &app.steamcmd_status {
        let color = if status.starts_with("未找到") {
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
    page = page
        .child(hint(
            "Steam Web API 只能读取工坊物品信息（GetPublishedFileDetails，无需密钥）；替账号「订阅」需要发行商密钥的 SubscribePublishedFile 接口，第三方程序无法调用。因此缺失模组改用 Valve 官方 SteamCMD 下载到本机的创意工坊缓存目录，下载完成后 DayZ 会把它当成已订阅的模组读取。DayZ 的工坊物品通常不接受匿名下载：请填写拥有 DayZ 的 Steam 账号、密码，启用了 Steam 令牌时再填一次性验证码；下载失败时启动器会备份工坊缓存并逐项重试一次。Linux 需要先安装 32 位运行库：sudo apt install lib32gcc-s1 libc6:i386。",
        ))
        .child(hint(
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
