//! 整合測試共用的小工具。
//!
//! 為什麼放在 `tests/common/mod.rs`，不放 `tests/common.rs`：
//! cargo 會把 `tests/` 第一層的每個 `.rs` 當成一支獨立的測試程式來編譯、執行；
//! 放在子資料夾裡就不會，只有 `mod common;` 引用它的測試檔才會用到。
//!
//! core 自己的 `test_util` 是 `#[cfg(test)]` 的私有模組，整合測試看不到（只看得到 `pub` 的東西），
//! 所以這裡另外準備一份。

use amo_core::model::{Transaction, TxKind};
use chrono::NaiveDate;

/// `"2026-12-09"` → `NaiveDate`。測試資料寫錯格式就讓測試直接失敗。
pub fn d(s: &str) -> NaiveDate {
    NaiveDate::parse_from_str(s, "%Y-%m-%d").expect("測試日期格式應為 YYYY-MM-DD")
}

/// 浮點數不能用 `==` 比（`0.1 + 0.2 != 0.3`），改比「差距夠小」。
///
/// `#[track_caller]`：失敗時報的行號是「呼叫 assert_close 的那一行」，不是這個函式裡面。
#[track_caller]
pub fn assert_close(actual: f64, expected: f64) {
    let tolerance = 1e-9 * expected.abs().max(1.0);
    assert!(
        (actual - expected).abs() <= tolerance,
        "預期 {expected}，實際 {actual}"
    );
}

/// 一筆消費紀錄（子分類留空）。
pub fn tx(date: &str, amount: f64, kind: TxKind, category: &str) -> Transaction {
    Transaction {
        date: d(date),
        amount,
        kind,
        category: category.to_owned(),
        subcategory: String::new(),
    }
}
