//! Window chrome drawn with GPUI Kit: the blue top navigation bar, the left
//! sidebar (player card + launch button + info), the canvas hosting the
//! current tab, the status bar, the toast and the «加入服务器» overlay.
//!
//! Every tab lives in its own module (`panels` and `servers`) and returns an
//! `AnyElement`; this file arranges them and owns the shared light palette.

use dayz_core::modlist::ModState;
use dayz_core::util;

use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::input::Input;
use gpui_kit::prelude::*;
use gpui_kit::*;

use crate::app::{DayzApp, SidebarSeg, Tab};
use crate::panels;
use crate::servers;
use crate::text;

// ------------------------------------------------------------------ palette
//
// Light PCL2-style palette: white cards on a soft blue canvas, one accent
// blue for navigation and the primary action.

pub(crate) const C_BG: u32 = 0xeaf2fd;
pub(crate) const C_PANEL: u32 = 0xffffff;
pub(crate) const C_PANEL2: u32 = 0xf3f7fd;
pub(crate) const C_BORDER: u32 = 0xdce6f3;
pub(crate) const C_BORDER2: u32 = 0xc9d8eb;
pub(crate) const C_TEXT: u32 = 0x263346;
pub(crate) const C_MUTED: u32 = 0x70829a;
pub(crate) const C_FAINT: u32 = 0x98a8bc;
pub(crate) const C_ACCENT: u32 = 0x2c7be5;
pub(crate) const C_ACCENT_DARK: u32 = 0x1e69ce;
pub(crate) const C_ACCENT_SOFT: u32 = 0xeaf2ff;
pub(crate) const C_OK: u32 = 0x2fa85a;
pub(crate) const C_WARN: u32 = 0xd98a1e;
pub(crate) const C_ERR: u32 = 0xd9564d;
pub(crate) const C_SELECTED: u32 = 0xeaf2ff;

// ------------------------------------------------------------------ helpers

/// Horizontal flex row, vertically centred.
pub(crate) fn row() -> Div {
    div().flex().flex_row().items_center()
}

/// Vertical flex column.
pub(crate) fn col() -> Div {
    div().flex().flex_col()
}

/// Dim small caption text.
pub(crate) fn dim(text: impl Into<SharedString>) -> Div {
    div().text_xs().text_color(rgb(C_MUTED)).child(text.into())
}

/// Dim small paragraph text (wraps by default).
pub(crate) fn hint(text: impl Into<SharedString>) -> Div {
    div()
        .text_xs()
        .text_color(rgb(C_FAINT))
        .child(text.into())
}

/// Section heading with a thin rule underneath.
pub(crate) fn section(title: &'static str) -> Div {
    col().gap_1().mt_4().w_full().child(
        div()
            .text_sm()
            .font_weight(FontWeight::BOLD)
            .text_color(rgb(C_MUTED))
            .child(title),
    )
}

/// A bordered card container.
pub(crate) fn card() -> Div {
    col()
        .bg(rgb(C_PANEL))
        .border_1()
        .border_color(rgb(C_BORDER))
        .rounded_lg()
        .p_3()
        .gap_2()
}

