//! 總覽頁的「財務自由進度」卡片。計算在 core 的 `freedom` 模組，這裡只負責畫。

use amo_core::freedom::{FreedomProgress, TARGET_MULTIPLE};
use eframe::egui::{self, Rect, Sense, Vec2};

use crate::ui::format::{self, Money};
use crate::ui::theme::{self, space, text};
use crate::ui::widgets::UiExt;

/// 進度條高度
const BAR_HEIGHT: f32 = 12.0;

pub(super) fn show(ui: &mut egui::Ui, progress: &FreedomProgress, money: Money) {
    ui.section_header(
        "財務自由進度",
        &format!("以每年提領 {:.0}% 估算", 100.0 / TARGET_MULTIPLE),
    );
    ui.add_space(space::XS);
    // 百分比和年數不是金額：隱藏金額時照常顯示
    ui.label(
        egui::RichText::new(format::percent(progress.ratio))
            .size(text::KPI)
            .strong(),
    );
    progress_bar(ui, progress.ratio);
    ui.add_space(space::SM);

    let goal = format!(
        "目標 {}（年支出 × {TARGET_MULTIPLE:.0}）",
        money.amount(progress.target)
    );
    if progress.shortfall() > 0.0 {
        ui.note(format!(
            "{goal}　差距 {}",
            money.amount(progress.shortfall())
        ));
    } else {
        ui.note(format!("{goal}　已達目標"));
    }
    ui.note(format!(
        "目前資產可支應 {:.1} 年的支出",
        progress.years_covered
    ));
}

/// 用 Painter 畫：灰色底條＋藍色填到目前進度。進度不是漲跌，不用紅綠。
fn progress_bar(ui: &mut egui::Ui, ratio: f64) {
    let size = Vec2::new(ui.available_width(), BAR_HEIGHT);
    let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
    let p = theme::palette(ui);
    let painter = ui.painter();
    let round = rect.height() / 2.0;
    painter.rect_filled(rect, round, p.track);
    painter.rect_filled(filled(rect, ratio), round, theme::TREND);
    response.on_hover_text(format!(
        "可支應 {:.1} 年／目標 {TARGET_MULTIPLE:.0} 年",
        ratio * TARGET_MULTIPLE
    ));
}

/// 進度條填色的範圍：從左邊填到 `ratio`。超過目標（> 1）就填滿，不會畫出卡片外。
fn filled(rect: Rect, ratio: f64) -> Rect {
    // `clamp` 遇到 NaN 會原樣回傳 NaN，所以 NaN 要先自己處理成 0
    let ratio = if ratio.is_nan() {
        0.0
    } else {
        ratio.clamp(0.0, 1.0) as f32
    };
    Rect::from_min_size(rect.min, Vec2::new(rect.width() * ratio, rect.height()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::pos2;

    fn bar() -> Rect {
        Rect::from_min_size(pos2(10.0, 20.0), Vec2::new(200.0, BAR_HEIGHT))
    }

    #[test]
    fn fills_up_to_ratio() {
        assert_eq!(filled(bar(), 0.584).width(), 200.0 * 0.584_f32);
        assert_eq!(filled(bar(), 0.584).min, bar().min);
    }

    #[test]
    fn stays_inside_the_bar() {
        assert_eq!(filled(bar(), 1.7).width(), 200.0);
        assert_eq!(filled(bar(), -0.2).width(), 0.0);
        assert_eq!(filled(bar(), f64::NAN).width(), 0.0);
    }
}
