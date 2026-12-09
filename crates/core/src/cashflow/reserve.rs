//! 可撐月數與準備金。
//!
//! 準備金是「保留幾個月的生活支出不拿去投資」；投資頁的再平衡會先把它從現金扣掉
//! （見 [`crate::allocation::rebalance`]）。

/// 準備金月數的選項（收支頁、投資頁的按鈕）。
pub const RESERVE_MONTH_OPTIONS: [u32; 5] = [0, 6, 12, 18, 24];
/// 準備金月數的預設值。
pub const DEFAULT_RESERVE_MONTHS: u32 = 12;

/// 準備金試算的結果。金額單位是元。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Reserve {
    pub months: u32,
    /// 準備金 = 月數 × 近 12 月平均生活支出
    pub amount: f64,
    /// 可動用現金 = 現金合計 − 準備金；可能是負數（畫面要警示）
    pub available_cash: f64,
}

/// 可撐月數 = 現金合計 ÷ 近 12 月平均生活支出。
///
/// 平均算不出來（`None`）或 ≤ 0 時回傳 `None`，避免除以 0。
pub fn months_of_runway(cash_total: f64, avg_12: Option<f64>) -> Option<f64> {
    avg_12.filter(|avg| *avg > 0.0).map(|avg| cash_total / avg)
}

/// 試算準備金與可動用現金。平均算不出來（完全沒有完整月份）時，準備金視為 0。
pub fn reserve(cash_total: f64, avg_12: Option<f64>, months: u32) -> Reserve {
    let amount = f64::from(months) * avg_12.unwrap_or(0.0);
    Reserve {
        months,
        amount,
        available_cash: cash_total - amount,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_util::assert_close;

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
}
