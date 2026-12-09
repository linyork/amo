//! 投資頁的「再平衡試算」卡片：先從現金扣掉準備金，再算每個類別要買進／賣出多少。

use amo_core::allocation::{CASH_CATEGORY, rebalance};
use eframe::egui;
use egui_extras::Column;

use crate::data::Loaded;
use crate::pages::reserve;
use crate::ui::format::Money;
use crate::ui::theme::space;
use crate::ui::widgets::{
    self, HEADER_HEIGHT, ROW_HEIGHT, UiExt, framed_table, header_cell, number_cell, number_column,
};

/// 再平衡卡片：準備金月數按鈕＋每個類別的現值、目標值、要調整多少。
///
/// 投資頁的準備金也用投資的 money 顯示（展示模式時一起 ×0.1），
/// 這樣「各類價值 − 準備金 = 可配置總額」在畫面上加減起來還是對的。
pub(super) fn show(ui: &mut egui::Ui, loaded: &Loaded, reserve_months: &mut u32, money: Money) {
    ui.section_header("再平衡試算", "依準備金月數計算各類的目標值");
    reserve::picker(ui, reserve_months);

    let allocations = &loaded.data.portfolio.allocations;
    let reserve = loaded.reserve(*reserve_months);
    let total: f64 = allocations.iter().map(|a| a.value).sum::<f64>() - reserve.amount;
    ui.horizontal(|ui| {
        ui.note(format!(
            "準備金 {}　可配置總額 {}",
            money.amount(reserve.amount),
            money.amount(total)
        ));
        if loaded.derived.spending.avg_12.is_none() {
            ui.note("（近 12 月平均算不出來，準備金視為 0）");
        }
    });
    ui.add_space(space::SM);

    let rows = rebalance(allocations, reserve.amount);
    // TableBuilder 會借走 ui，表格裡面拿不到外層的 ui，所以顏色要先取出來
    let neutral = ui.visuals().text_color();
    framed_table(ui, |ui| {
        widgets::table(ui)
            .id_salt("rebalance")
            // 類別欄吃掉剩下的寬度，數字欄就會靠到右邊
            .column(Column::remainder().at_least(140.0))
            .columns(number_column(96.0), 3)
            .header(HEADER_HEIGHT, |mut header| {
                header.col(|ui| header_cell(ui, "類別", false));
                for title in ["現值", "目標值", "調整"] {
                    header.col(|ui| header_cell(ui, title, true));
                }
            })
            .body(|mut body| {
                for row in &rows {
                    body.row(ROW_HEIGHT, |mut tr| {
                        tr.col(|ui| {
                            if row.category == CASH_CATEGORY && reserve.amount > 0.0 {
                                ui.label(format!("{}（已扣準備金）", row.category));
                            } else {
                                ui.label(row.category);
                            }
                        });
                        tr.col(|ui| number_cell(ui, money.amount(row.current)));
                        tr.col(|ui| number_cell(ui, money.amount(row.target)));
                        // 調整是「買進／賣出」，不是漲跌，不用紅綠
                        tr.col(|ui| {
                            number_cell(
                                ui,
                                egui::RichText::new(money.signed_amount(row.adjustment))
                                    .color(neutral),
                            );
                        });
                    });
                }
            });
    });
    ui.add_space(space::SM);
    ui.note("調整：正數＝買進／補足，負數＝賣出／減碼");
}
