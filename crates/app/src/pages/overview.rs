//! 總覽頁（PLAN §4）：KPI 卡片、財務自由進度、總資產走勢、回撤。

mod budget;
mod freedom;

use amo_core::allocation::CASH_CATEGORY;
use amo_core::model::Portfolio;
use amo_core::trend::{self, Period, period_change};
use eframe::egui;
use egui_plot::{Line, PlotPoints};

use crate::data::Loaded;
use crate::ui::chart;
use crate::ui::format::{self, Money};
use crate::ui::theme::{self, space, text};
use crate::ui::widgets::{Kpi, UiExt, kpi_row};

/// 實體資產卡片要附「避險」的占配置比
const HEDGE_CATEGORY: &str = "避險";

/// 總覽頁自己的 UI 狀態（切換分頁再回來時要保留）。
///
/// 可以 `#[derive(Default)]`：每個欄位的型別都有合理的 `Default`。
/// `freedom::State` 的預設值不是 0（提領率 0% 沒有意義），所以它自己手寫了 `Default`。
#[derive(Debug, Default)]
pub struct State {
    /// 走勢圖的期間，預設 1 年
    pub period: Period,
    /// 財務自由進度的三個假設
    pub freedom: freedom::State,
}

impl State {
    /// 正式啟動用：財務自由進度要讀本機的預算檔，其他照預設。
    pub fn load_saved() -> Self {
        State {
            freedom: freedom::State::load_saved(),
            ..State::default()
        }
    }
}

/// 設定頁的「花費設定」區塊（和財務自由進度的蓋板共用版面）。
/// `assets`：總資產；還沒有任何資料時是 `None`。
pub fn budget_settings(ui: &mut egui::Ui, state: &mut State, assets: Option<f64>, money: Money) {
    budget::settings_section(ui, &mut state.freedom, assets, money);
}

/// 畫總覽頁：數字卡片、財務自由進度、總資產走勢（可切期間）、回撤。
pub fn show(ui: &mut egui::Ui, loaded: &Loaded, state: &mut State, money: Money) {
    kpi_cards(ui, loaded, money);
    ui.add_space(space::MD);
    // 沒有支出資料就整張不畫（不是畫一張「算不出來」的空卡）
    if freedom::available(loaded) {
        ui.card(|ui| freedom::show(ui, loaded, &mut state.freedom, money));
        ui.add_space(space::MD);
    }
    ui.card(|ui| asset_trend(ui, loaded, state, money));
    ui.add_space(space::MD);
    ui.card(|ui| drawdown(ui, loaded, state.period, money));
}

// ── 總資產走勢 ─────────────────────────────────────────────

/// 走勢圖標題列要多寬才放得下「標題、變化、起始日、期間按鈕」一行
const TREND_HEADER_MIN_WIDTH: f32 = 560.0;

fn asset_trend(ui: &mut egui::Ui, loaded: &Loaded, state: &mut State, money: Money) {
    let daily = &loaded.derived.daily;
    let neutral = ui.visuals().text_color();

    // 卡片太窄時，標題和期間按鈕擠不下一行：按鈕換到第二行
    let stacked = ui.available_width() < TREND_HEADER_MIN_WIDTH;
    ui.horizontal(|ui| {
        ui.section_header("總資產走勢", "");
        if let Some(change) = period_change(daily, state.period) {
            let mut text = money.signed_amount(change.amount);
            if let Some(rate) = change.rate {
                text.push_str(&format!("（{}）", format::signed_percent(rate)));
            }
            ui.colored_label(theme::change_color(change.amount, neutral), text);
            ui.note(format!("自 {} 起", change.from.date));
        }
        if !stacked {
            // 期間切換放在最右邊
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                // right_to_left 會倒著排，所以反過來加，畫面上才是 1月、3月、1年、全部
                for period in Period::ALL.into_iter().rev() {
                    ui.selectable_value(&mut state.period, period, period.label());
                }
            });
        }
    });
    if stacked {
        ui.horizontal(|ui| {
            for period in Period::ALL {
                ui.selectable_value(&mut state.period, period, period.label());
            }
        });
    }
    ui.add_space(space::SM);

    // window 回傳的是 daily 的一段切片，沒有複製資料
    let points = trend::window(daily, state.period);
    if points.is_empty() {
        ui.note("沒有快照資料");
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
        .y_axis_formatter(|mark, _| money.wan(mark.value))
        // money.amount 是方法，不是單純的函式，要包一層閉包把 money 一起帶進去
        .label_formatter(|hover| chart::hover_label(hover, |v| money.amount(v)))
        .show(ui, |plot_ui| plot_ui.line(line));
}

