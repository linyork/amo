//! 總資產走勢：每日序列、期間變化、回撤（PLAN §5）。

use std::collections::BTreeMap;

use chrono::{Days, NaiveDate};

use crate::model::AssetPoint;

/// 把快照整理成「一天一筆、依日期排序」的序列。
///
/// 同一天出現多列時取**最後一列**（PLAN §3.2）。
/// `BTreeMap::insert` 遇到重複的 key 會覆蓋舊值，而且 key 本身就是排好序的，
/// 所以「照原順序逐筆 insert」剛好就是「同日取最後一筆＋依日期排序」。
pub fn daily_series(points: &[AssetPoint]) -> Vec<AssetPoint> {
    let by_date: BTreeMap<NaiveDate, f64> = points.iter().map(|p| (p.date, p.total)).collect();
    by_date
        .into_iter()
        .map(|(date, total)| AssetPoint { date, total })
        .collect()
}

/// 走勢圖的期間切換。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Period {
    OneMonth,
    ThreeMonths,
    #[default]
    OneYear,
    All,
}

impl Period {
    /// 按鈕的顯示順序
    pub const ALL: [Period; 4] = [
        Period::OneMonth,
        Period::ThreeMonths,
        Period::OneYear,
        Period::All,
    ];

    /// 按鈕上的文字
    pub fn label(self) -> &'static str {
        match self {
            Period::OneMonth => "1 月",
            Period::ThreeMonths => "3 月",
            Period::OneYear => "1 年",
            Period::All => "全部",
        }
    }

    /// 往回看幾天；`All` 沒有天數（直接對比第一筆）。
    fn lookback_days(self) -> Option<u64> {
        match self {
            Period::OneMonth => Some(30),
            Period::ThreeMonths => Some(91),
            Period::OneYear => Some(365),
            Period::All => None,
        }
    }
}

/// 找出期間的「起點」在序列中的索引。
///
/// 規則：最新一筆往回推 N 天，取**當天或之前最近的一筆**；
/// 資料不夠久（起點之前沒有任何資料）就取最早一筆。`All` 直接取第一筆。
/// `series` 必須已依日期排序（`daily_series` 的輸出）。
fn base_index(series: &[AssetPoint], period: Period) -> usize {
    let (Some(latest), Some(days)) = (series.last(), period.lookback_days()) else {
        return 0;
    };
    let Some(target) = latest.date.checked_sub_days(Days::new(days)) else {
        return 0;
    };
    // partition_point：已排序的 slice 上二分搜尋，回傳「date <= target」的筆數。
    // 筆數是 0 代表起點之前沒資料 → 用最早一筆（索引 0）；否則最後一筆符合的是 n - 1。
    let n = series.partition_point(|p| p.date <= target);
    n.saturating_sub(1)
}

/// 期間內的資料（給走勢圖畫線用）。
///
/// 回傳的是 `series` 的一段「切片」，沒有複製任何資料。
/// 編譯器靠生命週期省略規則推得出：回傳的切片借自 `series`，所以不能活得比 `series` 久。
pub fn window(series: &[AssetPoint], period: Period) -> &[AssetPoint] {
    &series[base_index(series, period)..]
}

/// 期間變化：最新一筆對比期間起點。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PeriodChange {
    pub from: AssetPoint,
    pub to: AssetPoint,
    /// 變化金額
    pub amount: f64,
    /// 變化率（小數）；起點是 0 時算不出來
    pub rate: Option<f64>,
}

/// 期間變化。序列是空的就回傳 `None`。
pub fn period_change(series: &[AssetPoint], period: Period) -> Option<PeriodChange> {
    let to = *series.last()?;
    let from = series[base_index(series, period)];
    let amount = to.total - from.total;
    let rate = (from.total != 0.0).then(|| amount / from.total);
    Some(PeriodChange {
        from,
        to,
        amount,
        rate,
    })
}

/// 某一天的回撤。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DrawdownPoint {
    pub date: NaiveDate,
    /// 當天總資產 ÷ 到當天為止的歷史最高 − 1；永遠 ≤ 0
    pub drawdown: f64,
}

