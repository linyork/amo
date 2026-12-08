//! 準備金月數選擇器。投資頁（再平衡）和收支頁（可動用現金）共用同一個值，
//! 值本身放在 `AmoApp`，這裡只負責畫按鈕、改那個值。

use amo_core::cashflow::{RESERVE_MONTH_OPTIONS, Reserve, reserve};
use eframe::egui;

use crate::derived::Loaded;

/// `months: &mut u32`：借用 `AmoApp` 裡的那一個值來改，不是複製一份。
/// 所以在投資頁改成 6，切到收支頁看到的也是 6。
pub fn picker(ui: &mut egui::Ui, months: &mut u32) {
    ui.horizontal(|ui| {
        ui.label("準備金");
        for option in RESERVE_MONTH_OPTIONS {
            ui.selectable_value(months, option, format!("{option} 個月"));
        }
    });
}

/// 用目前的月數算準備金與可動用現金。
pub fn compute(loaded: &Loaded, months: u32) -> Reserve {
    reserve(
        loaded.data.portfolio.summary.cash_total,
        loaded.derived.spending.avg_12,
        months,
    )
}
