//! 單元測試共用的小工具（只在 `cargo test` 時編譯，發行版裡沒有）。

use chrono::NaiveDate;

use crate::model::{Transaction, TxKind};
use crate::month::YearMonth;

/// `"2026-12-07"` → `NaiveDate`。測試資料寫錯格式就讓測試直接失敗。
pub fn d(s: &str) -> NaiveDate {
    NaiveDate::parse_from_str(s, "%Y-%m-%d").expect("測試日期格式應為 YYYY-MM-DD")
}

/// 浮點數不能用 `==` 比（`0.1 + 0.2 != 0.3`），改比「差距夠小」。
///
/// `#[track_caller]`：失敗時回報的是呼叫端的行號，不是這個函式裡面。
#[track_caller]
pub fn assert_close(actual: f64, expected: f64) {
    let tolerance = 1e-9 * expected.abs().max(1.0);
    assert!(
        (actual - expected).abs() <= tolerance,
        "預期 {expected}，實際 {actual}"
    );
}

/// 一筆消費紀錄。
pub fn tx(date: &str, amount: f64, kind: TxKind, category: &str, sub: &str) -> Transaction {
    Transaction {
        date: d(date),
        amount,
        kind,
        category: category.to_owned(),
        subcategory: sub.to_owned(),
    }
}

/// 一筆生活支出（食／午餐）。
pub fn living(date: &str, amount: f64) -> Transaction {
    tx(date, amount, TxKind::Living, "食", "午餐")
}

/// 每個月 15 號記一筆生活支出：`amounts[0]` 是 `first` 那個月，依序往後。
pub fn monthly_living(first: YearMonth, amounts: &[f64]) -> Vec<Transaction> {
    let mut month = first;
    let mut txs = Vec::new();
    for &amount in amounts {
        txs.push(living(&format!("{month}-15"), amount));
        month = month.next();
    }
    txs
}
