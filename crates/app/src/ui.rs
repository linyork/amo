//! 跨頁共用的 UI 基礎：外觀、版面規則、數字格式、共用元件。≈ Laravel 的 Blade components＋CSS。
//!
//! | 子模組 | 負責 |
//! |---|---|
//! | [`theme`] | 顏色（亮／暗兩套）、間距、字級、漲紅跌綠 |
//! | [`fonts`] | 嵌入 Noto Sans TC，讓中文能顯示 |
//! | [`layout`] | RWD：依視窗寬度決定版面等級、卡片一排幾張 |
//! | [`format`] | 金額、百分比、月數的文字格式；隱藏金額／展示模式 |
//! | [`widgets`] | 卡片、表格、開關、數字卡片列等共用元件（`UiExt`） |
//! | [`chart`] | 走勢圖共用的座標軸與滑鼠提示 |
//!
//! 這一層不知道任何頁面，也不讀資料；`pages` 用它來畫。

pub mod chart;
pub mod fonts;
pub mod format;
pub mod layout;
pub mod theme;
pub mod widgets;

use eframe::egui;

/// 啟動時設定一次：字型和外觀。app 和預覽截圖都要呼叫，畫面才會一樣。
pub fn install(ctx: &egui::Context) {
    fonts::install_cjk_font(ctx);
    theme::install(ctx);
}
