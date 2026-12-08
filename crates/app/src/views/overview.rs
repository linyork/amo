//! 總覽頁（PLAN §4）：KPI 卡片、總資產走勢、回撤。

use amo_core::allocation::CASH_CATEGORY;
use amo_core::model::Portfolio;
use amo_core::trend::{self, Period, period_change};
use eframe::egui;
use egui_plot::{Line, PlotPoints};

use crate::derived::Loaded;
use crate::views::chart;
use crate::{format, theme};

/// 實體資產卡片要附「避險」的占配置比
const HEDGE_CATEGORY: &str = "避險";

/// 總覽頁自己的 UI 狀態（切換分頁再回來時要保留）。
#[derive(Debug, Default)]
pub struct State {
    /// 走勢圖的期間，預設 1 年
    pub period: Period,
}

pub fn show(ui: &mut egui::Ui, loaded: &Loaded, state: &mut State) {
    egui::ScrollArea::vertical().show(ui, |ui| {
        kpi_cards(ui, loaded);
        ui.add_space(20.0);
        asset_trend(ui, loaded, state);
        ui.add_space(20.0);
        drawdown(ui, loaded, state.period);
    });
}

// ── 總資產走勢 ─────────────────────────────────────────────

fn asset_trend(ui: &mut egui::Ui, loaded: &Loaded, state: &mut State) {
    let daily = &loaded.derived.daily;
    let neutral = ui.visuals().text_color();

    ui.horizontal(|ui| {
        ui.heading("總資產走勢");
        ui.add_space(12.0);
        for period in Period::ALL {
            ui.selectable_value(&mut state.period, period, period.label());
        }
        if let Some(change) = period_change(daily, state.period) {
            ui.add_space(12.0);
            let mut text = format::signed_amount(change.amount);
            if let Some(rate) = change.rate {
                text.push_str(&format!("（{}）", format::signed_percent(rate)));
            }
            ui.colored_label(theme::change_color(change.amount, neutral), text);
            ui.weak(format!("自 {} 起", change.from.date));
        }
    });

    // window 回傳的是 daily 的一段切片，沒有複製資料
    let points = trend::window(daily, state.period);
    if points.is_empty() {
        ui.weak("沒有快照資料");
        return;
    }
    // 面積填到期間內的最低點，而不是 0：否則一千萬上下的起伏會被壓成一條平線
    let floor = points.iter().map(|p| p.total).fold(f64::INFINITY, f64::min);
    let line = Line::new(
        "總資產",
        points
            .iter()
            .map(|p| [chart::date_to_x(p.date), p.total])
            .collect::<PlotPoints>(),
    )
    .color(theme::TREND)
    // egui_plot 的填色基準是 f32；一千萬級的金額轉 f32 誤差在 1 元以內，畫圖用夠了
    .fill(floor as f32);

    chart::plot("asset_trend", 260.0)
        .y_axis_formatter(|mark, _| format::wan(mark.value))
        .label_formatter(|hover| chart::hover_label(hover, format::amount))
        .show(ui, |plot_ui| plot_ui.line(line));
}

// ── 回撤 ───────────────────────────────────────────────────

fn drawdown(ui: &mut egui::Ui, loaded: &Loaded, period: Period) {
    let d = &loaded.derived;
    ui.heading("回撤");
    let Some(summary) = &d.drawdown_summary else {
        ui.weak("沒有快照資料");
        return;
    };
    let neutral = ui.visuals().text_color();

    ui.horizontal_wrapped(|ui| {
        stat(
            ui,
            "目前距高點",
            format!(
                "{}（{}）",
                format::percent(summary.current),
                format::signed_amount(summary.current_amount)
            ),
            theme::change_color(summary.current, neutral),
        );
        stat(
            ui,
            "歷史高點",
            format!(
                "{}（{}）",
                format::amount(summary.peak.total),
                summary.peak.date
            ),
            neutral,
        );
        stat(
            ui,
            "最大回撤",
            format!(
                "{}（{}）",
                format::percent(summary.max.drawdown),
                summary.max.date
            ),
            theme::change_color(summary.max.drawdown, neutral),
        );
    });

    // 和走勢圖用同一個期間。drawdown 和 daily 一一對應（同長度），所以用同一個起點
    let start = d.daily.len() - trend::window(&d.daily, period).len();
    let visible = d.drawdown.get(start..).unwrap_or_default();
    let line = Line::new(
        "回撤",
        visible
            .iter()
            .map(|p| [chart::date_to_x(p.date), p.drawdown])
            .collect::<PlotPoints>(),
    )
    // 回撤就是「跌」，用跌的顏色
    .color(theme::DOWN)
    .fill(0.0);

    chart::plot("drawdown", 180.0)
        .include_y(0.0)
        .y_axis_formatter(|mark, _| format::percent(mark.value))
        .label_formatter(|hover| chart::hover_label(hover, format::percent))
        .show(ui, |plot_ui| plot_ui.line(line));
}

