//! 外觀：配色、間距、圓角、字級（design tokens），以及把它們套用到 egui。
//!
//! 所有「長什麼樣子」的數值都只在這裡定義，各頁面只引用名稱（`space::MD`、`palette(ui).muted`），
//! 不再到處寫 `add_space(20.0)`、`corner_radius(8.0)`。
//!
//! **漲紅跌綠**（台股慣例）也只在這裡定義一次，其他地方都呼叫 `change_color`。
//! 紅綠只用在漲跌；分類、走勢線等不代表漲跌的東西不要用紅綠。

use eframe::egui::{
    self, Color32, CornerRadius, FontFamily, FontId, Margin, Stroke, Style, TextStyle, Theme, Vec2,
};

// ── 漲跌與資料色（亮暗兩種主題共用） ─────────────────────────

/// 漲（台股：紅）
pub const UP: Color32 = Color32::from_rgb(230, 72, 72);
/// 跌（台股：綠）
pub const DOWN: Color32 = Color32::from_rgb(56, 172, 96);

/// 總資產走勢線、強調色：不代表漲跌，用藍色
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

// ── Design tokens ──────────────────────────────────────────
//
// `pub mod` 當命名空間用：寫起來是 `space::MD`、`radius::SM`，一看就知道是哪一類的數值。
// 這些都是 `const`，編譯時就代換成數字，沒有任何執行期成本。

/// 間距（像素）
pub mod space {
    pub const XS: f32 = 4.0;
    pub const SM: f32 = 8.0;
    pub const MD: f32 = 16.0;
    pub const LG: f32 = 24.0;
    pub const XL: f32 = 32.0;
}

/// 圓角（像素）
pub mod radius {
    /// 按鈕、輸入框、小色塊
    pub const SM: u8 = 6;
    /// 卡片
    pub const MD: u8 = 10;
}

/// 字級（像素）
pub mod text {
    pub const SMALL: f32 = 12.0;
    pub const BODY: f32 = 14.0;
    /// 區塊標題（卡片標題）
    pub const SECTION: f32 = 15.0;
    /// 頁面標題
    pub const TITLE: f32 = 22.0;
    /// KPI 卡片的大數字
    pub const KPI: f32 = 26.0;
}

/// 側邊欄寬度
pub const SIDEBAR_WIDTH: f32 = 196.0;

/// 一組主題色。亮色、暗色各一份，用 `palette(ui)` 依目前主題取用。
#[derive(Debug)]
pub struct Palette {
    /// 內容區背景
    pub bg: Color32,
    /// 側邊欄背景（比內容區略深／略淺，區隔但不搶眼）
    pub sidebar: Color32,
    /// 卡片底色
    pub card: Color32,
    /// 卡片、分隔線的淡邊框
    pub border: Color32,
    /// 主要文字
    pub text: Color32,
    /// 次要文字（說明、標題上方的小字）
    pub muted: Color32,
    /// 滑鼠移上去時的底色
    pub hover: Color32,
    /// 選中項目的底色（側邊欄、切換按鈕）
    pub selected: Color32,
    /// 橫條圖的底槽
    pub track: Color32,
    /// 警示（偏離期望、支出變多、錯誤訊息）：橘黃，不用紅色——紅色留給「漲」
    pub warn: Color32,
}

/// 亮色：帶一點暖色的米白，不是刺眼的純白
pub const LIGHT: Palette = Palette {
    bg: Color32::from_rgb(250, 249, 246),
    sidebar: Color32::from_rgb(242, 240, 235),
    card: Color32::from_rgb(255, 255, 255),
    border: Color32::from_rgb(229, 226, 219),
    text: Color32::from_rgb(41, 40, 37),
    muted: Color32::from_rgb(122, 119, 111),
    hover: Color32::from_rgb(234, 232, 226),
    selected: Color32::from_rgb(226, 234, 248),
    track: Color32::from_rgb(238, 236, 231),
    warn: Color32::from_rgb(204, 120, 20),
};

/// 暗色：暖灰，不是純黑
pub const DARK: Palette = Palette {
    bg: Color32::from_rgb(38, 38, 36),
    sidebar: Color32::from_rgb(31, 30, 29),
    card: Color32::from_rgb(47, 46, 43),
    border: Color32::from_rgb(62, 61, 57),
    text: Color32::from_rgb(236, 234, 228),
    muted: Color32::from_rgb(156, 152, 143),
    hover: Color32::from_rgb(58, 57, 53),
    selected: Color32::from_rgb(44, 58, 82),
    track: Color32::from_rgb(60, 59, 55),
    warn: Color32::from_rgb(232, 160, 64),
};

