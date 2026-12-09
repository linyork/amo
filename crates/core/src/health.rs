//! 資料健康檢查（PLAN §9 P8）：資料是不是太久沒更新。
//!
//! 快照和消費都是 iris（Apps Script）寫進試算表的；iris 停了，app 還是會照常顯示舊數字。
//! 這裡只判斷「多久算太舊」，怎麼顯示是 app 的事。

use std::fmt;

use chrono::NaiveDate;

use crate::cashflow;
use crate::model::{AssetPoint, Transaction};

/// 每日快照超過幾天沒更新就警示（剛好 3 天還不算）
pub const SNAPSHOT_STALE_DAYS: i64 = 3;
/// 消費紀錄超過幾天沒匯入就警示
pub const EXPENSE_STALE_DAYS: i64 = 30;

/// 一個資料問題。帶著「最新是哪天」「隔了幾天」，顯示時不用再回頭查。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Issue {
    /// 「每日快照」裡沒有任何總資產紀錄
    NoSnapshots,
    /// 最新快照是 `latest`，距今 `days` 天
    StaleSnapshots { latest: NaiveDate, days: i64 },
    /// 「消費」裡沒有任何會計入的紀錄
    NoExpenses,
    /// 最新消費紀錄是 `latest`，距今 `days` 天
    StaleExpenses { latest: NaiveDate, days: i64 },
}

/// 給人看的一句話。
///
/// 實作了 `Display`，標準函式庫就會自動幫 `Issue` 實作 `ToString`，
/// 所以 `issue.to_string()`、`format!("{issue}")` 都能用。
impl fmt::Display for Issue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Issue::NoSnapshots => write!(f, "「每日快照」沒有總資產紀錄"),
            Issue::StaleSnapshots { latest, days } => write!(
                f,
                "每日快照最後一筆是 {latest}（{days} 天前），可能是 iris 沒有執行"
            ),
            Issue::NoExpenses => write!(f, "「消費」沒有任何紀錄"),
            Issue::StaleExpenses { latest, days } => write!(
                f,
                "消費紀錄最後一筆是 {latest}（{days} 天前），可能很久沒匯入"
            ),
        }
    }
}

/// 檢查快照與消費是否太久沒更新。沒問題回傳空的 `Vec`。
///
/// `today` 由呼叫端傳入（core 不讀系統時間）。
pub fn check(
    snapshots: &[AssetPoint],
    transactions: &[Transaction],
    today: NaiveDate,
) -> Vec<Issue> {
    let mut issues = Vec::new();

    match snapshots.iter().map(|p| p.date).max() {
        None => issues.push(Issue::NoSnapshots),
        Some(latest) => {
            if let Some(days) = overdue(latest, today, SNAPSHOT_STALE_DAYS) {
                issues.push(Issue::StaleSnapshots { latest, days });
            }
        }
    }

    match cashflow::latest_date(transactions) {
        None => issues.push(Issue::NoExpenses),
        Some(latest) => {
            if let Some(days) = overdue(latest, today, EXPENSE_STALE_DAYS) {
                issues.push(Issue::StaleExpenses { latest, days });
            }
        }
    }

    issues
}

/// 距今超過 `limit` 天就回傳天數，否則 `None`。
fn overdue(latest: NaiveDate, today: NaiveDate, limit: i64) -> Option<i64> {
    let days = (today - latest).num_days();
    (days > limit).then_some(days)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::TxKind;
    use crate::test_util::d;

    fn snapshot(date: &str) -> AssetPoint {
        AssetPoint {
            date: d(date),
            total: 9_000_000.0,
        }
    }

    fn expense(date: &str) -> Transaction {
        Transaction {
            date: d(date),
            amount: 120.0,
            kind: TxKind::Living,
            category: "食".to_owned(),
            subcategory: "早餐".to_owned(),
        }
    }

    #[test]
    fn fresh_data_has_no_issues() {
        // 和真實情況相同：快照 12/07、消費 11/30，今天 12/09
        let snapshots = [snapshot("2026-12-05"), snapshot("2026-12-07")];
        let expenses = [expense("2026-11-30")];
        assert_eq!(check(&snapshots, &expenses, d("2026-12-09")), []);
    }

    #[test]
    fn exactly_at_limit_is_not_stale() {
        // 快照剛好 3 天、消費剛好 30 天：還不算太舊
        let snapshots = [snapshot("2026-12-06")];
        let expenses = [expense("2026-11-09")];
        assert_eq!(check(&snapshots, &expenses, d("2026-12-09")), []);
    }

    #[test]
    fn one_day_past_limit_is_stale() {
        let snapshots = [snapshot("2026-12-05")];
        let expenses = [expense("2026-11-08")];
        assert_eq!(
            check(&snapshots, &expenses, d("2026-12-09")),
            [
                Issue::StaleSnapshots {
                    latest: d("2026-12-05"),
                    days: 4
                },
                Issue::StaleExpenses {
                    latest: d("2026-11-08"),
                    days: 31
                },
            ]
        );
    }

    #[test]
    fn uses_latest_date_not_last_row() {
        // 試算表順序不保證：最新的一筆可能不在最後一列
        let snapshots = [snapshot("2026-12-08"), snapshot("2026-11-01")];
        let expenses = [expense("2026-12-01"), expense("2026-01-01")];
        assert_eq!(check(&snapshots, &expenses, d("2026-12-09")), []);
    }

    #[test]
    fn empty_sheets_are_reported() {
        assert_eq!(
            check(&[], &[], d("2026-12-09")),
            [Issue::NoSnapshots, Issue::NoExpenses]
        );
    }

    #[test]
    fn display_is_human_readable() {
        let issue = Issue::StaleSnapshots {
            latest: d("2026-12-05"),
            days: 4,
        };
        assert_eq!(
            issue.to_string(),
            "每日快照最後一筆是 2026-12-05（4 天前），可能是 iris 沒有執行"
        );
    }
}
