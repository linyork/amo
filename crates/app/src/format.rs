//! 數字的顯示格式。所有金額、比率都從這裡轉成字串，
//! P7 的「隱藏金額」「展示模式」只要改這一個地方。
//!
//! 比率的輸入一律是小數（core 的慣例）：`0.243` 顯示成 `24.30%`。

/// 金額：四捨五入到元，加千分位。`7327399.4` → `7,327,399`
pub fn amount(value: f64) -> String {
    // `as` 從 f64 轉 i64：小數直接截掉（所以先 round）、超出範圍會飽和到 i64::MAX、NaN 變 0。
    // 標準函式庫沒有 `impl From<f64> for i64`，因為這個轉換可能失真，`as` 是「我知道會失真」的明確寫法。
    let rounded = value.round() as i64;
    let sign = if rounded < 0 { "-" } else { "" };
    format!("{sign}{}", group_thousands(rounded.unsigned_abs()))
}

/// 變化金額：正數加 `+`。`123456` → `+123,456`，`-45678` → `-45,678`，`0` → `0`
pub fn signed_amount(value: f64) -> String {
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
#[cfg_attr(not(test), expect(dead_code, reason = "P4b 圖表的 Y 軸才會用到"))]
pub fn wan(value: f64) -> String {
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
    fn month_counts() {
        assert_eq!(months(18.46), "18.5 個月");
    }
}
