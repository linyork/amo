//! 生活開銷摘要：收支頁上方那排數字卡片。

use chrono::NaiveDate;

use super::MonthTotals;
use crate::model::Transaction;
use crate::month::YearMonth;

/// 近 3 月平均比近 12 月平均高出這個比例（小數）就警示。
pub const RECENT_SPENDING_ALERT: f64 = 0.15;

/// 收支頁的生活開銷摘要。金額單位是元。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpendingSummary {
    /// 近 12 個完整月的生活支出月平均；一個完整月都沒有時是 `None`
    pub avg_12: Option<f64>,
    /// 同一段期間（近 12 個完整月）的一次性支出合計
    pub one_off_12: f64,
    /// 近 3 個完整月的生活支出月平均；一個完整月都沒有時是 `None`
    pub avg_3: Option<f64>,
    /// 近 3 月平均對比近 12 月平均的變化率（小數）；任一個算不出來或近 12 月是 0 時是 `None`
    pub change_3_vs_12: Option<f64>,
    /// 本月到目前的生活支出
    pub month_to_date: f64,
}

impl SpendingSummary {
    /// 近 3 月比近 12 月高出 [`RECENT_SPENDING_ALERT`] 以上。
    pub fn is_spending_up(&self) -> bool {
        self.change_3_vs_12
            .is_some_and(|c| c > RECENT_SPENDING_ALERT)
    }
}

/// 從每月彙總算出摘要。`months` 必須是 [`super::monthly_totals`] 的輸出。
///
/// 平均的分母是「實際有的完整月數」：資料只有 2 個完整月時，近 12 月平均就是那 2 個月的平均。
pub fn spending_summary(months: &[MonthTotals], today: NaiveDate) -> SpendingSummary {
    let current = YearMonth::from_date(today);
    let last_12 = complete_months(months, current, 12);
    let avg_12 = living_average(last_12);
    let avg_3 = living_average(complete_months(months, current, 3));
    let change_3_vs_12 = match (avg_3, avg_12) {
        (Some(a3), Some(a12)) if a12 != 0.0 => Some(a3 / a12 - 1.0),
        _ => None,
    };
    let month_to_date = months
        .iter()
        .find(|m| m.month == current)
        .map_or(0.0, |m| m.living);

    SpendingSummary {
        avg_12,
        one_off_12: last_12.iter().map(|m| m.one_off).sum(),
        avg_3,
        change_3_vs_12,
        month_to_date,
    }
}

/// 資料截至日期：消費紀錄中最新的一天。沒有紀錄時是 `None`。
pub fn latest_date(txs: &[Transaction]) -> Option<NaiveDate> {
    txs.iter().map(|t| t.date).max()
}

/// 本月之前、最近 `n` 個**完整**月份。
fn complete_months(months: &[MonthTotals], current: YearMonth, n: usize) -> &[MonthTotals] {
    // months 依月份排序：partition_point 二分搜尋出「早於本月」的筆數
    let end = months.partition_point(|m| m.month < current);
    &months[end.saturating_sub(n)..end]
}

/// 生活支出的月平均；`months` 是空的就是 `None`。
fn living_average(months: &[MonthTotals]) -> Option<f64> {
    if months.is_empty() {
        return None;
    }
    let sum: f64 = months.iter().map(|m| m.living).sum();
    Some(sum / months.len() as f64)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cashflow::monthly_totals;
    use crate::model::TxKind;
    use crate::test_util::{assert_close, d, living, monthly_living, tx};

    const TODAY: &str = "2026-12-08";

    #[test]
    fn summary_excludes_current_month_from_averages() {
        // 2025-12 ~ 2026-11 共 12 個完整月，每月 20,000；後 3 個月改成 26,000
        let mut amounts = [20_000.0; 12];
        amounts[9..].fill(26_000.0);
        let mut txs = monthly_living(YearMonth::new(2025, 12), &amounts);
        txs.push(living("2026-12-03", 5_000.0)); // 本月（未完）
        txs.push(tx("2026-06-10", 40_000.0, TxKind::OneOff, "住", "冷氣"));

        let s = spending_summary(&monthly_totals(&txs, d(TODAY)), d(TODAY));
        assert_close(
            s.avg_12.expect("有 12 個完整月"),
            (20_000.0 * 9.0 + 26_000.0 * 3.0) / 12.0,
        );
        assert_close(s.avg_3.expect("有 3 個完整月"), 26_000.0);
        assert_close(s.one_off_12, 40_000.0);
        assert_close(s.month_to_date, 5_000.0);
        // 26,000 / 21,500 − 1 ≈ +20.9% → 警示
        assert!(s.is_spending_up());
    }

    #[test]
    fn summary_with_fewer_than_12_months_divides_by_available() {
        // 只有 2026-10、2026-11 兩個完整月
        let txs = monthly_living(YearMonth::new(2026, 10), &[10_000.0, 20_000.0]);
        let s = spending_summary(&monthly_totals(&txs, d(TODAY)), d(TODAY));
        assert_close(s.avg_12.expect("有完整月"), 15_000.0);
    }

    #[test]
    fn summary_without_complete_months_has_no_average() {
        let txs = [living("2026-12-01", 500.0)];
        let s = spending_summary(&monthly_totals(&txs, d(TODAY)), d(TODAY));
        assert_eq!(s.avg_12, None);
        assert_eq!(s.change_3_vs_12, None);
        assert!(!s.is_spending_up());
    }

    #[test]
    fn latest_date_is_data_as_of() {
        let txs = [living("2026-11-30", 1.0), living("2026-11-02", 1.0)];
        assert_eq!(latest_date(&txs), Some(d("2026-11-30")));
        assert_eq!(latest_date(&[]), None);
    }
}
