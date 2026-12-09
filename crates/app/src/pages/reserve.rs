//! 準備金月數選擇器。投資頁（再平衡）和收支頁（可動用現金）共用。
//!
//! 月數本身存在 `AmoApp`，兩頁都借用同一個值：在投資頁改成 6，切到收支頁看到的也是 6。
//! 試算見 [`crate::data::Loaded::reserve`]。

use amo_core::cashflow::RESERVE_MONTH_OPTIONS;
use eframe::egui;

/// 一排「N 個月」的按鈕，點了就改 `months`。
///
/// `months: &mut u32` 是可變借用：改的是 `AmoApp` 裡的那個值，不是一份複製品。
pub fn picker(ui: &mut egui::Ui, months: &mut u32) {
    ui.horizontal(|ui| {
        ui.label("準備金");
        for option in RESERVE_MONTH_OPTIONS {
            ui.selectable_value(months, option, format!("{option} 個月"));
        }
    });
}
