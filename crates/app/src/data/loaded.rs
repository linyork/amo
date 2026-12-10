//! 資料進來時一次算完的衍生值（PLAN §6「計算時機」）。
//!
//! 只放**比較貴、而且結果是自己擁有的資料**：
//! 每日序列、回撤、每月收支、生活開銷摘要、分類比較。
//!
//! 借用 `Portfolio` 的計算（`AllocationGap<'a>`、`RebalanceRow<'a>`、`HoldingRow<'a>`）
//! 不放這裡：`Derived` 和 `Portfolio` 會放在同一個 struct，裡面的欄位不能借用隔壁欄位
//! （自我參照）。那些計算只處理 5 類配置、7 檔持倉，每一幀重算也不到一微秒。

use amo_core::cashflow::{
    self, CategoryStat, MonthTotals, Reserve, SpendingSummary, category_breakdown, monthly_totals,
    spending_summary,
};
use amo_core::freedom::{FreedomProgress, freedom_progress};
use amo_core::health::{self, Issue};
use amo_core::model::{AssetPoint, Portfolio};
use amo_core::trend::{
    DrawdownPoint, DrawdownSummary, daily_series, drawdown_series, drawdown_summary,
};
use amo_sheets::SheetData;
use chrono::{DateTime, NaiveDate, Utc};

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
    /// 財務自由進度；沒有完整月的支出資料時是 `None`
    pub freedom: Option<FreedomProgress>,
    /// 支出分類（第一層）。下鑽的子分類等使用者點了再算。
    pub categories: Vec<CategoryStat>,
    /// 資料健康檢查（快照、消費太久沒更新）。和「今天」有關，所以跟著跨午夜重算。
    pub health: Vec<Issue>,
}

impl Derived {
    /// 從原始資料一次算完。`today` 決定「本月」是哪個月。
    pub fn compute(portfolio: &Portfolio, today: NaiveDate) -> Self {
        let daily = daily_series(&portfolio.asset_history);
        let months = monthly_totals(&portfolio.transactions, today);
        let spending = spending_summary(&months, today);
        Derived {
            today,
            drawdown: drawdown_series(&daily),
            drawdown_summary: drawdown_summary(&daily),
            runway: cashflow::months_of_runway(portfolio.summary.cash_total, spending.avg_12),
            freedom: freedom_progress(portfolio.summary.total_assets, &spending),
            latest_expense: cashflow::latest_date(&portfolio.transactions),
            categories: category_breakdown(&portfolio.transactions, today, None),
            health: health::check(&portfolio.asset_history, &portfolio.transactions, today),
            daily,
            months,
            spending,
        }
    }
}

/// 畫面上的一份資料：原始資料＋衍生值＋它是什麼時候抓的。
#[derive(Debug)]
pub struct Loaded {
    pub fetched_at: DateTime<Utc>,
    /// 來自本機快取（還沒被最新資料取代）
    pub from_cache: bool,
    pub data: SheetData,
    pub derived: Derived,
}

impl Loaded {
    /// 包好一份畫面用的資料，並立刻算好衍生值。
    ///
    /// `from_cache`：這份資料來自本機快取（畫面上會標「（快取）」）。
    pub fn new(
        fetched_at: DateTime<Utc>,
        data: SheetData,
        from_cache: bool,
        today: NaiveDate,
    ) -> Self {
        // compute 只「借」data.portfolio 一下，算完就還；derived 裡沒有任何借用，
        // 所以下一行可以把 data 整個搬進 Loaded。如果 derived 借用了 data，
        // 把 data 搬進 Loaded 會讓那個借用失效，編譯器會報 E0505（借用中不能搬走）。
        let derived = Derived::compute(&data.portfolio, today);
        Loaded {
            fetched_at,
            from_cache,
            data,
            derived,
        }
    }

    /// 跨過午夜時「本月」可能換了，用新的 today 重算。日期沒變就什麼都不做。
    pub fn refresh_today(&mut self, today: NaiveDate) {
        if self.derived.today != today {
            self.derived = Derived::compute(&self.data.portfolio, today);
        }
    }

    /// 用 `months` 個月試算準備金與可動用現金。
    ///
    /// 準備金月數是使用者在畫面上切換的，所以不放進 `Derived`，每次要用時現算（只是一次乘法）。
    pub fn reserve(&self, months: u32) -> Reserve {
        cashflow::reserve(
            self.data.portfolio.summary.cash_total,
            self.derived.spending.avg_12,
            months,
        )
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
        // 快照到 12/07、消費到 12/01，今天 12/08：都不算太舊
        assert_eq!(derived.health, []);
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
        assert_eq!(derived.health, [Issue::NoSnapshots, Issue::NoExpenses]);
    }

    #[test]
    fn crossing_into_new_month_recomputes() {
        let data = SheetData {
            portfolio: sample(),
            skipped_foreign_expenses: 0,
        };
        let fetched_at = chrono::DateTime::<Utc>::MIN_UTC;
        // 11/30 那天打開：本月是 11 月，months 只到 11 月
        let mut loaded = Loaded::new(fetched_at, data, true, date(2026, 11, 30));
        let last = loaded.derived.months.last().map(|m| m.month);
        assert_eq!(last, Some(YearMonth::new(2026, 11)));

        // 放著不關，過了午夜到 12/1
        loaded.refresh_today(date(2026, 12, 1));
        let last = loaded.derived.months.last().map(|m| m.month);
        assert_eq!(last, Some(YearMonth::new(2026, 12)));
        assert_eq!(loaded.derived.today, date(2026, 12, 1));
    }
}
