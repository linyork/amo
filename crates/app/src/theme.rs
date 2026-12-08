//! 顏色。**漲紅跌綠**（台股慣例）只在這裡定義一次，其他地方都呼叫 `change_color`。
//! 紅綠只用在漲跌；分類、走勢線等不代表漲跌的東西不要用紅綠。

use eframe::egui::Color32;

/// 漲（台股：紅）
pub const UP: Color32 = Color32::from_rgb(230, 72, 72);
/// 跌（台股：綠）
pub const DOWN: Color32 = Color32::from_rgb(56, 172, 96);

/// 總資產走勢線：不代表漲跌，用藍色
pub const TREND: Color32 = Color32::from_rgb(78, 140, 230);

/// 生活支出（分類色，不是漲跌）
pub const LIVING: Color32 = TREND;
/// 一次性支出（分類色，避開紅綠，也避開警示用的橘黃）
pub const ONE_OFF: Color32 = Color32::from_rgb(160, 120, 220);

/// 依正負決定顏色：正紅、負綠、0 用 `neutral`（通常是一般文字色）。
pub fn change_color(value: f64, neutral: Color32) -> Color32 {
    if value > 0.0 {
        UP
    } else if value < 0.0 {
        DOWN
    } else {
        neutral
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn taiwan_convention_up_is_red() {
        let neutral = Color32::GRAY;
        assert_eq!(change_color(0.0123, neutral), UP);
        assert_eq!(change_color(-0.0123, neutral), DOWN);
        assert_eq!(change_color(0.0, neutral), neutral);
        // 確認 UP 真的偏紅、DOWN 真的偏綠（防止哪天有人把常數改反）
        assert!(UP.r() > UP.g());
        assert!(DOWN.g() > DOWN.r());
    }
}
