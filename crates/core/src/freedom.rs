//! 財務自由進度：目前的資產夠不夠「靠資產支應生活」撐到想要的年數。
//!
//! 三個使用者可調的假設（[`Assumptions`]）：
//! - **預期年報酬**：名目報酬，計算時固定扣掉 [`INFLATION`]
//! - **要撐幾年**：和報酬一起決定「安全上限」——每年最多能提領資產的幾 %（[`max_withdrawal_rate`]）
//! - **每月花費**：從消費資料算、從使用者列的預算算（[`SpendingSource`]），或直接輸入
//!
//! 提領率**不是輸入**：花費和資產確定了，提領率就確定了（每年花費 ÷ 資產）。
//! 如果讓使用者另外選提領率，等於假設一個和現實不同的數字，
//! 會出現「提領率拉越高、進度越高」這種錯誤的結果（拉到 100% 等於說一年的生活費就夠了）。
//!
//! 計算：
//! - **安全上限** = 撐 N 年、以實質報酬成長，每年最多能領幾 %
//! - **目標** = 每年花費 ÷ 安全上限 —— 存到這麼多，剛好撐 N 年
//! - **實際提領率** = 每年花費 ÷ 目前資產
//! - **進度** = 資產 ÷ 目標 = 安全上限 ÷ 實際提領率
//!
//! 全部是固定報酬的估算，沒有計入市場漲跌；不是投資建議。

use std::ops::RangeInclusive;

use serde::{Deserialize, Serialize};

use crate::budget::Budget;
use crate::cashflow::SpendingSummary;

/// 預期年報酬（名目）可選的範圍（百分比）：2% ～ 10%
pub const RETURN_PERCENT_RANGE: RangeInclusive<f64> = 2.0..=10.0;
/// 預期年報酬的預設值（百分比）
pub const DEFAULT_RETURN_PERCENT: f64 = 6.0;
/// 預期年報酬滑桿每一格的間距（百分比）
pub const PERCENT_STEP: f64 = 0.5;
/// 要撐幾年可選的範圍：10 ～ 70 年
pub const YEARS_RANGE: RangeInclusive<f64> = 10.0..=70.0;
/// 要撐幾年每一格的間距
pub const YEARS_STEP: f64 = 2.0;
/// 要撐幾年的預設值
pub const DEFAULT_YEARS: f64 = 40.0;
/// 假設的長期通膨率（小數）。名目報酬扣掉它才是實質報酬
pub const INFLATION: f64 = 0.02;
/// 每月花費最少要多少（元）。擋掉 0 和負數，目標才不會變成 0
pub const MIN_MONTHLY_SPENDING: f64 = 1_000.0;

/// 每月花費從哪裡來。
///
/// 存「來源」而不是存數字：資料或預算更新時，前三種會跟著變，
/// 只有使用者自己打的數字（`Custom`）會固定不動。
///
/// 存檔時（[`Settings`]）前三種寫成字串（`"with_one_off"`、`"living_only"`、`"budget"`），
/// `Custom` 帶著金額，寫成 `{ custom = 50000.0 }`：這是 serde 對「帶資料的 enum」的預設寫法。
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SpendingSource {
    /// 近 12 月平均生活支出 ＋ 近 12 月一次性支出攤到每月（預設，比較保守）
    WithOneOff,
    /// 近 12 月平均生活支出（和收支頁的「近 12 月平均」同一個數字）
    LivingOnly,
    /// 使用者列的預算（[`Budget`]）：每月小計 ＋ 年度大額開銷 ÷ 12
    Budget,
    /// 使用者自己輸入的金額
    Custom(f64),
}

impl SpendingSource {
    /// 算出每月花費。算不出來時是 `None`：消費資料連一個完整月都沒有（前兩種），
    /// 或是還沒有預算、預算什麼都沒填（`Budget`）。
    pub fn monthly(self, spending: &SpendingSummary, budget: Option<&Budget>) -> Option<f64> {
        match self {
            SpendingSource::WithOneOff => {
                spending.avg_12.map(|avg| avg + spending.one_off_12 / 12.0)
            }
            SpendingSource::LivingOnly => spending.avg_12,
            // Option<&Budget> → 有預算才算；`and_then` 讓「沒預算」和「預算是空的」都變成 None
            SpendingSource::Budget => budget.and_then(Budget::monthly_spending),
            SpendingSource::Custom(amount) => Some(amount),
        }
    }
}