/// Compact ± stepper used for numeric settings (no slider dependency).
pub(crate) fn stepper(
    id: &'static str,
    value: String,
    minus: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    plus: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Div {
    row()
        .gap_1()
        .child(Button::new((id, 0usize)).label("−").compact().on_click(minus))
        .child(
            div()
                .w(px(72.))
                .text_align(TextAlign::Center)
                .text_sm()
                .child(value),
        )
        .child(Button::new((id, 1usize)).label("+").compact().on_click(plus))
}

/// Two-column "label — value" line in the sidebar info list.
fn info_row(label: &'static str, value: impl Into<SharedString>) -> Div {
    row()
        .justify_between()
        .gap_2()
        .w_full()
        .py_1()
        .child(
            div()
                .flex_none()
                .text_xs()
                .text_color(rgb(C_MUTED))
                .child(label),
        )
        .child(
            div()
                .min_w_0()
                .truncate()
                .text_xs()
                .child(value.into()),
        )
}

/// Drag the window from the custom title bar.
///
/// On Windows the OS handles the drag itself through `WM_NCHITTEST` (see
/// `window_control_area(WindowControlArea::Drag)`); this callback is what
/// Linux and macOS use, where the compositor takes over the move.
fn drag_window(_event: &MouseDownEvent, window: &mut Window, _cx: &mut App) {
    window.start_window_move();
}

/// One of the three window buttons drawn at the right end of the top bar.
/// The system title bar is hidden, so these replace the native controls.
fn window_button(
    id: &'static str,
    label: &'static str,
    glyph: &'static str,
    danger: bool,
    action: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let button = div()
        .id(id)
        .role(Role::Button)
        .aria_label(label)
        .w(px(34.))
        .h(px(28.))
        .flex()
        .items_center()
        .justify_center()
        .rounded_md()
        .text_sm()
        .text_color(rgb(0xffffff))
        .child(glyph);
    let button = if danger {
        // Closing is destructive: follow the Windows convention of a red hover.
        button.hover(|style| style.bg(rgb(C_ERR)))
    } else {
        button.hover(|style| style.bg(rgba(0xffffff33)))
    };
    button.on_click(action).test_support()
}

// --------------------------------------------------------------- the window

impl Render for DayzApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // Keep the «服务器密码» input in step with a password that was typed
        // elsewhere (for example the «加入服务器» box on the Play tab).
        self.sync_join_password(window, cx);

        let body: AnyElement = match self.tab {
            Tab::Play => panels::play(self, cx),
            Tab::Servers => servers::tab(self, cx),
            Tab::Mods => panels::mods(self, cx),
            Tab::Settings => panels::settings(self, cx),
            Tab::More => panels::news(self, cx),
        };

        let mut root = col()
            .relative()
            .size_full()
            .bg(rgb(C_BG))
            .text_color(rgb(C_TEXT))
            .text_sm()
            .child(self.top_bar(window, cx))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .child(self.sidebar(cx))
                    .child(div().flex_1().min_w_0().h_full().min_h_0().child(body)),
            )
            .child(self.status_bar());

        if let Some(toast) = self.toast.as_ref() {
            root = root.child(
                div()
                    .absolute()
                    .bottom(px(42.))
                    .left(px(0.))
                    .right(px(0.))
                    .flex()
                    .justify_center()
                    .child(
                        div()
                            .max_w(px(620.))
                            .px_3()
                            .py_2()
                            .rounded_md()
                            .bg(rgb(0x263346))
                            .text_xs()
                            .text_color(rgb(0xffffff))
                            .child(toast.text.clone()),
                    ),
            );
        }

        if self.join_dialog.is_some() {
            root = root.child(self.join_overlay(window, cx));
        }

        root
    }
}

impl DayzApp {
    /// Push a password stored in the join dialog into its input field once,
    /// when the dialog is opened with a preset value.
    fn sync_join_password(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(dialog) = self.join_dialog.as_ref() else {
            return;
        };
        let wanted = dialog.password.clone();
        let state = self.inputs.join_password.clone();
        let current = state.read(cx).value().to_string();
        if wanted != current {
            state.update(cx, |state, cx| state.set_value(wanted, window, cx));
        }
    }

