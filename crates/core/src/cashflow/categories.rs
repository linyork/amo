//! 支出分類比較：近 12 個完整月 vs 再前 12 個月，可以下鑽到子分類。

use std::collections::BTreeMap;

use chrono::NaiveDate;

use crate::model::{Transaction, TxKind};
use crate::month::YearMonth;

/// 支出分類表的一列（或下鑽後的子分類一列）。金額單位是元，比率是小數。
#[derive(Debug, Clone, PartialEq)]
pub struct CategoryStat {
    /// 分類名稱；下鑽時是子分類名稱（可能是空字串）
    pub name: String,
    /// 近 12 個完整月的合計
    pub recent_total: f64,
    /// 占比：占同一層所有分類近 12 月合計的比例
    pub share: f64,
    /// 月均 = 近 12 月合計 ÷ 12
    pub monthly_avg: f64,
    /// 比前 12 月的變化率；前 12 月資料不足 12 個月或為 0 時是 `None`（畫面顯示「—」）
    pub change: Option<f64>,
}

/// 依分類（或子分類）比較近 12 個完整月與再前 12 個月。只算生活支出，退款會扣減。
///
/// - `within = None`：依「分類」分組（例如 食、行、住）
/// - `within = Some("食")`：只看「食」，依「子分類」分組（早餐、午餐、零食…）
///
/// 結果依近 12 月合計由大到小排序，同值時依名稱。兩段期間都是 0 的分類不列出。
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

    // key 借用 txs 裡的字串：分組時不必為每筆紀錄複製一份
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
    use crate::test_util::{assert_close, d, tx};

    const TODAY: &str = "2026-12-08";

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