/// 卡片上使用者調的三個設定，存在本機設定檔裡，下次打開還在。
///
/// 和 [`Assumptions`] 的差別：這裡是「畫面上的選擇」——報酬是百分比（滑桿上的 6），
/// 花費存的是來源；`Assumptions` 是算好、可以直接計算的數字（報酬 0.06、花費 56,596 元）。
///
/// `#[serde(default)]` 放在 struct 上：檔案裡少了哪個欄位，那個欄位就用 [`Default`] 的值。
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// 預期年報酬（名目，百分比：6% 存成 `6.0`）
    pub return_percent: f64,
    /// 要撐幾年
    pub years: f64,
    /// 每月花費從哪來
    pub spending: SpendingSource,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            return_percent: DEFAULT_RETURN_PERCENT,
            years: DEFAULT_YEARS,
            spending: SpendingSource::WithOneOff,
        }
    }
}

impl Settings {
    /// 把讀進來的值整理成畫面能用的：檔案可能被手動改過，不能相信裡面的數字。
    ///
    /// - 報酬、年數：超出範圍的拉回範圍內，不在刻度上的對到最近的一格；不是數字的用預設值
    /// - 自訂花費：不是數字或低於 [`MIN_MONTHLY_SPENDING`] 時，改回預設來源
    pub fn sanitized(self) -> Self {
        let defaults = Settings::default();
        let spending = match self.spending {
            SpendingSource::Custom(amount)
                if !amount.is_finite() || amount < MIN_MONTHLY_SPENDING =>
            {
                defaults.spending
            }
            spending => spending,
        };
        Settings {
            return_percent: snap(
                self.return_percent,
                &RETURN_PERCENT_RANGE,
                PERCENT_STEP,
                defaults.return_percent,
            ),
            years: snap(self.years, &YEARS_RANGE, YEARS_STEP, defaults.years),
            spending,
        }
    }
}

/// 拉回範圍內、對到最近的刻度。不是數字（NaN、無限大）時用 `fallback`。
fn snap(value: f64, range: &RangeInclusive<f64>, step: f64, fallback: f64) -> f64 {
    if !value.is_finite() {
        return fallback;
    }
    let min = *range.start();
    let steps = ((value.clamp(min, *range.end()) - min) / step).round();
    min + steps * step
}

/// 使用者可調的三個假設。比率是小數（6% 存成 `0.06`）。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Assumptions {
    /// 每月花費（元）
    pub monthly_spending: f64,
    /// 預期年報酬，名目（小數）
    pub nominal_return: f64,
    /// 要撐幾年
    pub years: f64,
}

/// 照某個提領率領下去，資產撐多久。
///
/// 用 enum 而不是回傳 `f64::INFINITY`：呼叫端一定得用 `match` 處理「領不完」，
/// 不會不小心把無限大印成「inf 年」。
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Duration {
    /// 實質報酬 ≥ 提領率：本金不會減少
    Forever,
    /// 大約幾年領完
    Years(f64),
}

/// 財務自由進度。金額單位是元，比率是小數。
///
/// 欄位都是 `Copy` 的型別（`f64`、`Duration`），所以整個 struct 也能 derive `Copy`。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FreedomProgress {
    /// 計入的資產（目前用總資產）
    pub assets: f64,
    /// 計算用的假設
    pub assumptions: Assumptions,
    /// 實質報酬 = (1 + 名目報酬) ÷ (1 + 通膨) − 1
    pub real_return: f64,
    /// 安全上限：撐 `years` 年每年最多能提領資產的幾 %
    pub safe_rate: f64,
    /// 實際提領率 = 每年花費 ÷ 目前資產
    pub actual_rate: f64,
    /// 目標 = 每年花費 ÷ 安全上限
    pub target: f64,
    /// 進度 = 資產 ÷ 目標 = 安全上限 ÷ 實際提領率；超過目標時會大於 1
    pub ratio: f64,
    /// 照實際提領率和實質報酬，目前的資產撐多久
    pub duration: Duration,
}

