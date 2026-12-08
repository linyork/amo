//! 投資頁：P5 才做正式版面，這裡先放幾個數字確認資料有接上。

use eframe::egui;

use crate::derived::Loaded;

pub fn show(ui: &mut egui::Ui, loaded: &Loaded) {
    ui.heading("投資（P5）");
    let p = &loaded.data.portfolio;
    let categories: Vec<&str> = p.allocations.iter().map(|a| a.category.as_str()).collect();
    let codes: Vec<&str> = p.holdings.iter().map(|h| h.code.as_str()).collect();
    ui.label(format!(
        "配置 {} 類：{}",
        categories.len(),
        categories.join("、")
    ));
    ui.label(format!("持倉 {} 檔：{}", codes.len(), codes.join("、")));
}
