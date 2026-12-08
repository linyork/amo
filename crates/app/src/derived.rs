//! 資料進來時一次算完的衍生值（PLAN §6「計算時機」）。
//!
//! 只放**比較貴、而且結果是自己擁有的資料**：
//! 每日序列、回撤、每月收支、生活開銷摘要、分類比較。
//!
//! 借用 `Portfolio` 的計算（`AllocationGap<'a>`、`RebalanceRow<'a>`、`HoldingRow<'a>`）
//! 不放這裡：`Derived` 和 `Portfolio` 會放在同一個 struct，裡面的欄位不能借用隔壁欄位
//! （自我參照）。那些計算只處理 5 類配置、7 檔持倉，每一幀重算也不到一微秒。

use amo_core::cashflow::{
    self, CategoryStat, MonthTotals, SpendingSummary, category_breakdown, monthly_totals,
    spending_summary,
};
use amo_core::model::{AssetPoint, Portfolio};
use amo_core::trend::{
    DrawdownPoint, DrawdownSummary, daily_series, drawdown_series, drawdown_summary,
};
use chrono::NaiveDate;

#[derive(Debug, Clone, PartialEq)]
pub struct Derived {
    /// 算這份衍生值時的「今天」。跨過午夜後要重算（本月會換）。
    pub today: NaiveDate,
    /// 每天一筆的總資產（同一天多筆取最後一筆）
    pub daily: Vec<AssetPoint>,
    /// 回撤面積圖
    pub drawdown: Vec<DrawdownPoint>,
    /// 回撤摘要；沒有快照資料時是 `None`
    pub drawdown_summary: Option<DrawdownSummary>,
    /// 每月收支，補 0 到本月
    pub months: Vec<MonthTotals>,
    /// 收支頁摘要卡片
    pub spending: SpendingSummary,
    /// 消費資料截至日期
    pub latest_expense: Option<NaiveDate>,
    /// 現金可撐幾個月
    pub runway: Option<f64>,
    /// 支出分類（第一層）。下鑽的子分類等使用者點了再算。
    pub categories: Vec<CategoryStat>,
}

impl Derived {
    pub fn compute(portfolio: &Portfolio, today: NaiveDate) -> Self {
        let daily = daily_series(&portfolio.asset_history);
        let months = monthly_totals(&portfolio.transactions, today);
        let spending = spending_summary(&months, today);
        Derived {
            today,
            drawdown: drawdown_series(&daily),
            drawdown_summary: drawdown_summary(&daily),
            runway: cashflow::months_of_runway(portfolio.summary.cash_total, spending.avg_12),
            latest_expense: cashflow::latest_date(&portfolio.transactions),
            categories: category_breakdown(&portfolio.transactions, today, None),
            daily,
            months,
            spending,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use amo_core::model::{Summary, Transaction, TxKind};
    use amo_core::month::YearMonth;
    use std::collections::BTreeMap;

    fn date(y: i32, m: u32, d: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, d).expect("合法日期")
    }

    fn point(y: i32, m: u32, d: u32, total: f64) -> AssetPoint {
        AssetPoint {
            date: date(y, m, d),
            total,
        }
    }

    fn living(y: i32, m: u32, d: u32, amount: f64) -> Transaction {
        Transaction {
            date: date(y, m, d),
            amount,
            kind: TxKind::Living,
            category: "食".to_owned(),
            subcategory: "早餐".to_owned(),
        }
    }

    /// 數字都是編的。
    fn sample() -> Portfolio {
        Portfolio {
            summary: Summary {
                total_assets: 9_000_000.0,
                stock_value: 6_000_000.0,
                total_gain: 1_000_000.0,
                gain_rate: 0.2,
                cash_total: 300_000.0,
                physical_assets: 0.0,
                receivables: 0.0,
                extra: BTreeMap::new(),
            },
            allocations: vec![],
            holdings: vec![],
            asset_history: vec![
                point(2026, 12, 5, 10_000_000.0),
                point(2026, 12, 6, 9_500_000.0),
                point(2026, 12, 6, 9_000_000.0), // 同一天第二筆，取這筆
                point(2026, 12, 7, 9_000_000.0),
            ],
            transactions: vec![
                living(2026, 10, 3, 30_000.0),
                living(2026, 11, 30, 30_000.0),
                living(2026, 12, 1, 5_000.0),
            ],
        }
    }

    #[test]
    fn computes_everything_from_one_portfolio() {
        let today = date(2026, 12, 8);
        let derived = Derived::compute(&sample(), today);

        assert_eq!(derived.daily.len(), 3);
        assert_eq!(derived.drawdown.len(), 3);
        let dd = derived.drawdown_summary.expect("有快照");
        assert_eq!(dd.peak.date, date(2026, 12, 5));
        // 9,000,000 ÷ 10,000,000 − 1 用 f64 算是 -0.09999999999999998，要用容許誤差比
        assert!((dd.current - -0.1).abs() < 1e-12, "{}", dd.current);

        // 10、11、12 月，補到本月
        let months: Vec<YearMonth> = derived.months.iter().map(|m| m.month).collect();
        assert_eq!(
            months,
            [
                YearMonth::new(2026, 10),
                YearMonth::new(2026, 11),
                YearMonth::new(2026, 12)
            ]
        );
        assert_eq!(derived.spending.avg_12, Some(30_000.0));
        assert_eq!(derived.spending.month_to_date, 5_000.0);
        assert_eq!(derived.runway, Some(10.0));
        assert_eq!(derived.latest_expense, Some(date(2026, 12, 1)));
        assert_eq!(derived.categories.len(), 1);
        assert_eq!(derived.today, today);
    }

    #[test]
    fn empty_portfolio_does_not_panic() {
        let empty = Portfolio {
            asset_history: vec![],
            transactions: vec![],
            ..sample()
        };
        let derived = Derived::compute(&empty, date(2026, 12, 8));
        assert!(derived.daily.is_empty());
        assert_eq!(derived.drawdown_summary, None);
        assert_eq!(derived.spending.avg_12, None);
        assert_eq!(derived.runway, None);
    }
}