impl FreedomProgress {
    /// 離目標還差多少；已經達標時是 0（不會是負數）。
    pub fn shortfall(&self) -> f64 {
        (self.target - self.assets).max(0.0)
    }

    /// 實際提領率沒有超過安全上限：照目前的花費，撐得到想要的年數。
    pub fn is_sustainable(&self) -> bool {
        self.actual_rate <= self.safe_rate
    }
}

/// 名目報酬扣掉通膨後的實質報酬。6% → 約 3.92%。
///
/// 不是直接相減（6% − 2% = 4%）：錢先長 6%、東西又貴了 2%，實際買得到的是 1.06 ÷ 1.02。
pub fn real_return(nominal: f64) -> f64 {
    (1.0 + nominal) / (1.0 + INFLATION) - 1.0
}

/// 第一年領本金的 `withdrawal_rate`，之後每年領相同的實質金額，本金以 `real_return` 成長，撐幾年。
///
/// 本金設成 1（結果和本金多少無關）、每年領 w、報酬 r，n 年後剩下
/// `(1 + r)^n × (1 − w/r) + w/r`，令它等於 0 解出 `n = ln(w ÷ (w − r)) ÷ ln(1 + r)`。
/// r = 0 時公式會變成 0 ÷ 0，另外處理：每年領 w，1 ÷ w 年領完。
pub fn duration(withdrawal_rate: f64, real_return: f64) -> Duration {
    if real_return >= withdrawal_rate {
        Duration::Forever
    } else if real_return.abs() < 1e-12 {
        Duration::Years(1.0 / withdrawal_rate)
    } else {
        let n = (withdrawal_rate / (withdrawal_rate - real_return)).ln() / real_return.ln_1p();
        Duration::Years(n)
    }
}

/// 撐 `years` 年、本金以 `real_return` 成長，每年最多能領本金的幾 %（第 `years` 年剛好領完）。
///
/// 就是 [`duration`] 反過來解：`n` 年後剩下 0，解出 `w = r ÷ (1 − (1 + r)^(−n))`
/// （房貸的「本息平均攤還」是同一條公式：本金 1、利率 r、n 期，每期要繳多少）。
/// r = 0 時公式變成 0 ÷ 0，另外處理：n 年平均領完，每年 1 ÷ n。
pub fn max_withdrawal_rate(real_return: f64, years: f64) -> f64 {
    if real_return.abs() < 1e-12 {
        1.0 / years
    } else {
        real_return / (1.0 - (1.0 + real_return).powf(-years))
    }
}

