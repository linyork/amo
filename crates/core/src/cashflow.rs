//! 收支：每月彙總、生活開銷摘要、可撐月數、準備金、分類比較（PLAN §4 收支、§5）。
//!
//! 「本月」= `today` 所在的月份，視為未完成；所有平均只算本月之前的完整月份。
//! `today` 由 app 傳入（core 讀不到系統時間）。

use std::collections::BTreeMap;

use chrono::NaiveDate;

use crate::model::{Transaction, TxKind};
use crate::month::YearMonth;

// ── 每月彙總 ───────────────────────────────────────────────

/// 一個月的收支合計。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MonthTotals {
    pub month: YearMonth,
    /// 生活支出（已扣掉退款）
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

/// 每月彙總：從第一筆紀錄的月份到本月，**每個月都有一列**（沒紀錄的月份補 0）。
///
/// 晚於本月的紀錄（日期打錯之類）不列入。沒有任何紀錄時只回傳本月一列 0。
pub fn monthly_totals(txs: &[Transaction], today: NaiveDate) -> Vec<MonthTotals> {
    let current = YearMonth::from_date(today);
    let first = txs
        .iter()
        .map(|t| YearMonth::from_date(t.date))
        .min()
        .map_or(current, |m| m.min(current));

    // 先把每個月都放一列 0，再把紀錄加進去：補 0 就自然完成了
    let mut by_month: BTreeMap<YearMonth, MonthTotals> = first
        .through(current)
        .map(|m| (m, MonthTotals::zero(m)))
        .collect();

    for tx in txs {
        // get_mut 拿到「可修改的借用」；超出範圍（晚於本月）的月份查不到，就略過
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

/// 最近 `n` 個月（含本月），給每月堆疊長條圖用。`months` 須為 `monthly_totals` 的輸出。
pub fn recent_months(months: &[MonthTotals], n: usize) -> &[MonthTotals] {
    &months[months.len().saturating_sub(n)..]
}

/// 本月之前、最近 `n` 個**完整**月份。
fn complete_months(months: &[MonthTotals], current: YearMonth, n: usize) -> &[MonthTotals] {
    let end = months.partition_point(|m| m.month < current);
    &months[end.saturating_sub(n)..end]
}

/// 生活支出的月平均。分母是「實際有的完整月數」（不滿 n 個月時不硬除以 n）；一個完整月都沒有就是 `None`。
fn living_average(months: &[MonthTotals]) -> Option<f64> {
    if months.is_empty() {
        return None;
    }
    let sum: f64 = months.iter().map(|m| m.living).sum();
    Some(sum / months.len() as f64)
}

// ── 生活開銷摘要 ───────────────────────────────────────────

/// 近 3 月平均比近 12 月平均高出這個比例就警示。
pub const RECENT_SPENDING_ALERT: f64 = 0.15;

/// 收支頁上方的摘要卡片。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpendingSummary {
    /// 近 12 個完整月的生活支出月平均
    pub avg_12: Option<f64>,
    /// 同一段期間的一次性支出合計
    pub one_off_12: f64,
    /// 近 3 個完整月的生活支出月平均
    pub avg_3: Option<f64>,
    /// 近 3 月平均對比近 12 月平均的變化率（小數）
    pub change_3_vs_12: Option<f64>,
    /// 本月到目前的生活支出
    pub month_to_date: f64,
}

impl SpendingSummary {
    /// 近 3 月比近 12 月高出 15% 以上
    pub fn is_spending_up(&self) -> bool {
        self.change_3_vs_12
            .is_some_and(|c| c > RECENT_SPENDING_ALERT)
    }
}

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

/// 資料截至日期：消費紀錄中最新的一天。
pub fn latest_date(txs: &[Transaction]) -> Option<NaiveDate> {
    txs.iter().map(|t| t.date).max()
}

// ── 可撐月數、準備金 ──────────────────────────────────────

/// 可撐月數 = 現金合計 ÷ 近 12 月平均生活支出。平均算不出來或 ≤ 0 時是 `None`。
pub fn months_of_runway(cash_total: f64, avg_12: Option<f64>) -> Option<f64> {
    avg_12.filter(|avg| *avg > 0.0).map(|avg| cash_total / avg)
}

/// 準備金月數的選項，預設 12。
pub const RESERVE_MONTH_OPTIONS: [u32; 5] = [0, 6, 12, 18, 24];
pub const DEFAULT_RESERVE_MONTHS: u32 = 12;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Reserve {
    pub months: u32,
    /// 準備金 = 月數 × 近 12 月平均生活支出
    pub amount: f64,
    /// 可動用現金 = 現金合計 − 準備金；可能是負的（UI 要警示）
    pub available_cash: f64,
}

/// 平均算不出來（完全沒有完整月份）時，準備金視為 0。
pub fn reserve(cash_total: f64, avg_12: Option<f64>, months: u32) -> Reserve {
    let amount = f64::from(months) * avg_12.unwrap_or(0.0);
    Reserve {
        months,
        amount,
        available_cash: cash_total - amount,
    }
}

// ── 分類比較 ───────────────────────────────────────────────

/// 支出分類表的一列（或下鑽後的子分類一列）。
#[derive(Debug, Clone, PartialEq)]
pub struct CategoryStat {
    /// 分類名稱（下鑽時是子分類；子分類可能是空字串）
    pub name: String,
    /// 近 12 個完整月的合計
    pub recent_total: f64,
    /// 占比：占同層所有分類近 12 月合計的比例
    pub share: f64,
    /// 月均 = 近 12 月合計 ÷ 12
    pub monthly_avg: f64,
    /// 比前 12 月的變化率；前 12 月資料不足 12 個月或為 0 時是 `None`（顯示「—」）
    pub change: Option<f64>,
}

/// 支出分類比較：近 12 個完整月 vs 再前 12 個月。只算生活支出（含退款扣減）。
///
/// - `within = None`：依 `分類` 分組（例如 食、行、住）
/// - `within = Some("食")`：只看 `食` 這個分類，依 `子分類` 分組（早餐、午餐、零食…）
///
/// 結果依近 12 月合計由大到小排序。
pub fn category_breakdown(
    txs: &[Transaction],
    today: NaiveDate,
    within: Option<&str>,
) -> Vec<CategoryStat> {
    let current = YearMonth::from_date(today);
    let recent_start = current.minus(12);
    let previous_start = current.minus(24);

    // 「前 12 月」要有完整 12 個月的資料：第一筆紀錄必須不晚於那段期間的第一個月
    let has_full_previous = txs
        .iter()
        .map(|t| YearMonth::from_date(t.date))
        .min()
        .is_some_and(|first| first <= previous_start);

    // key 是借自 txs 的 &str：分組時不必為每筆紀錄複製一份字串
    let mut groups: BTreeMap<&str, (f64, f64)> = BTreeMap::new();
    for tx in txs {
        let signed = match tx.kind {
            TxKind::Living => tx.amount,
            TxKind::Refund => -tx.amount,
            TxKind::OneOff | TxKind::Salary => continue,
        };
        let key = match within {
            None => tx.category.as_str(),
            Some(category) if tx.category == category => tx.subcategory.as_str(),
            Some(_) => continue,
        };
        let month = YearMonth::from_date(tx.date);
        let (recent, previous) = groups.entry(key).or_insert((0.0, 0.0));
        if (recent_start..current).contains(&month) {
            *recent += signed;
        } else if (previous_start..recent_start).contains(&month) {
            *previous += signed;
        }
    }

    let total_recent: f64 = groups.values().map(|(recent, _)| recent).sum();
    let mut stats: Vec<CategoryStat> = groups
        .into_iter()
        .filter(|(_, (recent, previous))| *recent != 0.0 || *previous != 0.0)
        .map(|(name, (recent, previous))| CategoryStat {
            name: name.to_owned(),
            recent_total: recent,
            share: if total_recent != 0.0 {
                recent / total_recent
            } else {
                0.0
            },
            monthly_avg: recent / 12.0,
            change: (has_full_previous && previous != 0.0).then(|| recent / previous - 1.0),
        })
        .collect();

    stats.sort_by(|a, b| {
        b.recent_total
            .total_cmp(&a.recent_total)
            .then_with(|| a.name.cmp(&b.name))
    });
    stats
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_util::{assert_close, d};

    const TODAY: &str = "2026-12-08";

    fn tx(date: &str, amount: f64, kind: TxKind, category: &str, sub: &str) -> Transaction {
        Transaction {
            date: d(date),
            amount,
            kind,
            category: category.to_owned(),
            subcategory: sub.to_owned(),
        }
    }

    fn living(date: &str, amount: f64) -> Transaction {
        tx(date, amount, TxKind::Living, "食", "午餐")
    }

    /// 每個月 15 號記一筆生活支出：`amounts[0]` 是 `first` 那個月，依序往後。
    fn monthly_living(first: YearMonth, amounts: &[f64]) -> Vec<Transaction> {
        let mut month = first;
        let mut txs = Vec::new();
        for &amount in amounts {
            let date = format!("{month}-15");
            txs.push(living(&date, amount));
            month = month.next();
        }
        txs
    }

    // ── monthly_totals ───────────────────────────────────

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

    // ── spending_summary ─────────────────────────────────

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

    // ── runway / reserve ─────────────────────────────────

    #[test]
    fn runway_is_cash_over_average() {
        assert_close(
            months_of_runway(2_877_316.0, Some(25_000.0)).expect("平均 > 0"),
            2_877_316.0 / 25_000.0,
        );
        assert_eq!(months_of_runway(2_877_316.0, None), None);
        assert_eq!(months_of_runway(2_877_316.0, Some(0.0)), None);
    }

    #[test]
    fn reserve_and_available_cash() {
        let r = reserve(2_877_316.0, Some(25_000.0), 12);
        assert_close(r.amount, 300_000.0);
        assert_close(r.available_cash, 2_577_316.0);
    }

    #[test]
    fn available_cash_can_be_negative() {
        let r = reserve(100_000.0, Some(25_000.0), 24);
        assert_close(r.available_cash, -500_000.0);
    }

    #[test]
    fn reserve_without_average_is_zero() {
        let r = reserve(100_000.0, None, 12);
        assert_close(r.amount, 0.0);
        assert_close(r.available_cash, 100_000.0);
    }

    // ── category_breakdown ───────────────────────────────

    /// 前 12 月（2024-12 ~ 2025-11）與近 12 月（2025-12 ~ 2026-11）各放幾筆。
    fn two_years() -> Vec<Transaction> {
        vec![
            // 前 12 月
            tx("2024-12-05", 12_000.0, TxKind::Living, "食", "午餐"),
            tx("2025-06-05", 6_000.0, TxKind::Living, "行", "捷運"),
            // 近 12 月
            tx("2025-12-05", 9_000.0, TxKind::Living, "食", "午餐"),
            tx("2026-05-05", 6_000.0, TxKind::Living, "食", "晚餐"),
            tx("2026-05-06", 3_000.0, TxKind::Refund, "食", "晚餐"),
            tx("2026-08-05", 6_000.0, TxKind::Living, "行", "捷運"),
            tx("2026-09-05", 3_000.0, TxKind::Living, "住", "手機"),
            // 不列入：一次性支出、本月
            tx("2026-03-01", 50_000.0, TxKind::OneOff, "住", "家電"),
            tx("2026-12-01", 999.0, TxKind::Living, "食", "早餐"),
        ]
    }

    #[test]
    fn categories_sorted_with_share_avg_and_change() {
        let stats = category_breakdown(&two_years(), d(TODAY), None);
        let names: Vec<&str> = stats.iter().map(|s| s.name.as_str()).collect();
        assert_eq!(names, ["食", "行", "住"]);

        // 食：近 12 月 = 9,000 + 6,000 − 3,000（退款）= 12,000；前 12 月 = 12,000
        let food = &stats[0];
        assert_close(food.recent_total, 12_000.0);
        assert_close(food.share, 12_000.0 / 21_000.0);
        assert_close(food.monthly_avg, 1_000.0);
        assert_close(food.change.expect("前 12 月完整且非 0"), 0.0);

        // 住：前 12 月是 0 → 「—」
        assert_eq!(stats[2].change, None);
    }

    #[test]
    fn change_is_none_without_full_previous_year() {
        // 第一筆在 2025-01，晚於前 12 月的起點 2024-12 → 前 12 月不足 12 個月
        let txs = [
            tx("2025-01-05", 5_000.0, TxKind::Living, "食", "午餐"),
            tx("2026-01-05", 5_000.0, TxKind::Living, "食", "午餐"),
        ];
        let stats = category_breakdown(&txs, d(TODAY), None);
        assert_eq!(stats[0].change, None);
    }

    #[test]
    fn drill_down_groups_by_subcategory_within_category() {
        let stats = category_breakdown(&two_years(), d(TODAY), Some("食"));
        let names: Vec<&str> = stats.iter().map(|s| s.name.as_str()).collect();
        assert_eq!(names, ["午餐", "晚餐"]);
        // 子分類占比是占「食」的比例：午餐 9,000 / 食 12,000
        assert_close(stats[0].share, 0.75);
        assert_close(stats[1].recent_total, 3_000.0);
    }
}