// ── 回撤 ───────────────────────────────────────────────────

fn drawdown(ui: &mut egui::Ui, loaded: &Loaded, period: Period, money: Money) {
    let d = &loaded.derived;
    ui.section_header("回撤", "和走勢圖同一個期間");
    let Some(summary) = &d.drawdown_summary else {
        ui.note("沒有快照資料");
        return;
    };
    let neutral = ui.visuals().text_color();

    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = space::XL;
        stat(
            ui,
            "目前距高點",
            format!(
                "{}（{}）",
                format::percent(summary.current),
                money.signed_amount(summary.current_amount)
            ),
            theme::change_color(summary.current, neutral),
        );
        stat(
            ui,
            "歷史高點",
            format!(
                "{}（{}）",
                money.amount(summary.peak.total),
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
    ui.add_space(space::SM);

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

/// 回撤區的一個小數字：淡色小標題＋有顏色的值。
fn stat(ui: &mut egui::Ui, title: &str, value: String, color: egui::Color32) {
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = space::XS;
        ui.note(title);
        ui.label(
            egui::RichText::new(value)
                .size(text::SECTION + 2.0)
                .color(color),
        );
    });
}

fn kpi_cards(ui: &mut egui::Ui, loaded: &Loaded, money: Money) {
    let p = &loaded.data.portfolio;
    let s = &p.summary;
    let neutral = ui.visuals().text_color();
    let month = period_change(&loaded.derived.daily, Period::OneMonth);

    // 每張卡片的附註是一個閉包；Kpi::new 把它們裝進 Box，才能放在同一個 Vec
    kpi_row(
        ui,
        "overview_kpis",
        vec![
            Kpi::new("總資產", money.amount(s.total_assets), |ui| {
                if let Some(change) = month {
                    let color = theme::change_color(change.amount, neutral);
                    let mut text = format!("近 1 月 {}", money.signed_amount(change.amount));
                    if let Some(rate) = change.rate {
                        text.push_str(&format!("（{}）", format::signed_percent(rate)));
                    }
                    ui.note_colored(text, color);
                }
            }),
            Kpi::new("股票市值", money.amount(s.stock_value), |ui| {
                let color = theme::change_color(s.total_gain, neutral);
                ui.note_colored(
                    format!(
                        "未實現 {}（{}）",
                        money.signed_amount(s.total_gain),
                        format::signed_percent(s.gain_rate)
                    ),
                    color,
                );
            }),
            Kpi::new("現金", money.amount(s.cash_total), |ui| {
                if let Some(ratio) = allocation_ratio(p, CASH_CATEGORY) {
                    ui.note(format!("占配置 {}", format::percent(ratio)));
                }
            }),
            // 沒有附註：傳一個什麼都不做的閉包；高度由 kpi_row 對齊
            Kpi::new("應收款", money.amount(s.receivables), |_| {}),
            Kpi::new("實體資產", money.amount(s.physical_assets), |ui| {
                if let Some(ratio) = allocation_ratio(p, HEDGE_CATEGORY) {
                    ui.note(format!("避險占配置 {}", format::percent(ratio)));
                }
            }),
        ],
    );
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