/// 目前主題的配色。回傳 `&'static`：兩份配色都是 `const`，活得跟整個程式一樣久。
pub fn palette(ui: &egui::Ui) -> &'static Palette {
    if ui.visuals().dark_mode {
        &DARK
    } else {
        &LIGHT
    }
}

/// 啟動時呼叫一次：亮色、暗色兩套樣式都設好，之後 egui 依系統主題自動切換。
pub fn install(ctx: &egui::Context) {
    ctx.style_mut_of(Theme::Light, |style| apply(style, &LIGHT));
    ctx.style_mut_of(Theme::Dark, |style| apply(style, &DARK));
}

/// 從 egui 的預設樣式出發，只改我們要的部分。
fn apply(style: &mut Style, p: &Palette) {
    // 字級
    let font = |size| FontId::new(size, FontFamily::Proportional);
    style.text_styles = [
        (TextStyle::Small, font(text::SMALL)),
        (TextStyle::Body, font(text::BODY)),
        (TextStyle::Button, font(text::BODY)),
        (TextStyle::Heading, font(text::TITLE)),
        (
            TextStyle::Monospace,
            FontId::new(text::BODY, FontFamily::Monospace),
        ),
    ]
    .into();

    // 間距：比 egui 預設寬鬆一點
    let spacing = &mut style.spacing;
    spacing.item_spacing = Vec2::new(space::SM, space::SM);
    spacing.button_padding = Vec2::new(10.0, 4.0);
    spacing.interact_size.y = 26.0;

    let v = &mut style.visuals;
    v.panel_fill = p.bg;
    v.window_fill = p.card;
    v.window_stroke = Stroke::new(1.0, p.border);
    v.window_corner_radius = CornerRadius::same(radius::MD);
    v.menu_corner_radius = CornerRadius::same(radius::SM);
    // 圖表底色、輸入框底色。圖表放在卡片上，用卡片色讓它融為一體
    v.extreme_bg_color = p.card;
    v.text_edit_bg_color = Some(p.bg);
    // 表格斑馬紋
    v.faint_bg_color = p.bg;
    v.weak_text_color = Some(p.muted);
    v.warn_fg_color = p.warn;
    // 可點的文字（支出分類名稱）用一般文字色，滑鼠移上去才出現底線，不要一整排藍字
    v.hyperlink_color = p.text;
    v.selection.bg_fill = p.selected;
    v.selection.stroke = Stroke::new(1.0, TREND);

    let w = &mut v.widgets;
    // 不能互動的東西（文字、分隔線、Frame::group 的邊框）
    w.noninteractive.bg_fill = p.card;
    w.noninteractive.bg_stroke = Stroke::new(1.0, p.border);
    w.noninteractive.fg_stroke = Stroke::new(1.0, p.text);
    // 按鈕平常：幾乎看不出底色，只有一點邊框
    w.inactive.weak_bg_fill = p.card;
    // bg_fill：勾選框的方塊、滑桿的軌道
    w.inactive.bg_fill = p.card;
    w.inactive.bg_stroke = Stroke::new(1.0, p.border);
    w.inactive.fg_stroke = Stroke::new(1.0, p.text);
    // 滑鼠移上去、按下去
    for state in [&mut w.hovered, &mut w.active, &mut w.open] {
        state.weak_bg_fill = p.hover;
        state.bg_fill = p.hover;
        state.bg_stroke = Stroke::new(1.0, p.border);
        state.fg_stroke = Stroke::new(1.0, p.text);
        state.expansion = 0.0;
    }
    for state in [
        &mut w.noninteractive,
        &mut w.inactive,
        &mut w.hovered,
        &mut w.active,
        &mut w.open,
    ] {
        state.corner_radius = CornerRadius::same(radius::SM);
    }
}

/// 卡片的外框：底色、淡邊框、圓角、內距。各頁面透過 `UiExt::card` 使用。
pub fn card_frame(p: &Palette) -> egui::Frame {
    egui::Frame::new()
        .fill(p.card)
        .stroke(Stroke::new(1.0, p.border))
        .corner_radius(CornerRadius::same(radius::MD))
        .inner_margin(Margin::same(space::MD as i8))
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

    #[test]
    fn palettes_keep_text_readable() {
        // 主要文字和背景的亮度要差夠多；次要文字介於兩者之間
        for p in [&LIGHT, &DARK] {
            let luma = |c: Color32| {
                f32::from(c.r()) * 0.3 + f32::from(c.g()) * 0.59 + f32::from(c.b()) * 0.11
            };
            let (bg, text, muted) = (luma(p.bg), luma(p.text), luma(p.muted));
            assert!((bg - text).abs() > 150.0, "{p:?}");
            assert!((bg - muted).abs() > 60.0, "{p:?}");
            assert!((bg - muted).abs() < (bg - text).abs(), "{p:?}");
        }
    }
}
