//! 投資頁（PLAN §4）：配置（當前 vs 期望）、再平衡試算、持倉明細。

use amo_core::allocation::{AllocationGap, CASH_CATEGORY, allocation_gaps, rebalance};
use eframe::egui::{self, Rect, Sense, Stroke, Vec2};

use crate::derived::Loaded;
use crate::format::{self, Money};
use crate::layout::Breakpoint;
use crate::theme::{self, space};
use crate::views::widgets::{
    self, HEADER_HEIGHT, ROW_HEIGHT, UiExt, framed_table, header_cell, number_cell, number_column,
};
use crate::views::{holdings, reserve};
use egui_extras::Column;

/// 配置條的高度（像素）；寬度跟著表格欄寬
const BAR_HEIGHT: f32 = 10.0;

/// 投資頁自己的 UI 狀態（切換分頁再回來時要保留）。
#[derive(Debug, Default)]
pub struct State {
    /// 持倉表的排序
    pub sort: holdings::Sort,
}

pub fn show(
    ui: &mut egui::Ui,
    loaded: &Loaded,
    state: &mut State,
    reserve_months: &mut u32,
    money: Money,
    bp: Breakpoint,
) {
    ui.card(|ui| allocations(ui, loaded, bp));
    ui.add_space(space::MD);
    ui.card(|ui| rebalance_table(ui, loaded, reserve_months, money));
    ui.add_space(space::MD);
    ui.card(|ui| holdings::show(ui, &loaded.data.portfolio.holdings, &mut state.sort, money));
}

// ── 配置：當前 vs 期望 ─────────────────────────────────────

fn allocations(ui: &mut egui::Ui, loaded: &Loaded, bp: Breakpoint) {
    ui.section_header("配置", "當前 vs 期望");
    // 借用 Portfolio 的配置資料，每一幀現算（5 類，成本可忽略）
    let gaps = allocation_gaps(&loaded.data.portfolio.allocations);
    let scale = bar_scale(&gaps);

    let (warn, muted) = (theme::palette(ui).warn, theme::palette(ui).muted);
    // 窄視窗藏掉「當前 → 期望」的文字：橫條和直線本身就看得出來
    let show_ratio = !bp.is_compact();
    framed_table(ui, |ui| {
        // builder 是「拿走 self、回傳新的 self」的寫法，所以要用 let mut 接住、條件成立再接一次
        let mut table = widgets::table(ui)
            .id_salt("allocations")
            .striped(false)
            .column(Column::auto().at_least(60.0))
            // 橫條那一欄吃掉剩下的寬度，整張表就會撐滿卡片。
            // clip：欄寬只看剩餘空間、不看內容；不然橫條「用可用寬度」和欄寬「跟著內容」會互相撐大
            .column(Column::remainder().at_least(100.0).clip(true));
        if show_ratio {
            table = table.column(number_column(130.0));
        }
        table
            .column(number_column(if show_ratio { 130.0 } else { 100.0 }))
            .header(HEADER_HEIGHT, |mut header| {
                header.col(|ui| header_cell(ui, "類別", false));
                header.col(|ui| header_cell(ui, "當前 vs 期望（直線）", false));
                if show_ratio {
                    header.col(|ui| header_cell(ui, "當前 → 期望", true));
                }
                header.col(|ui| header_cell(ui, "差距", true));
            })
            .body(|mut body| {
                for gap in &gaps {
                    let a = gap.allocation;
                    body.row(ROW_HEIGHT + 6.0, |mut tr| {
                        tr.col(|ui| {
                            ui.label(a.category.as_str());
                        });
                        tr.col(|ui| allocation_bar(ui, gap, scale));
                        if show_ratio {
                            tr.col(|ui| {
                                number_cell(
                                    ui,
                                    format!(
                                        "{} → {}",
                                        format::percent(a.current_ratio),
                                        format::percent(a.target_ratio)
                                    ),
                                );
                            });
                        }
                        tr.col(|ui| {
                            let color = if gap.is_alert() { warn } else { muted };
                            number_cell(
                                ui,
                                egui::RichText::new(format::points(gap.gap_points)).color(color),
                            );
                        });
                    });
                }
            });
    });
    ui.add_space(space::SM);
    ui.note("差距 ≥ 5 個百分點用警示色");
}

