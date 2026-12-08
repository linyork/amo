//! 收支頁：P6 才做正式版面，這裡先放幾個數字確認資料有接上。

use eframe::egui;

use crate::derived::Loaded;
use crate::format;

pub fn show(ui: &mut egui::Ui, loaded: &Loaded) {
    ui.heading("收支（P6）");
    let d = &loaded.derived;
    let avg = d.spending.avg_12.map_or("—".to_owned(), format::amount);
    ui.label(format!("近 12 月平均生活支出：{avg}"));
    ui.label(format!(
        "本月到目前：{}",
        format::amount(d.spending.month_to_date)
    ));
    if let Some(date) = d.latest_expense {
        ui.label(format!("資料截至：{date}"));
    }
    if let Some(runway) = d.runway {
        ui.label(format!("現金可撐：{}", format::months(runway)));
    }
    let skipped = loaded.data.skipped_foreign_expenses;
    if skipped > 0 {
        ui.weak(format!("（略過 {skipped} 筆非台幣支出）"));
    }
}
