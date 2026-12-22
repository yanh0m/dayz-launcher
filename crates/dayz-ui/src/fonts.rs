//! Runtime CJK font loading.
//!
//! `egui`'s bundled fonts (Ubuntu-Light, Hack, NotoEmoji) contain no CJK
//! glyphs, so a Chinese interface would render as tofu boxes. Instead of
//! vendoring a multi-megabyte font into the repository we look for a system
//! font at startup and register it as a *fallback*: Latin text keeps the
//! crisp bundled font, Chinese characters come from the system font.
//!
//! The search is best effort. When nothing is found the UI still runs (the
//! status bar reports the problem) which matters on minimal server images.

/// One font file candidate. `index` selects a face inside a `.ttc` collection.
struct Candidate {
    path: &'static str,
    index: u32,
}

/// Families worth trying, in order. Windows and macOS paths come first on
/// their own platforms; the Linux paths cover what distributions actually
/// ship (Noto CJK, WenQuanYi, Droid fallback).
const CANDIDATES: &[Candidate] = &[
    // ---- Windows
    Candidate {
        path: "C:\\Windows\\Fonts\\msyh.ttc",
        index: 0,
    },
    Candidate {
        path: "C:\\Windows\\Fonts\\msyh.ttf",
        index: 0,
    },
    Candidate {
        path: "C:\\Windows\\Fonts\\msyhl.ttc",
        index: 0,
    },
    Candidate {
        path: "C:\\Windows\\Fonts\\simhei.ttf",
        index: 0,
    },
    Candidate {
        path: "C:\\Windows\\Fonts\\simsun.ttc",
        index: 0,
    },
    Candidate {
        path: "C:\\Windows\\Fonts\\Deng.ttf",
        index: 0,
    },
    // ---- macOS
    Candidate {
        path: "/System/Library/Fonts/PingFang.ttc",
        index: 0,
    },
    Candidate {
        path: "/System/Library/Fonts/STHeiti Light.ttc",
        index: 0,
    },
    Candidate {
        path: "/Library/Fonts/Arial Unicode.ttf",
        index: 0,
    },
    // ---- Linux (Noto Sans CJK: 0=JP 1=KR 2=SC 3=TC 4=HK)
    Candidate {
        path: "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
        index: 2,
    },
    Candidate {
        path: "/usr/share/fonts/truetype/noto/NotoSansCJK-Regular.ttc",
        index: 2,
    },
    Candidate {
        path: "/usr/share/fonts/google-noto-cjk/NotoSansCJK-Regular.ttc",
        index: 2,
    },
    Candidate {
        path: "/usr/share/fonts/noto-cjk/NotoSansCJK-Regular.ttc",
        index: 2,
    },
    Candidate {
        path: "/usr/share/fonts/truetype/wqy/wqy-microhei.ttc",
        index: 0,
    },
    Candidate {
        path: "/usr/share/fonts/truetype/wqy/wqy-zenhei.ttc",
        index: 0,
    },
    Candidate {
        path: "/usr/share/fonts/truetype/droid/DroidSansFallbackFull.ttf",
        index: 0,
    },
    Candidate {
        path: "/usr/share/fonts/truetype/arphic/uming.ttc",
        index: 0,
    },
];

/// Font family name registered with egui.
pub const FAMILY_NAME: &str = "cjk-fallback";

/// Where the loaded font came from, for the status bar / diagnostics.
#[derive(Clone, Debug, Default)]
pub struct LoadedFont {
    pub path: String,
    pub index: u32,
}

/// Install a CJK fallback into `ctx`. Returns `None` when no system font was
/// found, in which case the caller should tell the user in plain terms.
pub fn install(ctx: &egui::Context) -> Option<LoadedFont> {
    // An explicit override wins, e.g. DAYZ_LAUNCHER_FONT="D:\\fonts\\my.ttf:0".
    let mut chosen: Option<(String, u32, Vec<u8>)> = None;
    if let Ok(raw) = std::env::var("DAYZ_LAUNCHER_FONT") {
        let raw = raw.trim();
        if !raw.is_empty() {
            let (path, index) = match raw.rsplit_once(':') {
                Some((path, index)) if index.chars().all(|c| c.is_ascii_digit()) => (
                    path.to_string(),
                    index.parse::<u32>().unwrap_or(0),
                ),
                _ => (raw.to_string(), 0),
            };
            if let Ok(bytes) = std::fs::read(&path) {
                chosen = Some((path, index, bytes));
            }
        }
    }
    if chosen.is_none() {
        for candidate in CANDIDATES {
            if let Ok(bytes) = std::fs::read(candidate.path) {
                chosen = Some((candidate.path.to_string(), candidate.index, bytes));
                break;
            }
        }
    }
    let (path, index, bytes) = chosen?;

    let mut fonts = egui::FontDefinitions::default();
    let mut data = egui::FontData::from_owned(bytes);
    data.index = index;
    fonts
        .font_data
        .insert(FAMILY_NAME.to_owned(), data);

    // Fallback only: appended last so Latin text keeps the bundled font.
    for family in [egui::FontFamily::Proportional, egui::FontFamily::Monospace] {
        fonts
            .families
            .entry(family)
            .or_default()
            .push(FAMILY_NAME.to_owned());
    }
    ctx.set_fonts(fonts);

    Some(LoadedFont { path, index })
}