//! 財務自由進度：目前的資產離「靠資產就能支應生活」還有多遠。
//!
//! 目標用常見的「4% 法則」估：每年從資產提領 4%，長期大致提領不完，
//! 所以目標 = 年支出 × 25。這只是經驗法則，不是投資建議；倍數集中在 [`TARGET_MULTIPLE`]。

use crate::cashflow::SpendingSummary;

/// 目標 = 年支出 × 這個倍數。25 倍 ＝ 每年提領 4%；改成 30 約等於 3.3%（比較保守）。
pub const TARGET_MULTIPLE: f64 = 25.0;

/// 財務自由進度。金額單位是元，比率是小數（58.4% 存成 `0.584`）。
///
/// 欄位全是 `f64`（本身就是 `Copy`），所以整個 struct 也能 derive `Copy`。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FreedomProgress {
    /// 計入的資產（目前用總資產）
    pub assets: f64,
    /// 年支出 = 近 12 月平均生活支出 × 12 ＋ 近 12 月一次性支出合計
    pub yearly_spending: f64,
    /// 目標 = 年支出 × [`TARGET_MULTIPLE`]
    pub target: f64,
    /// 進度 = 資產 ÷ 目標；超過目標時會大於 1
    pub ratio: f64,
    /// 目前資產可以支應幾年的支出 = 資產 ÷ 年支出
    pub years_covered: f64,
}

impl FreedomProgress {
    /// 離目標還差多少；已經達標時是 0（不會是負數）。
    pub fn shortfall(&self) -> f64 {
        (self.target - self.assets).max(0.0)
    }
}

/// 算財務自由進度。
///
/// 一個完整月的支出資料都沒有、或年支出 ≤ 0 時回傳 `None`（不硬算出除以 0）。
pub fn freedom_progress(assets: f64, spending: &SpendingSummary) -> Option<FreedomProgress> {
    // `?`：avg_12 是 None 就直接 return None
    let avg_12 = spending.avg_12?;
    let yearly_spending = Some(avg_12 * 12.0 + spending.one_off_12).filter(|&y| y > 0.0)?;
    let target = yearly_spending * TARGET_MULTIPLE;
    Some(FreedomProgress {
        assets,
        yearly_spending,
        target,
        ratio: assets / target,
        years_covered: assets / yearly_spending,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_util::assert_close;

    fn spending(avg_12: Option<f64>, one_off_12: f64) -> SpendingSummary {
        SpendingSummary {
            avg_12,
            one_off_12,
            avg_3: avg_12,
            change_3_vs_12: None,
            month_to_date: 0.0,
        }
    }

    #[test]
    fn yearly_spending_includes_one_off() {
        let p = freedom_progress(7_300_000.0, &spending(Some(35_000.0), 80_000.0)).expect("有支出");
        assert_close(p.yearly_spending, 500_000.0);
        assert_close(p.target, 12_500_000.0);
        assert_close(p.ratio, 0.584);
        assert_close(p.years_covered, 14.6);
        assert_close(p.shortfall(), 5_200_000.0);
    }

    #[test]
    fn reaching_the_target_has_no_shortfall() {
        let p =
            freedom_progress(15_000_000.0, &spending(Some(35_000.0), 80_000.0)).expect("有支出");
        assert!(p.ratio > 1.0);
        assert_eq!(p.shortfall(), 0.0);
    }

    #[test]
    fn no_complete_month_means_no_progress() {
        assert_eq!(
            freedom_progress(7_300_000.0, &spending(None, 80_000.0)),
            None
        );
    }

    #[test]
    fn zero_spending_does_not_divide_by_zero() {
        assert_eq!(
            freedom_progress(7_300_000.0, &spending(Some(0.0), 0.0)),
            None
        );
    }
}