/// 整條代表多少占比：取所有類別「當前、期望」中最大的那個。
/// 最大的類別才 40% 的話，整條就代表 40%，不然每條都很短、看不出差別。
fn bar_scale(gaps: &[AllocationGap<'_>]) -> f64 {
    gaps.iter()
        .map(|g| g.allocation.current_ratio.max(g.allocation.target_ratio))
        .fold(0.0, f64::max)
        .max(0.01) // 全部是 0 時避免除以 0
}

/// 填色區塊和期望線的位置。和畫圖分開，才能不靠 egui 的畫面測試。
fn bar_geometry(rect: Rect, current: f64, target: f64, scale: f64) -> (Rect, f32) {
    // 比率 → 0~1 之間的位置。`as f32`：畫面座標是 f32，這裡的精度綽綽有餘
    let t = |ratio: f64| (ratio / scale).clamp(0.0, 1.0) as f32;
    let fill = Rect::from_min_size(
        rect.min,
        Vec2::new(rect.width() * t(current), rect.height()),
    );
    // lerp：在 left 和 right 之間按比例取一點（t = 0 是 left，t = 1 是 right）
    let marker_x = egui::lerp(rect.left()..=rect.right(), t(target));
    (fill, marker_x)
}

/// 用 Painter 自己畫：灰色底條、當前占比填色、期望位置一條直線。
fn allocation_bar(ui: &mut egui::Ui, gap: &AllocationGap<'_>, scale: f64) {
    // 向版面要一塊矩形：寬度是這一格剩下的寬度；Sense::hover 表示它不接受點擊
    let size = Vec2::new(ui.available_width(), BAR_HEIGHT);
    let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
    let a = gap.allocation;
    let (fill, marker_x) = bar_geometry(rect, a.current_ratio, a.target_ratio, scale);

    let p = theme::palette(ui);
    // 配置不是漲跌，不用紅綠；偏離太多才換警示色
    let fill_color = if gap.is_alert() { p.warn } else { theme::TREND };
    let painter = ui.painter();
    let round = rect.height() / 2.0;
    painter.rect_filled(rect, round, p.track);
    painter.rect_filled(fill, round, fill_color);
    painter.vline(
        marker_x,
        (rect.top() - 3.0)..=(rect.bottom() + 3.0),
        Stroke::new(2.0, p.text),
    );

    response.on_hover_text(format!(
        "當前 {}，期望 {}",
        format::percent(a.current_ratio),
        format::percent(a.target_ratio)
    ));
}

// ── 再平衡試算 ─────────────────────────────────────────────

/// 投資頁的準備金也用投資的 money 顯示（展示模式時一起 ×0.1），
/// 這樣「各類價值 − 準備金 = 可配置總額」在畫面上加減起來還是對的。
fn rebalance_table(ui: &mut egui::Ui, loaded: &Loaded, reserve_months: &mut u32, money: Money) {
    ui.section_header("再平衡試算", "依準備金月數計算各類的目標值");
    reserve::picker(ui, reserve_months);

    let allocations = &loaded.data.portfolio.allocations;
    let reserve = reserve::compute(loaded, *reserve_months);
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

#[cfg(test)]
mod tests {
    use super::*;
    use amo_core::model::Allocation;
    use eframe::egui::Pos2;

    fn allocation(category: &str, current_ratio: f64, target_ratio: f64) -> Allocation {
        Allocation {
            category: category.to_owned(),
            value: 0.0,
            current_ratio,
            target_ratio,
        }
    }

    fn rect() -> Rect {
        Rect::from_min_size(Pos2::new(100.0, 50.0), Vec2::new(200.0, 10.0))
    }

    #[test]
    fn scale_is_largest_ratio() {
        let allocations = [
            allocation("攻擊", 0.30, 0.40),
            allocation("現金", 0.33, 0.15),
        ];
        let gaps = allocation_gaps(&allocations);
        assert_eq!(bar_scale(&gaps), 0.40);
    }

    #[test]
    fn scale_never_zero() {
        let allocations = [allocation("防禦", 0.0, 0.0)];
        assert_eq!(bar_scale(&allocation_gaps(&allocations)), 0.01);
    }

    #[test]
    fn fill_and_marker_positions() {
        // 整條代表 40%：當前 30% 填到 3/4，期望 40% 在最右邊
        let (fill, marker_x) = bar_geometry(rect(), 0.30, 0.40, 0.40);
        assert_eq!(fill.min, rect().min);
        assert_eq!(fill.width(), 150.0);
        assert_eq!(fill.height(), 10.0);
        assert_eq!(marker_x, 300.0);
    }

    #[test]
    fn out_of_range_ratios_are_clamped() {
        let (fill, marker_x) = bar_geometry(rect(), 1.5, -0.1, 0.40);
        assert_eq!(fill.width(), 200.0);
        assert_eq!(marker_x, 100.0);
    }
}
