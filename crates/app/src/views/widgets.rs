//! 幾個頁面共用的小元件。

use eframe::egui::{self, Align, Layout};

/// 數字靠右對齊的格子（放在 `Grid` 裡用）。
pub fn number_cell(ui: &mut egui::Ui, text: impl Into<egui::WidgetText>) {
    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
        ui.label(text);
    });
}
