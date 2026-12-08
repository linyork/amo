//! 投資頁（PLAN §4）：配置（當前 vs 期望）、再平衡試算、持倉明細（P5b）。

use amo_core::allocation::{AllocationGap, CASH_CATEGORY, allocation_gaps, rebalance};
use eframe::egui::{self, Align, Layout, Rect, Sense, Stroke, Vec2};

use crate::derived::Loaded;
use crate::views::reserve;
use crate::{format, theme};

/// 配置條的寬度與高度（像素）
const BAR_SIZE: Vec2 = Vec2::new(320.0, 14.0);

pub fn show(ui: &mut egui::Ui, loaded: &Loaded, reserve_months: &mut u32) {
    egui::ScrollArea::vertical().show(ui, |ui| {
        allocations(ui, loaded);
        ui.add_space(20.0);
        rebalance_table(ui, loaded, reserve_months);
        ui.add_space(20.0);
        let codes: Vec<&str> = loaded
            .data
            .portfolio
            .holdings
            .iter()
            .map(|h| h.code.as_str())
            .collect();
        ui.heading("持倉明細（P5b）");
        ui.weak(format!("{} 檔：{}", codes.len(), codes.join("、")));
    });
}

// ── 配置：當前 vs 期望 ─────────────────────────────────────

fn allocations(ui: &mut egui::Ui, loaded: &Loaded) {
    ui.heading("配置：當前 vs 期望");
    // 借用 Portfolio 的配置資料，每一幀現算（5 類，成本可忽略）
    let gaps = allocation_gaps(&loaded.data.portfolio.allocations);
    let scale = bar_scale(&gaps);

    egui::Grid::new("allocations")
        .num_columns(4)
        .spacing([16.0, 10.0])
        .show(ui, |ui| {
            for gap in &gaps {
                let a = gap.allocation;
                ui.label(a.category.as_str());
                allocation_bar(ui, gap, scale);
                ui.label(format!(
                    "{} → {}",
                    format::percent(a.current_ratio),
                    format::percent(a.target_ratio)
                ));
                let text = format::points(gap.gap_points);
                if gap.is_alert() {
                    ui.colored_label(ui.visuals().warn_fg_color, text);
                } else {
                    ui.weak(text);
                }
                ui.end_row();
            }
        });
    ui.weak("直線是期望位置；差距 ≥ 5 個百分點用警示色");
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
    // 向版面要一塊固定大小的矩形；Sense::hover 表示它不接受點擊
    let (rect, response) = ui.allocate_exact_size(BAR_SIZE, Sense::hover());
    let a = gap.allocation;
    let (fill, marker_x) = bar_geometry(rect, a.current_ratio, a.target_ratio, scale);

    let visuals = ui.visuals();
    // 配置不是漲跌，不用紅綠；偏離太多才換警示色
    let fill_color = if gap.is_alert() {
        visuals.warn_fg_color
    } else {
        theme::TREND
    };
    let painter = ui.painter();
    painter.rect_filled(rect, 3.0, visuals.extreme_bg_color);
    painter.rect_filled(fill, 3.0, fill_color);
    painter.vline(
        marker_x,
        (rect.top() - 3.0)..=(rect.bottom() + 3.0),
        Stroke::new(2.0, visuals.strong_text_color()),
    );

    response.on_hover_text(format!(
        "當前 {}，期望 {}",
        format::percent(a.current_ratio),
        format::percent(a.target_ratio)
    ));
}

// ── 再平衡試算 ─────────────────────────────────────────────

fn rebalance_table(ui: &mut egui::Ui, loaded: &Loaded, reserve_months: &mut u32) {
    ui.heading("再平衡試算");
    reserve::picker(ui, reserve_months);

    let allocations = &loaded.data.portfolio.allocations;
    let reserve = reserve::compute(loaded, *reserve_months);
    let total: f64 = allocations.iter().map(|a| a.value).sum::<f64>() - reserve.amount;
    ui.horizontal(|ui| {
        ui.label(format!(
            "準備金 {}　可配置總額 {}",
            format::amount(reserve.amount),
            format::amount(total)
        ));
        if loaded.derived.spending.avg_12.is_none() {
            ui.weak("（近 12 月平均算不出來，準備金視為 0）");
        }
    });

    let rows = rebalance(allocations, reserve.amount);
    let neutral = ui.visuals().text_color();
    egui::Grid::new("rebalance")
        .num_columns(4)
        .striped(true)
        .spacing([24.0, 6.0])
        .show(ui, |ui| {
            ui.strong("類別");
            for title in ["現值", "目標值", "調整"] {
                number_cell(ui, egui::RichText::new(title).strong());
            }
            ui.end_row();

            for row in &rows {
                if row.category == CASH_CATEGORY && reserve.amount > 0.0 {
                    ui.label(format!("{}（已扣準備金）", row.category));
                } else {
                    ui.label(row.category);
                }
                number_cell(ui, format::amount(row.current));
                number_cell(ui, format::amount(row.target));
                // 調整是「買進／賣出」，不是漲跌，不用紅綠
                number_cell(
                    ui,
                    egui::RichText::new(format::signed_amount(row.adjustment)).color(neutral),
                );
                ui.end_row();
            }
        });
    ui.weak("調整：正數＝買進／補足，負數＝賣出／減碼");
}

/// 數字靠右對齊的格子。
fn number_cell(ui: &mut egui::Ui, text: impl Into<egui::WidgetText>) {
    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
        ui.label(text);
    });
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
