//! 跨頁共用的 UI 基礎：外觀、版面規則、數字格式、共用元件。≈ Laravel 的 Blade components＋CSS。
//!
//! | 子模組 | 負責 |
//! |---|---|
//! | `theme` | 顏色（亮／暗兩套）、間距、字級、漲紅跌綠 |
//! | `fonts` | 嵌入 Noto Sans TC，讓中文能顯示 |
//! | `layout` | RWD：依視窗寬度決定版面等級、卡片一排幾張 |
//! | `format` | 金額、百分比、月數的文字格式；隱藏金額／展示模式 |
//! | `widgets` | 卡片、表格、開關、數字卡片列等共用元件（`UiExt`） |
//! | `chart` | 走勢圖共用的座標軸與滑鼠提示 |
//!
//! 這一層不知道任何頁面，也不讀資料；`pages` 用它來畫。

pub mod chart;
pub mod fonts;
pub mod format;
pub mod layout;
pub mod theme;
pub mod widgets;

use eframe::egui;

/// 視窗左上角與工作列的圖標。圖檔在編譯時嵌進執行檔（`include_bytes!`），不用另外帶檔案。
///
/// 解碼失敗就回傳 `None`，用 eframe 預設的圖標，不讓 app 因為圖標開不起來。
/// （測試保證內嵌的檔案解得開，實際上不會發生。）
pub fn window_icon() -> Option<egui::IconData> {
    const PNG: &[u8] = include_bytes!("../../../assets/icon/amo-256.png");
    eframe::icon_data::from_png_bytes(PNG).ok()
}

/// 啟動時設定一次：字型和外觀。app 和預覽截圖都要呼叫，畫面才會一樣。
pub fn install(ctx: &egui::Context) {
    fonts::install_cjk_font(ctx);
    theme::install(ctx);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_window_icon_decodes() {
        let icon = window_icon().expect("內嵌的 amo-256.png 應該解得開");
        assert_eq!((icon.width, icon.height), (256, 256));
    }
}
