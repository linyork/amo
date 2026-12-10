//! 數字的顯示格式。所有金額、比率都從這裡轉成字串。
//!
//! - 金額一律透過 `Money`：它知道現在要不要隱藏（`***`）、要不要縮小（展示模式 ×0.1）。
//!   底下的 `amount`／`signed_amount`／`wan` 是私有的，模組外面叫不到，
//!   所以不可能有哪個畫面「忘了」套用隱藏或展示模式。
//! - 比率、月數不是金額，縮放後不變、也不會洩漏金額，直接用 `percent` 等函式。
//!
//! 比率的輸入一律是小數（core 的慣例）：`0.243` 顯示成 `24.30%`。

/// 隱藏金額時顯示的文字
pub const HIDDEN: &str = "***";
/// 展示模式的縮放倍率
const DEMO_FACTOR: f64 = 0.1;

/// 右上角的兩個開關。
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Privacy {
    pub hide_amounts: bool,
    pub demo: bool,
}

impl Privacy {
    /// 投資相關的金額（總覽、投資頁、現金）：展示模式時 ×0.1。
    pub fn investment(self) -> Money {
        Money {
            hidden: self.hide_amounts,
            factor: if self.demo { DEMO_FACTOR } else { 1.0 },
        }
    }

    /// 生活支出、準備金：展示模式也維持真實金額（PLAN §4）。
    pub fn real(self) -> Money {
        Money {
            hidden: self.hide_amounts,
            factor: 1.0,
        }
    }
}

/// 「金額要怎麼顯示」。
///
/// `Copy`：只有一個 bool 和一個 f64，複製比借用還便宜，所以方法都用 `self`（傳值）。
/// 也因為是 `Copy`，它可以被 `move` 進需要 `'static` 的閉包（例如長條圖的提示）。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Money {
    hidden: bool,
    factor: f64,
}

impl Money {
    /// 不隱藏、不縮放（測試用，或真的不需要任何處理的地方）
    #[cfg(test)]
    pub const PLAIN: Money = Money {
        hidden: false,
        factor: 1.0,
    };

    /// 顯示的就是真實金額（沒有隱藏、沒有縮放）。讓使用者輸入金額的地方，只在這時候開放編輯。
    pub fn is_exact(self) -> bool {
        !self.hidden && self.factor == 1.0
    }

    /// 金額，例如 `1,234,567`；隱藏時是 `***`。
    pub fn amount(self, value: f64) -> String {
        self.show(value, amount)
    }

    /// 帶正負號的金額，例如 `+12,000`；隱藏時是 `***`。
    pub fn signed_amount(self, value: f64) -> String {
        self.show(value, signed_amount)
    }

    /// 圖表軸。圖上的資料點用的是真實金額（形狀一樣，只是軸上的字不同），
    /// 所以縮放只發生在「轉成文字」這一步。
    pub fn wan(self, value: f64) -> String {
        self.show(value, wan)
    }

    /// `format: fn(f64) -> String`：函式指標。三個公開方法共用「先看隱藏、再縮放」的邏輯。
    fn show(self, value: f64, format: fn(f64) -> String) -> String {
        if self.hidden {
            HIDDEN.to_owned()
        } else {
            format(value * self.factor)
        }
    }
}

/// 金額：四捨五入到元，加千分位。`7327399.4` → `7,327,399`
fn amount(value: f64) -> String {
    // `as` 從 f64 轉 i64：小數直接截掉（所以先 round）、超出範圍會飽和到 i64::MAX、NaN 變 0。
    // 標準函式庫沒有 `impl From<f64> for i64`，因為這個轉換可能失真，`as` 是「我知道會失真」的明確寫法。
    let rounded = value.round() as i64;
    let sign = if rounded < 0 { "-" } else { "" };
    format!("{sign}{}", group_thousands(rounded.unsigned_abs()))
}

/// 變化金額：正數加 `+`。`123456` → `+123,456`，`-45678` → `-45,678`，`0` → `0`
fn signed_amount(value: f64) -> String {
    let text = amount(value);
    if value.round() > 0.0 {
        format!("+{text}")
    } else {
        text
    }
}

/// 比率：`0.243` → `24.30%`
pub fn percent(ratio: f64) -> String {
    format!("{:.2}%", clean_zero(ratio * 100.0))
}

/// 變化率：正數加 `+`。`0.0123` → `+1.23%`
pub fn signed_percent(ratio: f64) -> String {
    let value = clean_zero(ratio * 100.0);
    if value > 0.0 {
        // `{:+.2}`：`+` 旗標 = 永遠顯示正負號，`.2` = 小數 2 位
        format!("{value:+.2}%")
    } else {
        format!("{value:.2}%")
    }
}

/// 配置差距（已經是百分點）：`-10.0` → `-10.00 個百分點`
pub fn points(value: f64) -> String {
    let value = clean_zero(value);
    if value > 0.0 {
        format!("{value:+.2} 個百分點")
    } else {
        format!("{value:.2} 個百分點")
    }
}