/// 算財務自由進度。
///
/// 資產、每月花費或年數 ≤ 0（或不是數字）時回傳 `None`，不硬算出除以 0。
pub fn freedom_progress(assets: f64, assumptions: Assumptions) -> Option<FreedomProgress> {
    // `filter` 把「≤ 0」也變成 None；NaN 比大小一律是 false，所以 NaN 也會被擋掉
    let assets = Some(assets).filter(|&a| a > 0.0)?;
    let yearly_spending = Some(assumptions.monthly_spending * 12.0).filter(|&y| y > 0.0)?;
    let years = Some(assumptions.years).filter(|&n| n > 0.0)?;
    let real_return = real_return(assumptions.nominal_return);
    let safe_rate = max_withdrawal_rate(real_return, years);
    let actual_rate = yearly_spending / assets;
    let target = yearly_spending / safe_rate;
    Some(FreedomProgress {
        assets,
        assumptions,
        real_return,
        safe_rate,
        actual_rate,
        target,
        ratio: assets / target,
        duration: duration(actual_rate, real_return),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_out_of_range_are_pulled_back_onto_a_tick() {
        let settings = Settings {
            return_percent: 6.3,
            years: 99.0,
            spending: SpendingSource::Budget,
        }
        .sanitized();
        assert_eq!(settings.return_percent, 6.5);
        assert_eq!(settings.years, 70.0);
        assert_eq!(settings.spending, SpendingSource::Budget);
    }

    #[test]
    fn settings_that_are_not_numbers_use_defaults() {
        let settings = Settings {
            return_percent: f64::NAN,
            years: f64::INFINITY,
            spending: SpendingSource::Custom(f64::NAN),
        }
        .sanitized();
        assert_eq!(settings, Settings::default());
    }

    #[test]
    fn custom_spending_below_minimum_falls_back() {
        let tiny = Settings {
            spending: SpendingSource::Custom(10.0),
            ..Settings::default()
        };
        assert_eq!(tiny.sanitized().spending, SpendingSource::WithOneOff);
        let fine = Settings {
            spending: SpendingSource::Custom(50_000.0),
            ..Settings::default()
        };
        assert_eq!(fine.sanitized(), fine);
    }
    use crate::budget::BudgetItem;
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

    /// 每月 5 萬（每年 60 萬）、名目報酬 6%、撐 40 年
    fn assumptions() -> Assumptions {
        Assumptions {
            monthly_spending: 50_000.0,
            nominal_return: 0.06,
            years: 40.0,
        }
    }

    fn progress(assets: f64, a: Assumptions) -> FreedomProgress {
        freedom_progress(assets, a).expect("算得出來")
    }

    fn years(d: Duration) -> f64 {
        match d {
            Duration::Years(n) => n,
            Duration::Forever => panic!("預期會領完，結果是領不完"),
        }
    }

    // ── 每月花費的來源 ──

    #[test]
    fn spending_sources() {
        let s = spending(Some(35_000.0), 84_000.0);
        let budget = Budget {
            monthly: vec![BudgetItem::new("房租", 25_000.0)],
            yearly: vec![BudgetItem::new("保險費", 60_000.0)],
        };
        let b = Some(&budget);
        assert_eq!(SpendingSource::LivingOnly.monthly(&s, b), Some(35_000.0));
        assert_eq!(SpendingSource::WithOneOff.monthly(&s, b), Some(42_000.0));
        assert_eq!(SpendingSource::Budget.monthly(&s, b), Some(30_000.0));
        assert_eq!(
            SpendingSource::Custom(50_000.0).monthly(&s, b),
            Some(50_000.0)
        );
    }

    #[test]
    fn no_complete_month_only_custom_works() {
        let s = spending(None, 84_000.0);
        assert_eq!(SpendingSource::LivingOnly.monthly(&s, None), None);
        assert_eq!(SpendingSource::WithOneOff.monthly(&s, None), None);
        assert_eq!(
            SpendingSource::Custom(50_000.0).monthly(&s, None),
            Some(50_000.0)
        );
    }

    #[test]
    fn budget_source_needs_a_filled_budget() {
        let s = spending(Some(35_000.0), 84_000.0);
        assert_eq!(SpendingSource::Budget.monthly(&s, None), None);
        let starter = Budget::starter();
        assert_eq!(SpendingSource::Budget.monthly(&s, Some(&starter)), None);
    }

    // ── 實質報酬、能撐多久、安全上限 ──

    #[test]
    fn real_return_divides_out_inflation() {
        assert_close(real_return(0.06), 1.06 / 1.02 - 1.0);
        assert_close(real_return(0.02), 0.0);
    }

    #[test]
    fn duration_examples() {
        let r = real_return(0.06);
        assert!((years(duration(0.04, r)) - 102.2).abs() < 0.1);
        assert!((years(duration(0.06, r)) - 27.6).abs() < 0.1);
        assert!((years(duration(0.08, r)) - 17.5).abs() < 0.1);
    }

    #[test]
    fn return_at_or_above_withdrawal_lasts_forever() {
        assert_eq!(duration(0.03, 0.03), Duration::Forever);
        assert_eq!(duration(0.03, real_return(0.10)), Duration::Forever);
    }

    #[test]
    fn zero_real_return_is_one_over_rate() {
        assert_close(years(duration(0.04, real_return(0.02))), 25.0);
        assert_close(max_withdrawal_rate(real_return(0.02), 40.0), 1.0 / 40.0);
    }

    #[test]
    fn safe_rate_examples() {
        let r = real_return(0.06);
        for (n, expected) in [
            (20.0, 0.0731),
            (30.0, 0.0573),
            (40.0, 0.0499),
            (60.0, 0.0435),
        ] {
            assert!(
                (max_withdrawal_rate(r, n) - expected).abs() < 0.0001,
                "{n} 年"
            );
        }
    }

    #[test]
    fn safe_rate_lasts_exactly_that_many_years() {
        let r = real_return(0.06);
        assert!((years(duration(max_withdrawal_rate(r, 40.0), r)) - 40.0).abs() < 1e-9);
    }

    // ── 目標與進度 ──

    #[test]
    fn target_and_progress() {
        let p = progress(9_000_000.0, assumptions());
        // 撐 40 年的安全上限約 4.99%：60 萬 ÷ 4.99% ≈ 1,202 萬
        assert!((p.target - 12_015_542.0).abs() < 1.0);
        assert_close(p.actual_rate, 600_000.0 / 9_000_000.0);
        assert_close(p.ratio, 9_000_000.0 / p.target);
        assert_close(p.ratio, p.safe_rate / p.actual_rate);
        assert!(!p.is_sustainable());
        assert!(years(p.duration) < 40.0);
    }

    #[test]
    fn reaching_the_target_lasts_at_least_that_long() {
        let p = progress(13_000_000.0, assumptions());
        assert!(p.ratio > 1.0);
        assert_eq!(p.shortfall(), 0.0);
        assert!(p.is_sustainable());
        assert!(years(p.duration) > 40.0);
    }

    #[test]
    fn exactly_at_the_target_lasts_exactly_that_long() {
        let target = progress(9_000_000.0, assumptions()).target;
        let p = progress(target, assumptions());
        assert_close(p.ratio, 1.0);
        assert!((years(p.duration) - 40.0).abs() < 1e-6);
    }

    // ── 四個方向都要符合直覺 ──

    #[test]
    fn spending_more_lowers_progress() {
        let base = progress(9_000_000.0, assumptions());
        let more = progress(
            9_000_000.0,
            Assumptions {
                monthly_spending: 60_000.0,
                ..assumptions()
            },
        );
        assert!(more.actual_rate > base.actual_rate);
        assert!(more.ratio < base.ratio);
    }

    #[test]
    fn lasting_longer_lowers_progress() {
        let mut last = f64::INFINITY;
        for n in (10..=70).step_by(2) {
            let p = progress(
                9_000_000.0,
                Assumptions {
                    years: f64::from(n),
                    ..assumptions()
                },
            );
            assert!(p.ratio < last, "{n} 年");
            last = p.ratio;
        }
    }

    #[test]
    fn higher_return_raises_progress() {
        let six = progress(9_000_000.0, assumptions());
        let eight = progress(
            9_000_000.0,
            Assumptions {
                nominal_return: 0.08,
                ..assumptions()
            },
        );
        assert!(eight.ratio > six.ratio);
    }

    #[test]
    fn more_assets_raises_progress() {
        let less = progress(9_000_000.0, assumptions());
        let more = progress(10_000_000.0, assumptions());
        assert!(more.ratio > less.ratio);
        assert!(more.actual_rate < less.actual_rate);
    }

    #[test]
    fn zero_or_nan_inputs_give_none() {
        let zero_spending = Assumptions {
            monthly_spending: 0.0,
            ..assumptions()
        };
        let nan_spending = Assumptions {
            monthly_spending: f64::NAN,
            ..assumptions()
        };
        assert_eq!(freedom_progress(9_000_000.0, zero_spending), None);
        assert_eq!(freedom_progress(9_000_000.0, nan_spending), None);
        assert_eq!(freedom_progress(0.0, assumptions()), None);
    }

    #[test]
    fn defaults_are_inside_their_ranges_and_on_a_step() {
        for (range, default, step) in [
            (RETURN_PERCENT_RANGE, DEFAULT_RETURN_PERCENT, PERCENT_STEP),
            (YEARS_RANGE, DEFAULT_YEARS, YEARS_STEP),
        ] {
            assert!(range.contains(&default));
            assert_eq!(((default - range.start()) / step).fract(), 0.0);
        }
    }
}
