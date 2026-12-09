//! `YearMonth`：「2026 年 11 月」這種月份值。
//!
//! 為什麼不直接用 `"2026-11"` 字串？
//! - 字串可能是 `"2026-13"` 或 `"2026/11"`；`YearMonth` 只能用 `from_date` 建立，不可能是不合法的月份
//! - 可以 `<` 比較、排序、當 `BTreeMap` 的 key，還能算「下個月」「12 個月前」

use std::fmt;

use chrono::{Datelike, NaiveDate};

/// 某年某月。內部存「從西元 0 年 1 月起算的第幾個月」，加減月份就只是整數加減。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct YearMonth(i32);

impl YearMonth {
    /// `YearMonth::new(2026, 11)` = 2026 年 11 月。`month` 必須是 1～12。
    pub fn new(year: i32, month: u32) -> Self {
        // month 是 1..=12；超出範圍是呼叫端的程式錯誤，debug 時直接抓出來
        debug_assert!((1..=12).contains(&month), "月份應為 1~12，收到 {month}");
        Self(year * 12 + month as i32 - 1)
    }

    /// 某一天所在的月份。
    pub fn from_date(date: NaiveDate) -> Self {
        Self::new(date.year(), date.month())
    }

    /// 西元年
    pub fn year(self) -> i32 {
        self.0.div_euclid(12)
    }

    /// 1..=12
    pub fn month(self) -> u32 {
        // rem_euclid 的結果一定落在 0..12，轉成 u32 不會出錯
        self.0.rem_euclid(12) as u32 + 1
    }

    /// 下個月：`2026-12`.next() == `2027-01`
    pub fn next(self) -> Self {
        Self(self.0 + 1)
    }

    /// 往前推 n 個月：`2026-12`.minus(12) == `2025-12`
    pub fn minus(self, months: i32) -> Self {
        Self(self.0 - months)
    }

    /// 從 `self` 到 `end`（含）的每一個月。`self > end` 時是空的。
    pub fn through(self, end: YearMonth) -> impl Iterator<Item = YearMonth> {
        (self.0..=end.0).map(YearMonth)
    }
}

/// 實作 `Display` 之後就能 `format!("{ym}")`、`ym.to_string()`，印出 `2026-11`。
impl fmt::Display for YearMonth {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}-{:02}", self.year(), self.month())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_util::d;

    #[test]
    fn from_date_and_display() {
        assert_eq!(YearMonth::from_date(d("2026-12-08")).to_string(), "2026-12");
        assert_eq!(YearMonth::new(2026, 1).to_string(), "2026-01");
    }

    #[test]
    fn next_crosses_year() {
        assert_eq!(YearMonth::new(2025, 12).next(), YearMonth::new(2026, 1));
    }

    #[test]
    fn minus_crosses_year() {
        assert_eq!(YearMonth::new(2026, 12).minus(12), YearMonth::new(2025, 12));
        assert_eq!(YearMonth::new(2026, 2).minus(3), YearMonth::new(2025, 11));
    }

    #[test]
    fn ordering_follows_calendar() {
        assert!(YearMonth::new(2025, 12) < YearMonth::new(2026, 1));
    }

    #[test]
    fn through_is_inclusive() {
        let months: Vec<String> = YearMonth::new(2025, 11)
            .through(YearMonth::new(2026, 2))
            .map(|m| m.to_string())
            .collect();
        assert_eq!(months, ["2025-11", "2025-12", "2026-01", "2026-02"]);
    }
}
