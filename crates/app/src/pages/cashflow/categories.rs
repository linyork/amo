//! 支出分類（PLAN §4 收支）：圓環圖＋表格，點分類下鑽看子分類。
//!
//! | 子模組 | 負責 |
//! |---|---|
//! | `state` | 下鑽到哪個分類；子分類的計算結果快取 |
//! | `donut` | 圓環圖的切塊、幾何與繪製 |
//!
//! 第一層（依分類）在 `Derived`（`data::loaded`） 裡已經算好；子分類要等使用者點了才算，
//! 結果快取在 [`State`] 裡，換分類、資料更新、跨過午夜才重算。
//! 表格和整體排版在這個檔案。

mod donut;
mod state;

use amo_core::cashflow::CategoryStat;
use eframe::egui::{self, Sense, Vec2};
use egui_extras::Column;

pub use state::State;

use crate::data::Loaded;
use crate::ui::format::{self, Money};
use crate::ui::layout::Breakpoint;
use crate::ui::theme::space;
use crate::ui::widgets::{
    self, HEADER_HEIGHT, ROW_HEIGHT, UiExt, framed_table, header_cell, number_cell, number_column,
};

/// 支出分類卡片：標題（下鑽時有「← 全部分類」）、圓環圖、表格。
///
/// 寬視窗圓環在左、表格在右；窄視窗改成上下排。
pub fn show(ui: &mut egui::Ui, loaded: &Loaded, state: &mut State, money: Money, bp: Breakpoint) {
    // 先決定要不要返回／下鑽，最後才改 state：畫面這一幀借用 state 時不能同時改它
    let mut action: Option<Action> = None;

    ui.horizontal(|ui| match &state.drill {
        None => ui.section_header("支出分類", "近 12 個完整月的生活支出"),
        Some(category) => {
            if ui.button("← 全部分類").clicked() {
                action = Some(Action::Back);
            }
            ui.section_header(&format!("{category} 的子分類"), "近 12 個完整月");
        }
    });
    ui.add_space(space::SM);

    let drilled = state.drill.is_some();
    let stats = state.current(loaded);
    if stats.is_empty() {
        ui.note("沒有資料");
    } else if bp.is_compact() {
        // 窄視窗：圓環在上（置中）、表格在下
        ui.vertical_centered(|ui| {
            if let Some(clicked) = donut::show(ui, stats, drilled, money) {
                action = Some(Action::Drill(clicked));
            }
        });
        ui.add_space(space::MD);
        if let Some(clicked) = table(ui, stats, drilled, money) {
            action = Some(Action::Drill(clicked));
        }
    } else {
        ui.horizontal_top(|ui| {
            if let Some(clicked) = donut::show(ui, stats, drilled, money) {
                action = Some(Action::Drill(clicked));
            }
            ui.add_space(space::XL);
            ui.vertical(|ui| {
                if let Some(clicked) = table(ui, stats, drilled, money) {
                    action = Some(Action::Drill(clicked));
                }
            });
        });
    }

    match action {
        Some(Action::Back) => state.drill = None,
        Some(Action::Drill(name)) => state.drill = Some(name),
        None => {}
    }
}

enum Action {
    Back,
    Drill(String),
}

/// 分類表。第一層的分類名稱可以點；點了回傳名稱。
fn table(ui: &mut egui::Ui, stats: &[CategoryStat], drilled: bool, money: Money) -> Option<String> {
    let mut clicked = None;
    // 表格上色要和圓環圖一致：同一個分類用同一個顏色
    let color_of = donut::color_lookup(stats);

    // 表格放在圓環圖右邊，framed_table 撐滿剩下的寬度，就會貼齊卡片右緣
    framed_table(ui, |ui| {
        widgets::table(ui)
            .id_salt("categories")
            // 分類欄吃掉剩下的寬度，數字欄靠右
            .column(Column::remainder().at_least(120.0))
            .columns(number_column(90.0), 3)
            .header(HEADER_HEIGHT, |mut header| {
                header.col(|ui| header_cell(ui, "分類", false));
                for title in ["占比", "月均", "比前 12 月"] {
                    header.col(|ui| header_cell(ui, title, true));
                }
            })
            .body(|mut body| {
                for stat in stats {
                    let color = color_of(&stat.name);
                    body.row(ROW_HEIGHT, |mut tr| {
                        tr.col(|ui| {
                            // 色塊：和圓環圖同一個顏色
                            let (swatch, _) =
                                ui.allocate_exact_size(Vec2::splat(10.0), Sense::hover());
                            ui.painter().rect_filled(swatch, 3.0, color);
                            let name = display_name(&stat.name);
                            if drilled {
                                ui.label(name);
                            } else if ui.link(name).clicked() {
                                clicked = Some(stat.name.clone());
                            }
                        });
                        tr.col(|ui| number_cell(ui, format::percent(stat.share)));
                        tr.col(|ui| number_cell(ui, money.amount(stat.monthly_avg)));
                        // 支出變化不是漲跌，不用紅綠
                        tr.col(|ui| {
                            number_cell(
                                ui,
                                stat.change.map_or("—".to_owned(), format::signed_percent),
                            );
                        });
                    });
                }
            });
    });
    if !drilled {
        ui.add_space(space::SM);
        ui.note("點分類名稱或圓環看子分類；前 12 月不足 12 個月時顯示「—」");
    }
    clicked
}

/// 子分類可能是空字串，畫面上顯示「（未分類）」。
fn display_name(name: &str) -> &str {
    if name.is_empty() {
        "（未分類）"
    } else {
        name
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_subcategory_has_a_display_name() {
        assert_eq!(display_name(""), "（未分類）");
        assert_eq!(display_name("早餐"), "早餐");
    }
}
