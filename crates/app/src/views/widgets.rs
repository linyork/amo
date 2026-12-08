//! 幾個頁面共用的小元件。

use eframe::egui::{self, Align, Layout};

/// 數字靠右對齊的格子（放在 `Grid` 裡用）。
pub fn number_cell(ui: &mut egui::Ui, text: impl Into<egui::WidgetText>) {
    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
        ui.label(text);
    });
}

/// 一張 KPI 卡片：標題、大數字，下面一行附註由呼叫端用閉包決定怎麼畫。
///
/// `impl FnOnce(&mut egui::Ui)`：「任何吃一個 `&mut Ui`、只會被呼叫一次的東西」。
/// 和 P3 的 `spawn` 不同，這裡不跨 thread，所以不需要 `Send + 'static`，
/// 閉包可以直接借用呼叫端的區域變數。
pub fn kpi_card(
    ui: &mut egui::Ui,
    title: &str,
    value: &str,
    primary: bool,
    extra: impl FnOnce(&mut egui::Ui),
) {
    egui::Frame::group(ui.style())
        .inner_margin(12.0)
        .corner_radius(8.0)
        .show(ui, |ui| {
            ui.set_min_width(if primary { 240.0 } else { 170.0 });
            ui.vertical(|ui| {
                ui.weak(title);
                let size = if primary { 30.0 } else { 22.0 };
                ui.label(egui::RichText::new(value).size(size).strong());
                extra(ui);
            });
        });
}