    /// Blue navigation bar: brand, five tabs, the save shortcut and the
    /// window controls. The system title bar is hidden in `main.rs`, so this
    /// bar doubles as the custom title bar: its blank strips drag the window.
    fn top_bar(&mut self, window: &Window, cx: &mut Context<Self>) -> Div {
        let mut bar = row()
            .flex_none()
            .h(px(44.))
            .px_3()
            .gap_1()
            .bg(rgb(C_ACCENT))
            .child(
                row()
                    .gap_2()
                    .mr_3()
                    .pr_3()
                    .border_r_1()
                    .border_color(rgba(0xffffff45))
                    .window_control_area(WindowControlArea::Drag)
                    .on_mouse_down(MouseButton::Left, drag_window)
                    .child(
                        div()
                            .w(px(22.))
                            .h(px(22.))
                            .rounded_md()
                            .bg(rgb(0xffffff))
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_xs()
                            .font_weight(FontWeight::BOLD)
                            .text_color(rgb(C_ACCENT))
                            .child("DZ"),
                    )
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(0xffffff))
                            .child("DayZ 启动器"),
                    ),
            );

        for (index, (tab, label)) in Tab::ALL.iter().enumerate() {
            let tab = *tab;
            let active = self.tab == tab;
            let mut chip = div()
                .id(("top-tab", index))
                .h(px(28.))
                .px_3()
                .flex()
                .items_center()
                .rounded_md()
                .text_sm()
                .child(*label)
                .on_click(cx.listener(move |this, _: &ClickEvent, _w, cx| {
                    this.tab = tab;
                    this.nick_editing = false;
                    cx.notify();
                }));
            if active {
                chip = chip
                    .bg(rgba(0xffffff30))
                    .text_color(rgb(0xffffff))
                    .font_weight(FontWeight::SEMIBOLD);
            } else {
                chip = chip
                    .text_color(rgb(0xd9e8fc))
                    .hover(|style| style.bg(rgba(0xffffff1f)));
            }
            bar = bar.child(chip);
        }

        // The flexible strip between the tabs and the buttons drags the window.
        let mut tail = row().gap_2().h_full().child(
            div()
                .flex_1()
                .h_full()
                .window_control_area(WindowControlArea::Drag)
                .on_mouse_down(MouseButton::Left, drag_window),
        );
        if self.store.dirty {
            tail = tail.child(
                div()
                    .text_xs()
                    .text_color(rgb(0xffe7a3))
                    .child("有未保存的更改"),
            );
        }
        tail = tail.child(
            div()
                .id("top-save")
                .h(px(26.))
                .px_3()
                .flex()
                .items_center()
                .rounded_md()
                .bg(rgba(0xffffff26))
                .text_color(rgb(0xffffff))
                .text_xs()
                .child("保存设置")
                .hover(|style| style.bg(rgba(0xffffff45)))
                .on_click(cx.listener(|this, _: &ClickEvent, _w, cx| {
                    this.save_config();
                    cx.notify();
                })),
        );

        // Window controls, drawn here because the system title bar is hidden.
        let (maximize_label, maximize_glyph) = if window.is_maximized() {
            ("还原", "❐")
        } else {
            ("最大化", "□")
        };
        tail = tail
            .child(window_button(
                "win-min",
                "最小化",
                "—",
                false,
                cx.listener(|_, _: &ClickEvent, window, _cx| window.minimize_window()),
            ))
            .child(window_button(
                "win-max",
                maximize_label,
                maximize_glyph,
                false,
                cx.listener(|_, _: &ClickEvent, window, _cx| window.zoom_window()),
            ))
            .child(window_button(
                "win-close",
                "关闭",
                "✕",
                true,
                cx.listener(|_, _: &ClickEvent, window, _cx| window.remove_window()),
            ));

        bar.child(tail)
    }

    /// The 304px left column: player/config switch, account card, the big
    /// launch button, quick actions, the info list and the readiness line.
    fn sidebar(&mut self, cx: &mut Context<Self>) -> Div {
        let player = {
            let raw = self.store.config.player_name.trim();
            if raw.is_empty() {
                "幸存者".to_string()
            } else {
                raw.to_string()
            }
        };
        let initial = player
            .chars()
            .next()
            .map(|c| c.to_uppercase().collect::<String>())
            .unwrap_or_else(|| "S".to_string());
        let enabled = self.mods.enabled().len();
        let mod_total = self.mods.mods.len();
        let method = text::method_short(self.store.config.launch_method);
        let profile = {
            let raw = self.store.config.flags.profile_dir.trim();
            if raw.is_empty() {
                "默认".to_string()
            } else {
                raw.to_string()
            }
        };
        let game_path = self
            .install
            .as_ref()
            .map(|i| i.root.display().to_string())
            .unwrap_or_else(|| "未检测到".to_string());
        let size_text = match self.install.as_ref().map(|i| i.size_on_disk).filter(|s| *s > 0) {
            Some(size) => util::format_bytes(size),
            None => "—".to_string(),
        };
        let last_server = self.store.config.last_server.clone();
        let seg = self.sidebar_seg;
        let editing = self.nick_editing;

        let mut side = div()
            .flex()
            .flex_col()
            .flex_none()
            .w(px(304.))
            .h_full()
            .bg(rgb(C_PANEL))
            .border_r_1()
            .border_color(rgb(C_BORDER))
            .p_3()
            .gap_3();

        // ---- 玩家 / 配置 分段
        let mut seg_box = row().gap_1().w_full().bg(rgb(C_PANEL2)).rounded_md().p_1();
        for (index, (which, label)) in [
            (SidebarSeg::Player, "玩家"),
            (SidebarSeg::Config, "配置"),
        ]
        .iter()
        .enumerate()
        {
            let which = *which;
            let mut chip = div()
                .id(("side-seg", index))
                .flex_1()
                .h(px(26.))
                .flex()
                .items_center()
                .justify_center()
                .rounded_sm()
                .text_xs()
                .child(*label)
                .on_click(cx.listener(move |this, _: &ClickEvent, _w, cx| {
                    this.sidebar_seg = which;
                    this.nick_editing = false;
                    cx.notify();
                }));
            if seg == which {
                chip = chip
                    .bg(rgb(C_PANEL))
                    .text_color(rgb(C_ACCENT))
                    .font_weight(FontWeight::SEMIBOLD);
            } else {
                chip = chip.text_color(rgb(C_MUTED));
            }
            seg_box = seg_box.child(chip);
        }
        side = side.child(seg_box);

        // ---- 账号卡片
        let avatar = div()
            .w(px(36.))
            .h(px(36.))
            .flex_none()
            .rounded_full()
            .bg(rgb(C_ACCENT_SOFT))
            .border_1()
            .border_color(rgb(C_BORDER2))
            .flex()
            .items_center()
            .justify_center()
            .text_sm()
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(rgb(C_ACCENT))
            .child(initial);

        let mut account = col()
            .gap_2()
            .w_full()
            .p_3()
            .rounded_lg()
            .border_1()
            .border_color(rgb(C_BORDER))
            .bg(rgb(C_PANEL2));

        if seg == SidebarSeg::Player {
            let head = if editing {
                let input = self.inputs.player_name.clone();
                row()
                    .gap_1()
                    .w_full()
                    .child(div().flex_1().min_w_0().child(Input::new(&input)))
                    .child(
                        Button::new("nick-save")
                            .label("保存")
                            .compact()
                            .primary()
                            .on_click(cx.listener(
                                |this, _: &ClickEvent, window, cx| {
                                    let value = this
                                        .inputs
                                        .player_name
                                        .read(cx)
                                        .value()
                                        .trim()
                                        .to_string();
                                    if value.is_empty() {
                                        this.toast_error("昵称不能为空");
                                        cx.notify();
                                        return;
                                    }
                                    this.store.config.player_name = value.clone();
                                    this.store.mark_dirty();
                                    this.save_config();
                                    this.nick_editing = false;
                                    let state = this.inputs.player_name.clone();
                                    state.update(cx, |state, cx| {
                                        state.set_value(value, window, cx)
                                    });
                                    cx.notify();
                                },
                            )),
                    )
                    .child(
                        Button::new("nick-cancel")
                            .label("取消")
                            .compact()
                            .ghost()
                            .on_click(cx.listener(
                                |this, _: &ClickEvent, window, cx| {
                                    this.nick_editing = false;
                                    let restore = this.nick_backup.clone();
                                    this.store.config.player_name = restore.clone();
                                    let state = this.inputs.player_name.clone();
                                    state.update(cx, |state, cx| {
                                        state.set_value(restore, window, cx)
                                    });
                                    cx.notify();
                                },
                            )),
                    )
            } else {
                row()
                    .gap_1()
                    .w_full()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(player.clone()),
                    )
                    .child(
                        Button::new("nick-edit")
                            .label("编辑")
                            .compact()
                            .ghost()
                            .on_click(cx.listener(|this, _: &ClickEvent, _w, cx| {
                                this.nick_backup = this.store.config.player_name.clone();
                                this.nick_editing = true;
                                cx.notify();
                            })),
                    )
            };

            account = account
                .child(
                    row()
                        .items_start()
                        .gap_2()
                        .child(avatar)
                        .child(
                            col()
                                .flex_1()
                                .min_w_0()
                                .gap_1()
                                .child(head)
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(rgb(C_MUTED))
                                        .child("离线昵称 · 已就绪"),
                                ),
                        ),
                )
                .child(
                    row()
                        .gap_2()
                        .w_full()
                        .pt_2()
                        .border_t_1()
                        .border_color(rgb(C_BORDER))
                        .child(
                            col()
                                .flex_1()
                                .min_w_0()
                                .gap_1()
                                .child(
                                    div().text_xs().text_color(rgb(C_MUTED)).child("启动方式"),
                                )
                                .child(div().text_xs().child(method)),
                        )
                        .child(
                            col()
                                .flex_1()
                                .min_w_0()
                                .gap_1()
                                .child(
                                    div().text_xs().text_color(rgb(C_MUTED)).child("配置目录"),
                                )
                                .child(div().text_xs().truncate().child(profile.clone())),
                        ),
                );
        } else {
            account = account
                .child(
                    row()
                        .items_start()
                        .gap_2()
                        .child(avatar)
                        .child(
                            col()
                                .flex_1()
                                .min_w_0()
                                .gap_1()
                                .child(
                                    div()
                                        .text_sm()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .child("默认配置"),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(rgb(C_MUTED))
                                        .child("DayZ 启动配置"),
                                ),
                        ),
                )
                .child(
                    row()
                        .gap_2()
                        .w_full()
                        .pt_2()
                        .border_t_1()
                        .border_color(rgb(C_BORDER))
                        .child(
                            col()
                                .flex_1()
                                .min_w_0()
                                .gap_1()
                                .child(
                                    div().text_xs().text_color(rgb(C_MUTED)).child("玩家昵称"),
                                )
                                .child(div().text_xs().truncate().child(player.clone())),
                        )
                        .child(
                            col()
                                .flex_1()
                                .min_w_0()
                                .gap_1()
                                .child(div().text_xs().text_color(rgb(C_MUTED)).child("模组"))
                                .child(
                                    div()
                                        .text_xs()
                                        .child(format!("{enabled} 个已启用")),
                                ),
                        ),
                );
        }
        side = side.child(account);

        // ---- 主启动按钮
        side = side.child(
            div()
                .id("side-start")
                .w_full()
                .h(px(64.))
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap_1()
                .rounded_lg()
                .bg(rgb(C_ACCENT))
                .hover(|style| style.bg(rgb(C_ACCENT_DARK)))
                .on_click(cx.listener(|this, _: &ClickEvent, _w, cx| {
                    this.launch(None, String::new());
                    cx.notify();
                }))
                .child(
                    div()
                        .text_lg()
                        .font_weight(FontWeight::BOLD)
                        .text_color(rgb(0xffffff))
                        .child("启动游戏"),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(rgb(0xd7e7fc))
                        .child(format!("DayZ · {method} · {enabled} 个模组")),
                ),
        );

        // ---- 快捷按钮
        side = side.child(
            row()
                .gap_2()
                .w_full()
                .child(
                    div().flex_1().child(
                        Button::new("side-config")
                            .label("启动配置")
                            .on_click(cx.listener(|this, _: &ClickEvent, _w, cx| {
                                this.tab = Tab::Settings;
                                cx.notify();
                            })),
                    ),
                )
                .child(
                    div().flex_1().child(
                        Button::new("side-mods")
                            .label(format!("模组 {enabled}"))
                            .on_click(cx.listener(|this, _: &ClickEvent, _w, cx| {
                                this.tab = Tab::Mods;
                                cx.notify();
                            })),
                    ),
                ),
        );

        // ---- 信息列表
        let last_row: AnyElement = match &last_server {
            Some(addr) => {
                let addr = addr.clone();
                Button::new("side-last")
                    .label(addr.to_string())
                    .compact()
                    .link()
                    .on_click(cx.listener(move |this, _: &ClickEvent, _w, cx| {
                        this.request_join(addr.clone(), String::new());
                        cx.notify();
                    }))
                    .into_any_element()
            }
            None => div()
                .text_xs()
                .text_color(rgb(C_FAINT))
                .child("—")
                .into_any_element(),
        };

        side = side
            .child(div().h(px(1.)).w_full().bg(rgb(C_BORDER)))
            .child(
                col()
                    .gap_1()
                    .w_full()
                    .child(info_row("游戏路径", game_path))
                    .child(info_row("磁盘占用", size_text))
                    .child(info_row(
                        "模组状态",
                        format!("已启用 {enabled} 个 / 共 {mod_total} 个"),
                    ))
                    .child(
                        row()
                            .justify_between()
                            .gap_2()
                            .w_full()
                            .py_1()
                            .child(
                                div()
                                    .flex_none()
                                    .text_xs()
                                    .text_color(rgb(C_MUTED))
                                    .child("上次服务器"),
                            )
                            .child(last_row),
                    ),
            );

        // ---- 底部就绪行
        side = side.child(div().flex_1()).child(
            row()
                .justify_between()
                .w_full()
                .pt_2()
                .border_t_1()
                .border_color(rgb(C_BORDER))
                .child(
                    row()
                        .gap_1()
                        .child(div().w(px(6.)).h(px(6.)).rounded_full().bg(rgb(C_OK)))
                        .child(
                            div()
                                .text_xs()
                                .text_color(rgb(C_OK))
                                .child("启动就绪"),
                        ),
                )
                .child(
                    Button::new("side-save")
                        .label("保存设置")
                        .compact()
                        .ghost()
                        .on_click(cx.listener(|this, _: &ClickEvent, _w, cx| {
                            this.save_config();
                            this.toast_ok("设置已保存");
                            cx.notify();
                        })),
                ),
        );

        side
    }

    /// White status bar pinned to the bottom of the window.
    fn status_bar(&self) -> Div {
        let enabled = self.mods.enabled().len();
        let total = self.mods.mods.len();
        let saved = if self.store.dirty {
            "设置尚未保存".to_string()
        } else {
            format!(
                "设置已保存（{} 前）",
                util::format_duration(self.since_last_save().as_secs() as i64)
            )
        };

        let mut bar = row()
            .flex_none()
            .h(px(30.))
            .px_4()
            .gap_4()
            .bg(rgb(C_PANEL))
            .border_t_1()
            .border_color(rgb(C_BORDER))
            .text_xs()
            .text_color(rgb(C_MUTED))
            .child(div().child(format!("模组校验完成 · {enabled}/{total} 已启用")))
            .child(div().child(saved));

        if self.browser_busy {
            let progress = if self.browser_total > 0 {
                format!("正在测速 {} / {}", self.browser_done, self.browser_total)
            } else {
                "正在请求服务器列表…".to_string()
            };
            bar = bar.child(div().text_color(rgb(C_WARN)).child(progress));
        }

        bar.child(div().flex_1())
            .child(
                row()
                    .gap_1()
                    .child(div().w(px(6.)).h(px(6.)).rounded_full().bg(rgb(C_OK)))
                    .child(div().text_color(rgb(C_OK)).child("就绪")),
            )
            .child(div().child(concat!("v", env!("CARGO_PKG_VERSION"))))
    }

    /// The modal «加入服务器» dialog: the server's required Workshop mods and
    /// their local install state, checked before DayZ is started.
    fn join_overlay(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> Div {
        let dialog = self.join_dialog.as_ref().expect("checked by caller");
        let addr = dialog.addr.clone();
        let list = self.server_mods(&addr);
        let rules_known = self.server_rules(&addr).is_some();
        let loading = !rules_known && self.details_busy;
        let name = self.server_name(&addr);
        let installing = self.mod_download_busy.is_some();
        let meta_busy = self.mod_meta_busy.is_some();
        let filter = self.mod_filter.trim().to_lowercase();
        let log = self.mod_download_log.clone();
        let meta_error = self.mod_meta_error.clone();
        let needs_password = self
            .details
            .as_ref()
            .filter(|d| d.addr == addr)
            .map(|d| d.password)
            .or_else(|| {
                self.servers
                    .iter()
                    .find(|s| s.addr == addr)
                    .map(|s| s.password)
            })
            .unwrap_or(false);

        let mut body = col().gap_2().flex_1().min_h_0();

        if loading {
            body = body.child(row().gap_2().child(dim("正在读取服务器的模组列表…")));
        } else if !rules_known {
            body = body
                .child(
                    div()
                        .text_sm()
                        .text_color(rgb(C_WARN))
                        .child("这台服务器没有公布模组列表，无法在本地核对安装状态。"),
                )
                .child(hint(
                    "社区 API 没有收录它，它也没有响应 A2S_RULES。仍可尝试加入，但若服务器装了模组，可能会在连接时被踢出。",
                ));
        } else if list.is_empty() {
            body = body.child(
                div()
                    .text_sm()
                    .text_color(rgb(C_OK))
                    .child("原版服务器，无需任何创意工坊模组，可以直接加入。"),
            );
        } else {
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
                ("模组未齐，补齐后才能加入".to_string(), C_WARN)
            } else if outdated > 0 {
                (format!("模组齐全，但有 {outdated} 个可更新"), C_WARN)
            } else {
                ("全部就绪，可以加入".to_string(), C_OK)
            };

            body = body.child(
                row()
                    .justify_between()
                    .gap_2()
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(summary),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgb(ready_color))
                            .child(ready_text),
                    ),
            );
            if meta_busy {
                body = body.child(dim("正在读取工坊信息…"));
            }

            let state_input = self.inputs.mod_filter.clone();
            body = body.child(row().gap_2().child(div().w(px(220.)).child(Input::new(&state_input))))
                .child(dim("用上方输入框按名称筛选下面的模组列表"));

            let mut table = col()
                .id("join-mods")
                .max_h(px(300.))
                .overflow_y_scroll()
                .gap_1()
                .child(
                    row()
                        .gap_3()
                        .px_2()
                        .text_xs()
                        .text_color(rgb(C_FAINT))
                        .child(div().w(px(52.)).child("状态"))
                        .child(div().flex_1().child("模组"))
                        .child(div().w(px(96.)).child("工坊 ID"))
                        .child(div().w(px(68.)).child("大小"))
                        .child(div().w(px(48.)).child("")),
                );

            for module in list.mods.iter() {
                if !filter.is_empty() && !module.name.to_lowercase().contains(&filter) {
                    continue;
                }
                let (badge, color) = if module.needs_update() {
                    ("需更新", C_WARN)
                } else {
                    match module.state {
                        ModState::Installed => ("已安装", C_OK),
                        ModState::Disabled => ("已停用", C_WARN),
                        ModState::Missing => ("缺失", C_ERR),
                    }
                };
                let url = module.workshop_url();
                let size = if module.size > 0 {
                    util::format_bytes(module.size)
                } else {
                    "—".to_string()
                };
                table = table.child(
                    row()
                        .gap_3()
                        .px_2()
                        .py_1()
                        .rounded_sm()
                        .hover(|s| s.bg(rgb(C_PANEL2)))
                        .child(
                            div()
                                .w(px(52.))
                                .text_xs()
                                .text_color(rgb(color))
                                .child(badge),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .text_sm()
                                .child(util::truncate_chars(&module.name, 34)),
                        )
                        .child(
                            div()
                                .w(px(96.))
                                .text_xs()
                                .text_color(rgb(C_FAINT))
                                .child(module.id.to_string()),
                        )
                        .child(
                            div()
                                .w(px(68.))
                                .text_xs()
                                .text_color(rgb(C_MUTED))
                                .child(size),
                        )
                        .child(
                            Button::new(SharedString::from(format!("join-ws-{}", module.id)))
                                .label("工坊")
                                .compact()
                                .ghost()
                                .on_click(cx.listener(move |this, _: &ClickEvent, _w, cx| {
                                    if let Err(err) = dayz_core::launch::open_external(&url.clone()) {
                                        this.toast_error(format!("无法打开创意工坊页面：{err}"));
                                        cx.notify();
                                    }
                                })),
                        ),
                );
            }
            body = body.child(table);

            if !list.is_ready() {
                body = body.child(hint(
                    "「下载缺失模组」会通过 Steamworks SDK 让本机 Steam 客户端订阅并下载这些模组，效果等同于在 Steam 里点「订阅」；下载完成后会自动重新扫描。",
                ));
            }
            if outdated > 0 {
                body = body.child(
                    div()
                        .text_xs()
                        .text_color(rgb(C_WARN))
                        .child(format!(
                            "有 {outdated} 个模组的本地版本比创意工坊旧：点「更新模组」后由本机 Steam 客户端重新拉取这些条目（等同于在 Steam 里等待更新完成），结束后会自动重新扫描。"
                        )),
                );
            }
        }

        if let Some(log) = &log {
            body = body.child(
                div()
                    .text_xs()
                    .text_color(rgb(C_MUTED))
                    .child(util::truncate_chars(log, 300)),
            );
        }
        if let Some(err) = &meta_error {
            body = body.child(
                div()
                    .text_xs()
                    .text_color(rgb(C_ERR))
                    .child(format!("工坊信息读取失败：{err}")),
            );
        }
        if installing {
            let text = match self.mod_download_progress {
                Some((ready, total)) => format!("Steam 正在下载模组…（已就绪 {ready} / {total}）"),
                None => "Steam 正在下载模组…".to_string(),
            };
            body = body.child(dim(text));
        }

        if needs_password {
            let input = self.inputs.join_password.clone();
            body = body.child(
                row()
                    .gap_2()
                    .child(div().w(px(88.)).child("服务器密码"))
                    .child(div().w(px(220.)).child(Input::new(&input))),
            );
        }

        // ------------------------------------------------------------ footer
        // 设计稿 v2：模组齐了就是「进入游戏」，还有缺失或过期模组时是
        // 「更新模组（N）」，由本机 Steam 客户端补齐后自动变成「进入游戏」。
        let to_download = list.to_download();
        let to_update = list.to_update();
        let mut pending: Vec<u64> = to_download.clone();
        pending.extend(to_update.iter().copied());
        pending.sort_unstable();
        pending.dedup();
        let pending_count = pending.len();
        let update_label = if pending_count > 0 {
            format!("更新模组（{pending_count}）")
        } else {
            "进入游戏".to_string()
        };

        let join_addr = addr.clone();
        let pending_click = pending.clone();
        let primary = if pending_count > 0 {
            Button::new("join-update")
                .label(update_label)
                .primary()
                .on_click(cx.listener(move |this, _: &ClickEvent, _w, cx| {
                    if installing || pending_click.is_empty() {
                        return;
                    }
                    this.download_server_mods(pending_click.clone());
                    cx.notify();
                }))
        } else {
            Button::new("join-go")
                .label(update_label)
                .primary()
                .on_click(cx.listener(move |this, _: &ClickEvent, _w, cx| {
                    let allowed = this
                        .join_dialog
                        .as_ref()
                        .map(|d| d.addr == join_addr)
                        .unwrap_or(false);
                    if !allowed {
                        return;
                    }
                    let password = this
                        .join_dialog
                        .as_ref()
                        .map(|d| d.password.clone())
                        .unwrap_or_default();
                    let list = this.server_mods(&join_addr);
                    if !list.is_ready() {
                        this.toast_error("请先补齐或启用缺失的模组");
                        cx.notify();
                        return;
                    }
                    if this.install.is_none() {
                        this.toast_error("没有找到 DayZ 安装目录，请先在「设置」里指定");
                        cx.notify();
                        return;
                    }
                    this.join_dialog = None;
                    this.launch(Some(join_addr.clone()), password);
                    cx.notify();
                }))
        };

        let hint_text = if installing {
            "Steam 正在下载模组，完成后按钮会变成「进入游戏」".to_string()
        } else if pending_count > 0 {
            "更新完成后即可进入游戏".to_string()
        } else {
            "模组已就绪，可以直接进入游戏".to_string()
        };
        let footer = row()
            .gap_2()
            .flex_none()
            .child(div().flex_1().child(dim(hint_text)))
            .child(
                Button::new("join-cancel")
                    .label("取消")
                    .on_click(cx.listener(|this, _: &ClickEvent, _w, cx| {
                        this.join_dialog = None;
                        cx.notify();
                    })),
            )
            .child(primary);

        let mut secondary = row().gap_2().flex_none().child(
            Button::new("join-rescan")
                .label("重新扫描模组")
                .compact()
                .ghost()
                .on_click(cx.listener(|this, _: &ClickEvent, _w, cx| {
                    if this.mod_download_busy.is_some() {
                        return;
                    }
                    this.rescan_mods();
                    cx.notify();
                })),
        );
        if rules_known && !list.is_empty() {
            secondary = secondary.child(
                Button::new("join-meta")
                    .label("刷新工坊信息")
                    .compact()
                    .ghost()
                    .on_click(cx.listener(|this, _: &ClickEvent, _w, cx| {
                        if this.mod_meta_busy.is_some() {
                            return;
                        }
                        this.mod_meta_error = None;
                        this.fetch_mod_meta();
                        cx.notify();
                    })),
            );
        }

        let dialog_card = col()
            .w(px(720.))
            .max_w(px(920.))
            .gap_2()
            .p_4()
            .bg(rgb(C_PANEL))
            .border_1()
            .border_color(rgb(C_BORDER))
            .rounded_lg()
            .child(
                row()
                    .justify_between()
                    .gap_3()
                    .child(
                        col().gap_1().child(
                            div()
                                .text_lg()
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(util::truncate_chars(&name, 46)),
                        ).child(
                            div()
                                .text_xs()
                                .text_color(rgb(C_FAINT))
                                .child(addr.to_string()),
                        ),
                    )
                    .child(
                        Button::new("join-close")
                            .label("关闭")
                            .ghost()
                            .on_click(cx.listener(|this, _: &ClickEvent, _w, cx| {
                                this.join_dialog = None;
                                cx.notify();
                            })),
                    ),
            )
            .child(div().h(px(1.)).w_full().bg(rgb(C_BORDER)))
            .child(body)
            .child(div().h(px(1.)).w_full().bg(rgb(C_BORDER)))
            .child(footer)
            .child(secondary);

        // Dim the rest of the window and swallow clicks behind the dialog.
        div()
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .bg(rgba(0x00000099))
            .occlude()
            .child(dialog_card)
    }
}

/// Inline `rgba` helper for the dimming layer (0xRRGGBBAA).
fn rgba(hex: u32) -> Rgba {
    let r = ((hex >> 24) & 0xff) as f32 / 255.0;
    let g = ((hex >> 16) & 0xff) as f32 / 255.0;
    let b = ((hex >> 8) & 0xff) as f32 / 255.0;
    let a = (hex & 0xff) as f32 / 255.0;
    Rgba { r, g, b, a }
}
