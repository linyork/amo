//! 分頁籤下方的一句摘要（PLAN §4 全域）：
//! 總資產、近 1 月變化率、偏離期望最多的類別與差距、現金可撐幾個月。

use amo_core::allocation::{AllocationGap, largest_gap};
use amo_core::trend::{Period, period_change};
use eframe::egui;

use crate::data::Loaded;
use crate::ui::format::{self, Money};
use crate::ui::theme;

/// 摘要要用的數字。和畫面分開，才能不靠 egui 寫測試。
#[derive(Debug)]
pub struct Headline<'a> {
    /// 總資產
    pub total_assets: f64,
    /// 近 1 月變化率；快照不夠算不出來時是 `None`
    pub month_change: Option<f64>,
    /// 借用 `Loaded` 裡的配置資料，每一幀現算（為什麼不預先算好，見 `data/loaded.rs` 開頭的說明）
    pub largest_gap: Option<AllocationGap<'a>>,
    /// 現金可撐幾個月
    pub runway: Option<f64>,
}

/// 從資料算出摘要要顯示的數字。
pub fn headline(loaded: &Loaded) -> Headline<'_> {
    let portfolio = &loaded.data.portfolio;
    Headline {
        total_assets: portfolio.summary.total_assets,
        month_change: period_change(&loaded.derived.daily, Period::OneMonth)
            .and_then(|change| change.rate),
        largest_gap: largest_gap(&portfolio.allocations),
        runway: loaded.derived.runway,
    }
}

/// 頁面標題下方的一行摘要：總資產、近 1 月變化、最大配置偏離、可撐月數。
pub fn show(ui: &mut egui::Ui, loaded: &Loaded, money: Money) {
    let h = headline(loaded);
    let neutral = ui.visuals().text_color();
    ui.horizontal_wrapped(|ui| {
        // 字和字之間不要 egui 預設的間距，看起來才像一句話
        ui.spacing_mut().item_spacing.x = 0.0;
        ui.label(format!("總資產 {}", money.amount(h.total_assets)));
        if let Some(rate) = h.month_change {
            ui.label("，近 1 月 ");
            ui.colored_label(
                theme::change_color(rate, neutral),
                format::signed_percent(rate),
            );
        }
        if let Some(gap) = &h.largest_gap {
            ui.label("｜偏離期望最多：");
            let text = format!(
                "{} {}",
                gap.allocation.category,
                format::points(gap.gap_points)
            );
            if gap.is_alert() {
                // 差距 ≥ 5 個百分點用警示色（不是紅綠：這不是漲跌）
                ui.colored_label(ui.visuals().warn_fg_color, text);
            } else {
                ui.label(text);
            }
        }
        if let Some(runway) = h.runway {
            ui.label(format!("｜現金可撐 {}", format::months(runway)));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use amo_core::model::{Allocation, AssetPoint, Portfolio, Summary};
    use amo_sheets::SheetData;
    use chrono::{DateTime, NaiveDate, Utc};
    use std::collections::BTreeMap;

    fn date(y: i32, m: u32, d: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, d).expect("合法日期")
    }

    fn allocation(category: &str, current_ratio: f64, target_ratio: f64) -> Allocation {
        Allocation {
            category: category.to_owned(),
            value: 0.0,
            current_ratio,
            target_ratio,
        }
    }

    /// 數字都是編的。
    fn sample() -> Loaded {
        let portfolio = Portfolio {
            summary: Summary {
                total_assets: 10_100_000.0,
                stock_value: 0.0,
                total_gain: 0.0,
                gain_rate: 0.0,
                cash_total: 0.0,
                physical_assets: 0.0,
                receivables: 0.0,
                extra: BTreeMap::new(),
            },
            allocations: vec![
                allocation("現金流", 0.30, 0.30),
                allocation("攻擊", 0.30, 0.40),
                allocation("現金", 0.33, 0.15),
            ],
            holdings: vec![],
            asset_history: vec![
                AssetPoint {
                    date: date(2026, 11, 7),
                    total: 10_000_000.0,
                },
                AssetPoint {
                    date: date(2026, 12, 7),
                    total: 10_100_000.0,
                },
            ],
            transactions: vec![],
        };
        let data = SheetData {
            portfolio,
            skipped_foreign_expenses: 0,
        };
        Loaded::new(DateTime::<Utc>::MIN_UTC, data, false, date(2026, 12, 8))
    }

    #[test]
    fn headline_numbers() {
        let loaded = sample();
        let h = headline(&loaded);
        assert_eq!(h.total_assets, 10_100_000.0);
        let rate = h.month_change.expect("有 30 天前的快照");
        assert!((rate - 0.01).abs() < 1e-12, "{rate}");
        // 現金 +18 個百分點，比攻擊的 -10 偏得更多
        let gap = h.largest_gap.expect("有配置");
        assert_eq!(gap.allocation.category, "現金");
        assert_eq!(gap.gap_points, 18.0);
        assert!(gap.is_alert());
        // 沒有消費資料，算不出可撐月數
        assert_eq!(h.runway, None);
    }
}
