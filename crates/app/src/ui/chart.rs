//! 圖表共用的小工具：日期 ↔ X 軸數值、軸上的標籤。
//!
//! egui_plot 的座標只認 `f64`，所以日期要先換成「從西元 1 年 1 月 1 日算起的第幾天」。

use chrono::{Datelike, NaiveDate};
use egui_plot::{HoverPosition, Plot};

/// 總覽頁圖表的共同設定：固定高度、X 軸是日期、不能拖曳縮放（期間由按鈕切換）。
pub fn plot(id: &str, height: f32) -> Plot<'static> {
    Plot::new(id)
        .height(height)
        .allow_zoom(false)
        .allow_drag(false)
        .allow_scroll(false)
        .allow_boxed_zoom(false)
        // 圖表放在卡片裡，不要再畫一層底色；只留橫向格線，畫面比較乾淨
        .show_background(false)
        .show_grid([false, true])
        .x_axis_formatter(|mark, range| date_tick(mark.value, range.end() - range.start()))
}

/// 滑鼠靠近資料點時的提示：日期（星期）＋數值。數值怎麼格式化由呼叫端決定。
///
/// `value: impl Fn(f64) -> String`：函式或閉包都可以，例如 `format::percent`（函式本身也是值）
/// 或 `|v| money.amount(v)`（帶著 money 的閉包）。
pub fn hover_label(hover: &HoverPosition<'_>, value: impl Fn(f64) -> String) -> Option<String> {
    let HoverPosition::NearDataPoint { position, .. } = hover else {
        return None;
    };
    let date = x_to_date(position.x)?;
    Some(format!(
        "{}\n{}",
        date_with_weekday(date),
        value(position.y)
    ))
}

/// 日期 → X 軸數值。
///
/// `num_days_from_ce()` 回傳 `i32`，而 `i32 → f64` 一定不會失真（f64 能精確表示所有 i32），
/// 所以標準函式庫有 `impl From<i32> for f64`，這裡不用 `as`。
pub fn date_to_x(date: NaiveDate) -> f64 {
    f64::from(date.num_days_from_ce())
}

/// X 軸數值 → 日期（滑鼠位置、軸刻度不一定剛好是整數天，先四捨五入）。
///
/// 反方向 `f64 → i32` 可能失真（有小數、可能超出範圍），標準函式庫沒有 `From`，只能用 `as`；
/// 超出範圍時 `as` 會飽和，再交給 `from_num_days_from_ce_opt` 判斷，不合法就是 `None`。
pub fn x_to_date(x: f64) -> Option<NaiveDate> {
    NaiveDate::from_num_days_from_ce_opt(x.round() as i32)
}

/// X 軸刻度的文字。看的範圍超過半年時只顯示年月，否則顯示月日。
pub fn date_tick(x: f64, visible_days: f64) -> String {
    match x_to_date(x) {
        Some(date) if visible_days > 180.0 => date.format("%Y-%m").to_string(),
        Some(date) => date.format("%m-%d").to_string(),
        None => String::new(),
    }
}

/// 滑鼠提示裡的日期，例如 `2026-12-07（一）`。
pub fn date_with_weekday(date: NaiveDate) -> String {
    const WEEKDAYS: [&str; 7] = ["一", "二", "三", "四", "五", "六", "日"];
    let weekday = WEEKDAYS[date.weekday().num_days_from_monday() as usize];
    format!("{}（{weekday}）", date.format("%Y-%m-%d"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::format::Money;
    use egui_plot::PlotPoint;

    fn date(y: i32, m: u32, d: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, d).expect("合法日期")
    }

    #[test]
    fn round_trip() {
        let d = date(2026, 12, 7);
        assert_eq!(x_to_date(date_to_x(d)), Some(d));
        // 相鄰兩天差 1
        assert_eq!(date_to_x(date(2026, 12, 8)) - date_to_x(d), 1.0);
    }

    #[test]
    fn fractional_x_rounds_to_nearest_day() {
        let x = date_to_x(date(2026, 12, 7));
        assert_eq!(x_to_date(x + 0.4), Some(date(2026, 12, 7)));
        assert_eq!(x_to_date(x + 0.6), Some(date(2026, 12, 8)));
    }

    #[test]
    fn out_of_range_is_none() {
        assert_eq!(x_to_date(f64::MAX), None);
        assert_eq!(x_to_date(-1e12), None);
    }

    #[test]
    fn tick_format_depends_on_visible_range() {
        let x = date_to_x(date(2026, 12, 7));
        assert_eq!(date_tick(x, 365.0), "2026-12");
        assert_eq!(date_tick(x, 30.0), "12-07");
    }

    #[test]
    fn hover_near_point_shows_date_and_value() {
        let hover = HoverPosition::NearDataPoint {
            plot_name: "總資產",
            position: PlotPoint::new(date_to_x(date(2026, 12, 7)), 7_327_399.0),
            index: 0,
        };
        // 金額用閉包，帶著 Money 進去
        assert_eq!(
            hover_label(&hover, |v| Money::PLAIN.amount(v)),
            Some("2026-12-07（一）\n7,327,399".to_owned())
        );
    }

    #[test]
    fn hover_elsewhere_shows_nothing() {
        let hover = HoverPosition::Elsewhere {
            position: PlotPoint::new(0.0, 0.0),
        };
        assert_eq!(hover_label(&hover, crate::ui::format::percent), None);
    }

    #[test]
    fn weekday_in_chinese() {
        // 2026-12-07 是星期一
        assert_eq!(date_with_weekday(date(2026, 12, 7)), "2026-12-07（一）");
    }
}
