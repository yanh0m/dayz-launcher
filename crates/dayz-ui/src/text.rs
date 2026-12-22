//! Chinese display labels for the enums that `dayz-core` also serialises.
//!
//! The core crates keep English `label()` strings because they are used by the
//! CLI and, for serde-backed enums, because old config files must keep parsing.
//! The window translates them here so the UI is Chinese end to end.

use dayz_core::launch::LaunchMethod;
use dayz_core::mods::{ModPlan, ModSource};
use dayz_core::server::{Perspective, SortKey};
use dayz_core::webapi::ServerSource;

pub fn method(method: LaunchMethod) -> &'static str {
    match method {
        LaunchMethod::Steam => "通过 Steam 启动（推荐）",
        LaunchMethod::Direct => "直接运行游戏程序",
    }
}

/// Short form for the summary grids.
pub fn method_short(method: LaunchMethod) -> &'static str {
    match method {
        LaunchMethod::Steam => "Steam",
        LaunchMethod::Direct => "直接运行",
    }
}

pub fn source(source: ServerSource) -> &'static str {
    match source {
        ServerSource::WebApi => "Steam Web API",
        ServerSource::Master => "主服务器（UDP）",
        ServerSource::Auto => "先用 Web API，失败再回退主服务器",
        ServerSource::Dzsa => "DayZ SA Launcher 社区 API（无需密钥，含模组列表）",
    }
}

pub fn sort(key: SortKey) -> &'static str {
    match key {
        SortKey::Players => "在线人数",
        SortKey::Ping => "延迟",
        SortKey::Name => "名称",
        SortKey::Map => "地图",
        SortKey::Mods => "模组数量",
    }
}

pub fn perspective(perspective: Perspective) -> &'static str {
    match perspective {
        Perspective::First => "第一人称",
        Perspective::Third => "第三人称",
        Perspective::Unknown => "未知",
    }
}

/// Compact tag used inside the server table.
pub fn perspective_tag(perspective: Perspective) -> &'static str {
    match perspective {
        Perspective::First => "1PP",
        Perspective::Third => "3PP",
        Perspective::Unknown => "—",
    }
}

/// Mod source shown in the mod list. The list only contains Steam Workshop
/// mods, so `创意工坊` is the label users actually see; `!Workshop` copies
/// render nothing and loose `@mods` are not listed at all.
pub fn mod_source(source: ModSource) -> &'static str {
    match source {
        ModSource::Workshop => "创意工坊",
        ModSource::GameFolder => "",
        ModSource::Local => "本地",
    }
}

/// Localised replacement for [`ModPlan::summary`].
pub fn plan_summary(plan: &ModPlan) -> String {
    if plan.unknown {
        return "服务器未公布模组列表".to_string();
    }
    if plan.required.is_empty() {
        return "原版服务器，无需模组".to_string();
    }
    format!(
        "需要 {} 个 · 已安装 {} · 缺少 {} · 已禁用 {}",
        plan.required.len(),
        plan.installed.len(),
        plan.missing.len(),
        plan.disabled.len()
    )
}