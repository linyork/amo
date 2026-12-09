//! 每月彙總：把消費紀錄依月份加總成生活支出、一次性支出、薪資。

use std::collections::BTreeMap;

use chrono::NaiveDate;

use crate::model::{Transaction, TxKind};
use crate::month::YearMonth;

/// 一個月的收支合計（元）。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MonthTotals {
    pub month: YearMonth,
    /// 生活支出，已扣掉退款
    pub living: f64,
    /// 一次性支出
    pub one_off: f64,
    /// 薪資收入
    pub salary: f64,
}

impl MonthTotals {
    fn zero(month: YearMonth) -> Self {
        Self {
            month,
            living: 0.0,
            one_off: 0.0,
            salary: 0.0,
        }
    }
}

/// 從第一筆紀錄的月份到本月，**每個月都有一列**，依月份排序；沒有紀錄的月份是 0。
///
/// - 晚於本月的紀錄（日期打錯之類）不列入。
/// - 沒有任何紀錄時，只回傳本月一列 0。
pub fn monthly_totals(txs: &[Transaction], today: NaiveDate) -> Vec<MonthTotals> {
    let current = YearMonth::from_date(today);
    let first = txs
        .iter()
        .map(|t| YearMonth::from_date(t.date))
        .min()
        .map_or(current, |m| m.min(current));

    // 先替每個月放一列 0，再把紀錄加進去：缺的月份自然就是 0
    let mut by_month: BTreeMap<YearMonth, MonthTotals> = first
        .through(current)
        .map(|m| (m, MonthTotals::zero(m)))
        .collect();

    for tx in txs {
        // 晚於本月的月份不在 map 裡，查不到就略過
        let Some(row) = by_month.get_mut(&YearMonth::from_date(tx.date)) else {
            continue;
        };
        match tx.kind {
            TxKind::Living => row.living += tx.amount,
            TxKind::Refund => row.living -= tx.amount,
            TxKind::OneOff => row.one_off += tx.amount,
            TxKind::Salary => row.salary += tx.amount,
        }
    }

    by_month.into_values().collect()
}

/// 最近 `n` 個月（含本月），給每月堆疊長條圖用。
///
/// `months` 必須是 [`monthly_totals`] 的輸出（依月份排序）。不足 `n` 個月時回傳全部。
pub fn recent_months(months: &[MonthTotals], n: usize) -> &[MonthTotals] {
    &months[months.len().saturating_sub(n)..]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_util::{assert_close, d, living, monthly_living, tx};

    const TODAY: &str = "2026-12-08";

    #[test]
    fn monthly_totals_fills_gaps_up_to_current_month() {
        // 9 月有紀錄、10 月沒有、11 月有、12 月（本月）沒有
        let txs = [living("2026-09-03", 100.0), living("2026-11-20", 300.0)];
        let months = monthly_totals(&txs, d(TODAY));
        let labels: Vec<String> = months.iter().map(|m| m.month.to_string()).collect();
        assert_eq!(labels, ["2026-09", "2026-10", "2026-11", "2026-12"]);
        assert_close(months[1].living, 0.0);
        assert_close(months[3].living, 0.0);
    }

    #[test]
    fn monthly_totals_applies_kinds() {
        let txs = [
            tx("2026-11-01", 1_000.0, TxKind::Living, "食", "晚餐"),
            tx("2026-11-02", 200.0, TxKind::Refund, "購物", "退貨"),
            tx("2026-11-03", 30_000.0, TxKind::OneOff, "住", "家電"),
            tx("2026-11-05", 77_199.0, TxKind::Salary, "工資", ""),
        ];
        let m = monthly_totals(&txs, d(TODAY))[0];
        assert_close(m.living, 800.0);
        assert_close(m.one_off, 30_000.0);
        assert_close(m.salary, 77_199.0);
    }

    #[test]
    fn monthly_totals_ignores_future_months() {
        let txs = [living("2026-12-01", 50.0), living("2027-01-01", 999.0)];
        let months = monthly_totals(&txs, d(TODAY));
        assert_eq!(months.len(), 1);
        assert_close(months[0].living, 50.0);
    }

    #[test]
    fn monthly_totals_without_data_is_current_month_zero() {
        let months = monthly_totals(&[], d(TODAY));
        assert_eq!(months, [MonthTotals::zero(YearMonth::new(2026, 12))]);
    }

    #[test]
    fn recent_months_takes_tail() {
        let txs = monthly_living(YearMonth::new(2024, 1), &[1.0; 30]);
        let months = monthly_totals(&txs, d(TODAY));
        let recent = recent_months(&months, 24);
        assert_eq!(recent.len(), 24);
        assert_eq!(
            recent.last().map(|m| m.month),
            Some(YearMonth::new(2026, 12))
        );
    }
}
