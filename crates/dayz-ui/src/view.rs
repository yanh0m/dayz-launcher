//! Window chrome drawn with GPUI Kit: the top tab bar, the status bar, the
//! toast and the «加入服务器» overlay.
//!
//! Every tab lives in its own module (`panels` and `servers`) and returns an
//! `AnyElement`; this file only arranges them and owns the shared palette.

use dayz_core::modlist::ModState;
use dayz_core::util;

use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::input::Input;
use gpui_kit::prelude::*;
use gpui_kit::*;

use crate::app::{DayzApp, Tab};
use crate::panels;
use crate::servers;

// ------------------------------------------------------------------ palette
//
// The launcher keeps its own dark palette instead of the component theme so
// the look stays identical on every platform.

pub(crate) const C_BG: u32 = 0x131519;
pub(crate) const C_PANEL: u32 = 0x1a1d23;
pub(crate) const C_PANEL2: u32 = 0x222630;
pub(crate) const C_BORDER: u32 = 0x2c313c;
pub(crate) const C_TEXT: u32 = 0xe6e9ef;
pub(crate) const C_MUTED: u32 = 0x8b94a5;
pub(crate) const C_FAINT: u32 = 0x6b7383;
pub(crate) const C_ACCENT: u32 = 0x4c8dff;
pub(crate) const C_OK: u32 = 0x5cd67a;
pub(crate) const C_WARN: u32 = 0xe8b25c;
pub(crate) const C_ERR: u32 = 0xf07178;
pub(crate) const C_SELECTED: u32 = 0x24344d;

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
            Tab::Parameters => panels::parameters(self, cx),
            Tab::News => panels::news(self, cx),
            Tab::Settings => panels::settings(self, cx),
        };

        let mut root = col()
            .relative()
            .size_full()
            .bg(rgb(C_BG))
            .text_color(rgb(C_TEXT))
            .text_sm()
            .child(self.top_bar(cx))
            .child(div().flex_1().min_h_0().w_full().child(body))
            .child(self.status_bar());

        if let Some(toast) = self.toast.as_ref() {
            let color = if toast.error { C_ERR } else { C_OK };
            root = root.child(
                div()
                    .absolute()
                    .bottom(px(40.))
                    .right(px(16.))
                    .max_w(px(560.))
                    .px_3()
                    .py_2()
                    .rounded_md()
                    .bg(rgb(C_PANEL2))
                    .border_1()
                    .border_color(rgb(color))
                    .text_sm()
                    .text_color(rgb(C_TEXT))
                    .child(toast.text.clone()),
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

    fn top_bar(&mut self, cx: &mut Context<Self>) -> Div {
        let mut bar = row()
            .flex_none()
            .h(px(54.))
            .px_4()
            .gap_1()
            .bg(rgb(C_PANEL))
            .border_b_1()
            .border_color(rgb(C_BORDER))
            .child(
                row()
                    .gap_2()
                    .mr_6()
                    .child(
                        div()
                            .text_xl()
                            .font_weight(FontWeight::BOLD)
                            .text_color(rgb(C_ACCENT))
                            .child("DAYZ"),
                    )
                    .child(dim("启动器")),
            );

        for (index, (tab, label)) in Tab::ALL.iter().enumerate() {
            let tab = *tab;
            let button = Button::new(("tab", index)).label(*label);
            let button = if self.tab == tab {
                button.primary()
            } else {
                button.ghost()
            };
            bar = bar.child(button.on_click(cx.listener(
                move |this, _: &ClickEvent, _window, cx| {
                    this.tab = tab;
                    cx.notify();
                },
            )));
        }

        let player = if self.store.config.player_name.trim().is_empty() {
            "幸存者".to_string()
        } else {
            self.store.config.player_name.clone()
        };

        let mut tail = row().gap_3().child(div().flex_1());
        if self.store.dirty {
            tail = tail.child(
                div()
                    .text_xs()
                    .text_color(rgb(C_WARN))
                    .child("有未保存的更改"),
            );
        }
        tail = tail
            .child(dim(format!("玩家：{player}")))
            .child(
                Button::new("top-save")
                    .label("保存设置")
                    .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                        this.save_config();
                        cx.notify();
                    })),
            );

        bar.child(tail)
    }

    fn status_bar(&self) -> Div {
        let game = match &self.install {
            Some(install) => format!("DayZ：{}", install.root.display()),
            None => "未检测到 DayZ".to_string(),
        };
        let mods = format!(
            "模组 {} 个 · 占用 {} · 已启用 {} 个",
            self.mods.mods.len(),
            util::format_bytes(self.mods.total_size()),
            self.mods.enabled().len()
        );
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
            .h(px(28.))
            .px_4()
            .gap_4()
            .bg(rgb(C_PANEL))
            .border_t_1()
            .border_color(rgb(C_BORDER))
            .text_xs()
            .text_color(rgb(C_MUTED))
            .child(div().child(game))
            .child(div().child(mods))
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
            .child(dim(concat!("v", env!("CARGO_PKG_VERSION"))))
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
        let installs_found = self.install.is_some();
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
                    .text_color(rgb(0xd2c896))
                    .child(util::truncate_chars(log, 300)),
            );
        }
        if let Some(err) = &meta_error {
            body = body.child(
                div()
                    .text_xs()
                    .text_color(rgb(0xe6a078))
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
        let to_download = list.to_download();
        let to_update = list.to_update();
        let can_join = list.is_ready() && installs_found;
        let can_download = !to_download.is_empty() && !installing;
        let can_update = !to_update.is_empty() && !installing;
        let can_meta = !meta_busy && rules_known && !list.is_empty();

        let download_label = if to_download.is_empty() {
            "下载缺失模组".to_string()
        } else {
            format!("下载缺失模组（{}）", to_download.len())
        };
        let update_label = if to_update.is_empty() {
            "更新模组".to_string()
        } else {
            format!("更新模组（{}）", to_update.len())
        };

        let join_addr = addr.clone();
        let mut footer = row().gap_2().flex_none().child(
            Button::new("join-go")
                .label("加入服务器")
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
                })),
        );

        let to_download_click = to_download.clone();
        footer = footer.child(
            Button::new("join-download")
                .label(download_label)
                .on_click(cx.listener(move |this, _: &ClickEvent, _w, cx| {
                    let ids = to_download_click.clone();
                    if ids.is_empty() {
                        return;
                    }
                    if this.mod_download_busy.is_some() {
                        return;
                    }
                    this.download_server_mods(ids);
                    cx.notify();
                })),
        );

        let to_update_click = to_update.clone();
        footer = footer.child(
            Button::new("join-update")
                .label(update_label)
                .on_click(cx.listener(move |this, _: &ClickEvent, _w, cx| {
                    let ids = to_update_click.clone();
                    if ids.is_empty() {
                        return;
                    }
                    if this.mod_download_busy.is_some() {
                        return;
                    }
                    this.download_server_mods(ids);
                    cx.notify();
                })),
        );

        let _ = (can_join, can_download, can_update, can_meta);

        footer = footer.child(div().flex_1()).child(
            Button::new("join-cancel")
                .label("取消")
                .on_click(cx.listener(|this, _: &ClickEvent, _w, cx| {
                    this.join_dialog = None;
                    cx.notify();
                })),
        );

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