/// 回撤區的一個小數字：灰色標題＋有顏色的值。
fn stat(ui: &mut egui::Ui, title: &str, value: String, color: egui::Color32) {
    egui::Frame::group(ui.style())
        .inner_margin(10.0)
        .corner_radius(8.0)
        .show(ui, |ui| {
            ui.set_min_width(200.0);
            ui.vertical(|ui| {
                ui.weak(title);
                ui.label(egui::RichText::new(value).size(18.0).color(color));
            });
        });
}

fn kpi_cards(ui: &mut egui::Ui, loaded: &Loaded) {
    let p = &loaded.data.portfolio;
    let s = &p.summary;
    let neutral = ui.visuals().text_color();
    let month = period_change(&loaded.derived.daily, Period::OneMonth);

    ui.horizontal_wrapped(|ui| {
        kpi_card(
            ui,
            "總資產",
            &format::amount(s.total_assets),
            true,
            |ui| {
                if let Some(change) = month {
                    let color = theme::change_color(change.amount, neutral);
                    let mut text = format!("近 1 月 {}", format::signed_amount(change.amount));
                    if let Some(rate) = change.rate {
                        text.push_str(&format!("（{}）", format::signed_percent(rate)));
                    }
                    ui.colored_label(color, text);
                }
            },
        );

        kpi_card(
            ui,
            "股票市值",
            &format::amount(s.stock_value),
            false,
            |ui| {
                let color = theme::change_color(s.total_gain, neutral);
                ui.colored_label(
                    color,
                    format!(
                        "未實現損益 {}（{}）",
                        format::signed_amount(s.total_gain),
                        format::signed_percent(s.gain_rate)
                    ),
                );
            },
        );

        kpi_card(ui, "現金", &format::amount(s.cash_total), false, |ui| {
            if let Some(ratio) = allocation_ratio(p, CASH_CATEGORY) {
                ui.weak(format!("占配置 {}", format::percent(ratio)));
            }
        });

        // 沒有附註的卡片：傳一個什麼都不做的閉包
        kpi_card(ui, "應收款", &format::amount(s.receivables), false, |_| {});

        kpi_card(
            ui,
            "實體資產",
            &format::amount(s.physical_assets),
            false,
            |ui| {
                if let Some(ratio) = allocation_ratio(p, HEDGE_CATEGORY) {
                    ui.weak(format!("避險占配置 {}", format::percent(ratio)));
                }
            },
        );
    });
}

/// 一張 KPI 卡片：標題、大數字，下面一行附註由呼叫端用閉包決定怎麼畫。
///
/// `impl FnOnce(&mut egui::Ui)`：「任何吃一個 `&mut Ui`、只會被呼叫一次的東西」。
/// 和 P3 的 `spawn` 不同，這裡不跨 thread，所以不需要 `Send + 'static`，
/// 閉包可以直接借用外面的 `s`、`p`、`neutral`。
fn kpi_card(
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

/// 某個配置類別的當前占比；試算表裡沒有這個類別時是 `None`。
fn allocation_ratio(portfolio: &Portfolio, category: &str) -> Option<f64> {
    portfolio
        .allocations
        .iter()
        .find(|a| a.category == category)
        .map(|a| a.current_ratio)
}

#[cfg(test)]
mod tests {
    use super::*;
    use amo_core::model::{Allocation, Summary};
    use std::collections::BTreeMap;

    #[test]
    fn finds_allocation_ratio_by_category() {
        let allocation = |category: &str, current_ratio: f64| Allocation {
            category: category.to_owned(),
            value: 0.0,
            current_ratio,
            target_ratio: 0.0,
        };
        let portfolio = Portfolio {
            summary: Summary {
                total_assets: 0.0,
                stock_value: 0.0,
                total_gain: 0.0,
                gain_rate: 0.0,
                cash_total: 0.0,
                physical_assets: 0.0,
                receivables: 0.0,
                extra: BTreeMap::new(),
            },
            allocations: vec![allocation("現金", 0.30), allocation("避險", 0.10)],
            holdings: vec![],
            asset_history: vec![],
            transactions: vec![],
        };
        assert_eq!(allocation_ratio(&portfolio, CASH_CATEGORY), Some(0.30));
        assert_eq!(allocation_ratio(&portfolio, HEDGE_CATEGORY), Some(0.10));
        assert_eq!(allocation_ratio(&portfolio, "防禦"), None);
    }
}
