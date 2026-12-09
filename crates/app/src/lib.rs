//! 資產管理總覽：桌面 app（eframe／egui）。
//!
//! 三個 crate 的分工（依賴方向 app → sheets → core）：
//!
//! | crate | 角色 | ≈ Laravel |
//! |---|---|---|
//! | `amo-core` | 純計算，沒有任何 I/O | Model＋Service |
//! | `amo-sheets` | 讀 Google 試算表，轉成 core 的資料 | Repository／API client |
//! | `amo`（這個） | 狀態管理與畫面 | Controller＋View |
//!
//! 這個 crate 裡面再分成：
//!
//! | 模組 | 負責 |
//! |---|---|
//! | `app` | `AmoApp`：狀態、狀態轉換、外框畫面 |
//! | `data` | 背景抓取、本機快取、資料進來時先算好的衍生值 |
//! | `pages` | 各頁畫面 |
//! | `ui` | 跨頁共用的外觀、版面、格式、元件 |
//! | `tab` | 三個分頁 |
//!
//! `main.rs` 只呼叫 [`run`]。拆成 lib＋bin 是為了讓 `tests/` 的整合測試（預覽截圖）
//! 能 `use amo::…`：整合測試只看得到 lib，看不到 bin。

mod app;
mod data;
mod pages;
mod tab;
mod ui;

use eframe::egui;

pub use app::AmoApp;
pub use data::Loaded;
pub use tab::Tab;
pub use ui::install as install_style;

/// 開視窗、跑 app，直到使用者關掉視窗。
pub fn run() -> eframe::Result {
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("資產管理總覽")
        // eframe 用 app_id 決定記憶檔（深色模式、視窗大小）的資料夾：
        // Windows 是 %APPDATA%\amo\data，和 config.toml 在同一個 amo 資料夾底下
        .with_app_id("amo")
        // 再窄的話表格和卡片都擠不下了
        .with_min_inner_size([480.0, 480.0])
        .with_inner_size([1200.0, 800.0]);
    if let Some(icon) = ui::window_icon() {
        viewport = viewport.with_icon(icon);
    }
    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    eframe::run_native(
        "資產管理總覽",
        options,
        Box::new(|cc| Ok(Box::new(AmoApp::new(cc)))),
    )
}