/// 以「萬」為單位（圖表軸用）。1000 萬以上不顯示小數。
/// `7327399` → `732.7萬`，`123456789` → `12,346萬`
fn wan(value: f64) -> String {
    let wan = value / 10_000.0;
    if wan.abs() >= 1_000.0 {
        format!("{}萬", amount(wan))
    } else {
        format!("{:.1}萬", clean_zero(wan))
    }
}

/// 月數：`18.46` → `18.5 個月`
pub fn months(value: f64) -> String {
    format!("{value:.1} 個月")
}

/// `-0.001` 四捨五入到兩位會印成 `-0.00`；太接近 0 的一律當成 0。
fn clean_zero(value: f64) -> f64 {
    if value.abs() < 0.005 { 0.0 } else { value }
}

/// `7327399` → `"7,327,399"`。Rust 標準函式庫沒有千分位格式，要自己做。
fn group_thousands(n: u64) -> String {
    let digits = n.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (i, ch) in digits.chars().enumerate() {
        // 從右邊數過來剩下的位數是 3 的倍數，就在前面放逗號
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(ch);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn amounts_have_thousands_separators() {
        assert_eq!(amount(7_327_399.4), "7,327,399");
        assert_eq!(amount(7_327_399.5), "7,327,400");
        assert_eq!(amount(999.0), "999");
        assert_eq!(amount(1_000.0), "1,000");
        assert_eq!(amount(0.0), "0");
        assert_eq!(amount(-45_678.0), "-45,678");
        // -0.4 四捨五入是 -0，不要印成 "-0"
        assert_eq!(amount(-0.4), "0");
    }

    #[test]
    fn weird_floats_do_not_panic() {
        assert_eq!(amount(f64::NAN), "0");
        assert_eq!(amount(f64::INFINITY), "9,223,372,036,854,775,807");
    }

    #[test]
    fn signed_amounts() {
        assert_eq!(signed_amount(123_456.0), "+123,456");
        assert_eq!(signed_amount(-45_678.0), "-45,678");
        assert_eq!(signed_amount(0.3), "0");
    }

    #[test]
    fn percents() {
        assert_eq!(percent(0.243), "24.30%");
        assert_eq!(percent(1.0), "100.00%");
        assert_eq!(percent(-0.00001), "0.00%");
        assert_eq!(signed_percent(0.0123), "+1.23%");
        assert_eq!(signed_percent(-0.0123), "-1.23%");
        assert_eq!(signed_percent(0.0), "0.00%");
        assert_eq!(signed_percent(-0.00001), "0.00%");
    }

    #[test]
    fn allocation_points() {
        assert_eq!(points(-10.0), "-10.00 個百分點");
        assert_eq!(points(5.5), "+5.50 個百分點");
        assert_eq!(points(0.0), "0.00 個百分點");
    }

    #[test]
    fn wan_units() {
        assert_eq!(wan(7_327_399.0), "732.7萬");
        assert_eq!(wan(123_456_789.0), "12,346萬");
        assert_eq!(wan(0.0), "0.0萬");
        assert_eq!(wan(-500_000.0), "-50.0萬");
    }

    #[test]
    fn privacy_off_shows_real_amounts() {
        let privacy = Privacy::default();
        assert_eq!(privacy.investment().amount(7_327_399.0), "7,327,399");
        assert_eq!(privacy.real().amount(7_327_399.0), "7,327,399");
    }

    #[test]
    fn demo_scales_investment_only() {
        let privacy = Privacy {
            hide_amounts: false,
            demo: true,
        };
        assert_eq!(privacy.investment().amount(7_327_399.0), "732,740");
        assert_eq!(privacy.investment().signed_amount(123_450.0), "+12,345");
        assert_eq!(privacy.investment().wan(7_327_399.0), "73.3萬");
        // 生活支出維持真實金額
        assert_eq!(privacy.real().amount(32_000.0), "32,000");
    }

    #[test]
    fn available_cash_in_demo_is_scaled_as_a_whole() {
        // 展示模式的規則：(現金 − 準備金) × 0.1，不是 現金 × 0.1 − 準備金
        let (cash, reserve) = (3_000_000.0, 360_000.0);
        let demo = Privacy {
            hide_amounts: false,
            demo: true,
        };
        assert_eq!(demo.investment().amount(cash - reserve), "264,000");
    }

    #[test]
    fn hidden_wins_over_everything() {
        let privacy = Privacy {
            hide_amounts: true,
            demo: true,
        };
        for money in [privacy.investment(), privacy.real()] {
            assert_eq!(money.amount(7_327_399.0), HIDDEN);
            assert_eq!(money.signed_amount(-45_678.0), HIDDEN);
            assert_eq!(money.wan(7_327_399.0), HIDDEN);
        }
        // 比率不是金額，不受影響
        assert_eq!(percent(0.243), "24.30%");
    }

    #[test]
    fn month_counts() {
        assert_eq!(months(18.46), "18.5 個月");
    }
}