/// 回撤序列（給回撤面積圖用）。
pub fn drawdown_series(series: &[AssetPoint]) -> Vec<DrawdownPoint> {
    series
        .iter()
        // scan 像是「帶著狀態的 map」：peak 是一路累積的歷史最高。
        .scan(f64::NEG_INFINITY, |peak, p| {
            *peak = peak.max(p.total);
            Some(DrawdownPoint {
                date: p.date,
                drawdown: ratio_below_peak(p.total, *peak),
            })
        })
        .collect()
}

fn ratio_below_peak(total: f64, peak: f64) -> f64 {
    if peak > 0.0 { total / peak - 1.0 } else { 0.0 }
}

/// 回撤區塊需要的所有數字。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DrawdownSummary {
    /// 目前距高點（小數，≤ 0）
    pub current: f64,
    /// 目前距高點的金額（≤ 0）
    pub current_amount: f64,
    /// 歷史高點與日期
    pub peak: AssetPoint,
    /// 最大回撤與發生日期（谷底那天）
    pub max: DrawdownPoint,
}

/// 回撤摘要。序列是空的就回傳 `None`。
pub fn drawdown_summary(series: &[AssetPoint]) -> Option<DrawdownSummary> {
    let latest = *series.last()?;
    // 歷史高點：同值時取最早那天（max_by 遇到相等會留後者，所以比較時把日期反過來）。
    let peak = *series
        .iter()
        .max_by(|a, b| a.total.total_cmp(&b.total).then(b.date.cmp(&a.date)))?;
    // 最大回撤：同值時取最早那天。
    let max = drawdown_series(series)
        .into_iter()
        .min_by(|a, b| a.drawdown.total_cmp(&b.drawdown).then(a.date.cmp(&b.date)))?;
    Some(DrawdownSummary {
        current: ratio_below_peak(latest.total, peak.total),
        current_amount: latest.total - peak.total,
        peak,
        max,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_util::{assert_close, d};

    fn p(date: &str, total: f64) -> AssetPoint {
        AssetPoint {
            date: d(date),
            total,
        }
    }

    // ── daily_series ─────────────────────────────────────

    #[test]
    fn daily_series_keeps_last_row_of_same_day() {
        let raw = [
            p("2026-12-05", 14_000_000.0),
            p("2026-12-05", 14_273_400.0), // 同一天的第二列 → 這筆勝出
            p("2026-12-06", 14_273_400.0),
        ];
        let series = daily_series(&raw);
        assert_eq!(series.len(), 2);
        assert_eq!(series[0], p("2026-12-05", 14_273_400.0));
    }

    #[test]
    fn daily_series_sorts_by_date() {
        let raw = [
            p("2026-12-07", 3.0),
            p("2026-12-05", 1.0),
            p("2026-12-06", 2.0),
        ];
        let dates: Vec<_> = daily_series(&raw).iter().map(|p| p.date).collect();
        assert_eq!(dates, [d("2026-12-05"), d("2026-12-06"), d("2026-12-07")]);
    }

    // ── period_change ────────────────────────────────────

    /// 2025-12-01 ~ 2026-12-07 之間零星幾筆，日期刻意不連續。
    fn sample() -> Vec<AssetPoint> {
        vec![
            p("2025-12-01", 10_000_000.0),
            p("2025-12-10", 11_000_000.0),
            p("2026-09-01", 12_000_000.0),
            p("2026-11-07", 13_000_000.0),
            p("2026-11-08", 13_500_000.0),
            p("2026-12-07", 14_000_000.0),
        ]
    }

    #[test]
    fn one_month_uses_exact_day_when_present() {
        // 2026-12-07 − 30 天 = 2026-11-07，當天剛好有資料 → 就用它
        let c = period_change(&sample(), Period::OneMonth).expect("非空序列");
        assert_eq!(c.from.date, d("2026-11-07"));
        assert_close(c.amount, 1_000_000.0);
        assert_close(c.rate.expect("起點非 0"), 1.0 / 13.0);
    }

    #[test]
    fn three_months_takes_nearest_earlier_point() {
        // 2026-12-07 − 91 天 = 2026-09-07 → 之前最近的是 09-01
        let c = period_change(&sample(), Period::ThreeMonths).expect("非空序列");
        assert_eq!(c.from.date, d("2026-09-01"));
    }

    #[test]
    fn one_year_target_on_a_gap_takes_earlier_point() {
        // 2026-12-07 − 365 天 = 2025-12-07 → 之前最近的是 2025-12-01（不是之後的 12-10）
        let c = period_change(&sample(), Period::OneYear).expect("非空序列");
        assert_eq!(c.from.date, d("2025-12-01"));
    }

    #[test]
    fn not_enough_history_falls_back_to_earliest() {
        let short = [p("2026-11-20", 100.0), p("2026-12-07", 110.0)];
        let c = period_change(&short, Period::OneYear).expect("非空序列");
        assert_eq!(c.from.date, d("2026-11-20"));
        assert_close(c.rate.expect("起點非 0"), 0.1);
    }

    #[test]
    fn all_compares_with_first_point() {
        let c = period_change(&sample(), Period::All).expect("非空序列");
        assert_eq!(c.from.date, d("2025-12-01"));
        assert_close(c.amount, 4_000_000.0);
    }

    #[test]
    fn empty_series_has_no_change() {
        assert_eq!(period_change(&[], Period::OneYear), None);
    }

    #[test]
    fn zero_base_has_amount_but_no_rate() {
        let s = [p("2026-12-01", 0.0), p("2026-12-07", 500.0)];
        let c = period_change(&s, Period::All).expect("非空序列");
        assert_close(c.amount, 500.0);
        assert_eq!(c.rate, None);
    }

    #[test]
    fn window_starts_at_base_point() {
        let s = sample();
        let w = window(&s, Period::ThreeMonths);
        assert_eq!(w.first().map(|p| p.date), Some(d("2026-09-01")));
        assert_eq!(w.len(), 4);
    }

    // ── drawdown ─────────────────────────────────────────

    fn bumpy() -> Vec<AssetPoint> {
        vec![
            p("2026-01-01", 100.0),
            p("2026-02-01", 120.0), // 高點
            p("2026-03-01", 90.0),  // 谷底：90/120 − 1 = −25%
            p("2026-04-01", 110.0), // 反彈但沒破高
        ]
    }

    #[test]
    fn drawdown_series_uses_running_peak() {
        let dd: Vec<f64> = drawdown_series(&bumpy())
            .iter()
            .map(|x| x.drawdown)
            .collect();
        assert_close(dd[0], 0.0);
        assert_close(dd[1], 0.0);
        assert_close(dd[2], -0.25);
        assert_close(dd[3], 110.0 / 120.0 - 1.0);
    }

    #[test]
    fn drawdown_summary_reports_current_peak_and_max() {
        let s = drawdown_summary(&bumpy()).expect("非空序列");
        assert_close(s.current, 110.0 / 120.0 - 1.0);
        assert_close(s.current_amount, -10.0);
        assert_eq!(s.peak, p("2026-02-01", 120.0));
        assert_eq!(s.max.date, d("2026-03-01"));
        assert_close(s.max.drawdown, -0.25);
    }

    #[test]
    fn at_new_high_current_drawdown_is_zero() {
        let s = [
            p("2026-01-01", 100.0),
            p("2026-02-01", 80.0),
            p("2026-03-01", 130.0),
        ];
        let summary = drawdown_summary(&s).expect("非空序列");
        assert_close(summary.current, 0.0);
        assert_eq!(summary.peak.date, d("2026-03-01"));
        // 最大回撤仍記得過去那次 −20%
        assert_close(summary.max.drawdown, -0.2);
    }

    #[test]
    fn equal_peaks_report_earliest_date() {
        let s = [p("2026-01-01", 100.0), p("2026-02-01", 100.0)];
        let summary = drawdown_summary(&s).expect("非空序列");
        assert_eq!(summary.peak.date, d("2026-01-01"));
    }

    #[test]
    fn empty_series_has_no_drawdown() {
        assert_eq!(drawdown_summary(&[]), None);
    }
}
