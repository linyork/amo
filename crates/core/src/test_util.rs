//! 測試共用的小工具（只在 `cargo test` 時編譯）。

use chrono::NaiveDate;

/// `"2026-12-07"` → `NaiveDate`。測試資料寫錯格式就讓測試直接失敗。
pub fn d(s: &str) -> NaiveDate {
    NaiveDate::parse_from_str(s, "%Y-%m-%d").expect("測試日期格式應為 YYYY-MM-DD")
}

/// 浮點數不能用 `==` 比（`0.1 + 0.2 != 0.3`），改比「差距夠小」。
#[track_caller]
pub fn assert_close(actual: f64, expected: f64) {
    let tolerance = 1e-9 * expected.abs().max(1.0);
    assert!(
        (actual - expected).abs() <= tolerance,
        "預期 {expected}，實際 {actual}"
    );
}
