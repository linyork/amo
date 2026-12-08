//! 總覽頁（PLAN §4）：KPI 卡片、總資產走勢（P4b）、回撤（P4b）。

use amo_core::allocation::CASH_CATEGORY;
use amo_core::model::Portfolio;
use amo_core::trend::{Period, period_change};
use eframe::egui;

use crate::derived::Loaded;
use crate::{format, theme};

/// 實體資產卡片要附「避險」的占配置比
const HEDGE_CATEGORY: &str = "避險";

pub fn show(ui: &mut egui::Ui, loaded: &Loaded) {
    kpi_cards(ui, loaded);
    ui.add_space(16.0);
    ui.weak("總資產走勢、回撤（P4b）");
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
