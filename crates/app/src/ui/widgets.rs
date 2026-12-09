//! 各頁面共用的元件：卡片、區塊標題、側邊欄項目、表格。
//!
//! 主要用 **extension trait**（`UiExt`）提供：`Ui` 是 egui 的型別，我們不能直接幫它加方法，
//! 但可以定義自己的 trait 並 `impl UiExt for Ui`。之後只要 `use crate::ui::widgets::UiExt;`，
//! 就能寫 `ui.card(|ui| …)`，和 egui 原生的 `ui.label(…)` 一樣自然。

use std::f32::consts::TAU;

use eframe::egui::{
    self, Align, Color32, Layout, Pos2, Response, RichText, Sense, Shape, Stroke, Ui, Vec2,
};
use egui_extras::{Column, TableBuilder};

use crate::ui::layout;
use crate::ui::theme::{self, palette, space, text};

/// 表格的列高、表頭高
pub const ROW_HEIGHT: f32 = 28.0;
pub const HEADER_HEIGHT: f32 = 30.0;

/// 共用元件，寫成 `egui::Ui` 的方法：`ui.card(…)`、`ui.note(…)`（原理見檔案開頭）。
pub trait UiExt {
    /// 一張卡片（撐滿可用寬度），回傳內容閉包的回傳值。
    fn card<R>(&mut self, add: impl FnOnce(&mut Ui) -> R) -> R;

    /// 卡片的標題列：標題，後面接一段次要說明（可以是空字串）。
    fn section_header(&mut self, title: &str, subtitle: &str);

    /// 頁面最上方的大標題。
    fn page_title(&mut self, title: &str);

    /// 次要文字（小字、淡色），用在說明與附註。
    fn note(&mut self, text: impl Into<String>) -> Response;

    /// 小字但指定顏色（例如 KPI 卡片下方的漲跌）。
    fn note_colored(&mut self, text: impl Into<String>, color: egui::Color32) -> Response;

    /// 圖例的一項：小色塊＋文字。
    fn legend_item(&mut self, color: egui::Color32, label: &str);

    /// 主要按鈕：強調色實心底，一個畫面最多一個（例如「儲存」）。
    fn primary_button(&mut self, label: &str) -> Response;

    /// 側邊欄的一個項目：選中時有底色，滑鼠移上去時淡淡亮起。
    fn nav_item(&mut self, label: &str, selected: bool) -> Response;

    /// 設定列：左邊標題＋說明，右邊一個左右滑動的開關。整列都可以點。
    fn toggle_row(&mut self, on: &mut bool, title: &str, description: &str) -> Response;
}

impl UiExt for Ui {
    fn card<R>(&mut self, add: impl FnOnce(&mut Ui) -> R) -> R {
        theme::card_frame(palette(self))
            .show(self, |ui| {
                ui.set_min_width(ui.available_width());
                add(ui)
            })
            .inner
    }

    fn section_header(&mut self, title: &str, subtitle: &str) {
        self.horizontal(|ui| {
            ui.label(RichText::new(title).size(text::SECTION).strong());
            if !subtitle.is_empty() {
                ui.note(subtitle);
            }
        });
        self.add_space(space::XS);
    }

    fn page_title(&mut self, title: &str) {
        self.label(RichText::new(title).size(text::TITLE).strong());
    }

    fn note(&mut self, content: impl Into<String>) -> Response {
        let color = palette(self).muted;
        self.note_colored(content, color)
    }

    fn note_colored(&mut self, content: impl Into<String>, color: egui::Color32) -> Response {
        self.label(RichText::new(content).size(text::SMALL).color(color))
    }

    fn legend_item(&mut self, color: egui::Color32, label: &str) {
        let (swatch, _) = self.allocate_exact_size(Vec2::splat(10.0), Sense::hover());
        self.painter().rect_filled(swatch, 3.0, color);
        self.note(label);
    }

    fn primary_button(&mut self, label: &str) -> Response {
        let button = egui::Button::new(RichText::new(label).color(egui::Color32::WHITE))
            .fill(theme::TREND)
            .stroke(egui::Stroke::NONE);
        self.add(button)
    }

    fn toggle_row(&mut self, on: &mut bool, title: &str, description: &str) -> Response {
        let row = self.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                ui.label(title);
                ui.note(description);
            });
            // 開關貼齊右邊
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| toggle(ui, on))
                .inner
        });
        let mut response = row.inner;
        // 點文字也能切換：在整列上再註冊一次點擊
        let whole = self.interact(row.response.rect, response.id.with("row"), Sense::click());
        if whole.clicked() && !response.clicked() {
            *on = !*on;
            response.mark_changed();
        }
        response
    }

    fn nav_item(&mut self, label: &str, selected: bool) -> Response {
        let p = palette(self);
        let size = Vec2::new(self.available_width(), 34.0);
        let (rect, response) = self.allocate_exact_size(size, Sense::click());
        let fill = if selected {
            p.selected
        } else if response.hovered() {
            p.hover
        } else {
            egui::Color32::TRANSPARENT
        };
        let painter = self.painter();
        painter.rect_filled(rect, theme::radius::SM, fill);
        let color = if selected { p.text } else { p.muted };
        painter.text(
            rect.left_center() + Vec2::new(12.0, 0.0),
            egui::Align2::LEFT_CENTER,
            label,
            egui::FontId::proportional(text::BODY),
            color,
        );
        response
    }
}

/// 卡片下方附註的閉包。
///
/// 每張卡片的閉包型別都不一樣（捕獲的變數不同），要放進同一個 `Vec`，
/// 就得用 `Box<dyn …>` 把它們統一成同一種型別（trait object）。
/// `'a`：閉包可以借用呼叫端的區域變數（例如 `money`、`s`），只要活得比這一排卡片久。
pub type Extra<'a> = Box<dyn FnOnce(&mut Ui) + 'a>;

/// 一張 KPI 卡片的內容：小標題、大數字、下方附註。
pub struct Kpi<'a> {
    title: &'a str,
    value: String,
    extra: Extra<'a>,
}

impl<'a> Kpi<'a> {
    /// `extra`：「任何吃一個 `&mut Ui`、只會被呼叫一次的東西」，畫卡片最下面那行附註。
    pub fn new(title: &'a str, value: String, extra: impl FnOnce(&mut Ui) + 'a) -> Self {
        Kpi {
            title,
            value,
            extra: Box::new(extra),
        }
    }
}

/// 等寬、**等高**的 KPI 卡片；寬度不夠時自動分成好幾排（RWD）。
///
/// immediate mode 畫第一張卡片時，還不知道後面的卡片會多高。
/// 所以每一幀量出「最高的那張原本要多高」，存進 egui 的暫存記憶體；
/// 下一幀所有卡片都撐到這個高度。高度有變時多要求重畫一幀，畫面就會馬上對齊。
pub fn kpi_row(ui: &mut Ui, id: &str, kpis: Vec<Kpi<'_>>) {
    // 用字串當 key（例如 "overview_kpis"）：每一頁的卡片列各自記自己的高度
    let key = egui::Id::unique(id);
    let ctx = ui.ctx().clone();
    let target: f32 = ctx.data(|d| d.get_temp(key)).unwrap_or(0.0);

    // 一排放幾張：純函式算（layout.rs 有測試），例如 5 張在中等寬度排成 3＋2
    let per_row = layout::kpi_columns(kpis.len(), ui.available_width());
    let mut tallest: f32 = 0.0;
    let mut cards = kpis.into_iter();
    loop {
        // by_ref：借用同一個迭代器，每次從「上次拿到的地方」再拿 per_row 張。
        // 不加 by_ref 的話，take 會把 cards 整個拿走（move），下一圈就沒得用了
        let row: Vec<Kpi<'_>> = cards.by_ref().take(per_row).collect();
        if row.is_empty() {
            break;
        }
        // 最後一排卡片比較少時，仍切成 per_row 欄：卡片寬度和上一排一樣，右邊留空
        let row_tallest = ui.columns(per_row, |columns| {
            columns
                .iter_mut()
                // zip：第 i 個欄位配第 i 張卡片；卡片用完就停，多的欄位留空
                .zip(row)
                .map(|(column, kpi)| {
                    // columns 給的子區塊預設會把文字拉寬填滿，換成一般的由上往下排
                    column
                        .with_layout(Layout::top_down(Align::Min), |ui| kpi_card(ui, kpi, target))
                        .inner
                })
                .fold(0.0, f32::max)
        });
        tallest = tallest.max(row_tallest);
    }

    if (tallest - target).abs() > 0.5 {
        ctx.data_mut(|d| d.insert_temp(key, tallest));
        ctx.request_repaint();
    }
}

/// 畫一張 KPI 卡片，回傳內容「原本」的高度（撐高之前）。
fn kpi_card(ui: &mut Ui, kpi: Kpi<'_>, min_height: f32) -> f32 {
    ui.card(|ui| {
        // 要在畫內容「之前」呼叫：set_min_height 是從目前游標位置往下撐，
        // 畫完內容才呼叫的話，會在內容下面再多撐一段
        ui.set_min_height(min_height);
        // scope 量的是內容本身的高度，不受上面撐高的影響
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing.y = space::XS;
            ui.note(kpi.title);
            ui.label(RichText::new(kpi.value).size(text::KPI).strong());
            (kpi.extra)(ui);
        })
        .response
        .rect
        .height()
    })
}

/// 有外框的表格：圓角淡邊框包住整張表，撐滿可用寬度。
pub fn framed_table<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    let p = palette(ui);
    egui::Frame::new()
        .stroke(egui::Stroke::new(1.0, p.border))
        .corner_radius(theme::radius::SM)
        .inner_margin(egui::Margin::symmetric(space::SM as i8, space::XS as i8))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            add(ui)
        })
        .inner
}

/// 表格的共同設定：斑馬紋、不能拖曳欄寬、不捲動（外層已經有捲動）。
/// 記得要有一欄是 `Column::remainder()`，表格才會撐滿整個寬度。
pub fn table(ui: &mut Ui) -> TableBuilder<'_> {
    TableBuilder::new(ui)
        .striped(true)
        .resizable(false)
        .vscroll(false)
        .cell_layout(Layout::left_to_right(Align::Center))
}

/// 數字欄的欄寬：依內容自動，但不小於 `min`（避免數字變長時欄寬跳動）。
pub fn number_column(min: f32) -> Column {
    Column::auto().at_least(min)
}

/// 表頭下方的分隔線。每一格各畫一段，往左右多畫半個間距，接起來才是一整條。
pub fn header_divider(ui: &Ui) {
    let rect = ui.max_rect();
    let half_gap = ui.spacing().item_spacing.x / 2.0;
    let stroke = egui::Stroke::new(1.0, palette(ui).border);
    // 線畫在格子外面一點點；設了 clip(true) 的欄位會把格子外的東西裁掉，
    // 所以複製一支畫筆、把裁切範圍放大到線的位置。
    // 注意：`with_clip_rect` 會和原本的範圍取交集（只能縮小），放大要用 `set_clip_rect`
    let mut painter = ui.painter().clone();
    painter.set_clip_rect(ui.clip_rect().expand2(egui::vec2(half_gap, 4.0)));
    painter.hline(
        (rect.left() - half_gap)..=(rect.right() + half_gap),
        rect.bottom() + 2.0,
        stroke,
    );
}

/// 表頭的一格：次要文字色、粗體、下方分隔線。數字欄靠右。
pub fn header_cell(ui: &mut Ui, title: &str, numeric: bool) {
    header_divider(ui);
    let color = palette(ui).muted;
    let text = RichText::new(title).size(text::SMALL).strong().color(color);
    if numeric {
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| ui.label(text));
    } else {
        ui.label(text);
    }
}

/// 數字靠右對齊的一格。
pub fn number_cell(ui: &mut Ui, content: impl Into<egui::WidgetText>) {
    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
        ui.label(content);
    });
}

/// 左右滑動的開關（iOS／macOS 那種）。改的是 `on` 指向的那個 `bool`。
///
/// `&mut bool`：開關不擁有這個值，只是暫時借來改；值本身還是存在呼叫端
/// （例如 `self.privacy.hide_amounts`），下一幀再借一次。
pub fn toggle(ui: &mut Ui, on: &mut bool) -> Response {
    let size = Vec2::new(36.0, 20.0);
    let (rect, mut response) = ui.allocate_exact_size(size, Sense::click());
    if response.clicked() {
        *on = !*on;
        response.mark_changed();
    }
    // 圓點滑過去的位置：0.0（關）～1.0（開），egui 會在幾幀內平滑過渡
    let t = ui.ctx().animate_bool_responsive(response.id, *on);

    let p = palette(ui);
    // 關的時候用半透明的次要文字色：亮色、暗色背景上都看得出開關的形狀
    let track = if *on {
        theme::TREND
    } else {
        p.muted.linear_multiply(0.45)
    };
    let radius = rect.height() / 2.0;
    let painter = ui.painter();
    painter.rect_filled(rect, radius, track);
    let knob_x = egui::lerp((rect.left() + radius)..=(rect.right() - radius), t);
    let knob = egui::pos2(knob_x, rect.center().y);
    painter.circle_filled(knob, radius - 3.0, egui::Color32::WHITE);
    if response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    response
}

/// 「重新整理」圖示按鈕：滑鼠移上去顯示文字提示。
///
/// `loading = true`（正在讀取）時點不了，圖示本身每秒轉一圈，代替旁邊另外的轉圈圈。
///
/// 圖示用 Painter 自己畫（一段圓弧＋箭頭），不靠字型：
/// egui 預設沒有內建圖示字型，用 `⟳` 這類符號的話，Windows 和 macOS 可能長得不一樣，甚至變成方塊。
pub fn refresh_button(ui: &mut Ui, loading: bool) -> Response {
    let response = ui
        .add_enabled(!loading, egui::Button::new("").min_size(Vec2::splat(28.0)))
        .on_hover_text("重新整理")
        .on_disabled_hover_text("讀取中…");

    let rotation = if loading {
        // immediate mode 沒有「動畫」這種東西：每一幀依目前時間算出角度，
        // 再要求 egui 馬上畫下一幀，連起來就是在轉。讀完後不再要求重畫，就停了。
        ui.ctx().request_repaint();
        spin_angle(ui.input(|i| i.time))
    } else {
        0.0
    };
    // 讀取中按鈕是停用的，但圖示維持一般顏色：轉動要看得清楚
    let color = ui.visuals().widgets.style(&response).fg_stroke.color;
    ui.painter()
        .extend(refresh_icon(response.rect.center(), 7.0, rotation, color));
    response
}

/// 轉一圈要幾秒
const SPIN_PERIOD: f64 = 1.0;

/// `time`（app 啟動後經過的秒數）→ 旋轉角度（弧度，0～一圈）。
///
/// 先用 f64 取餘數再轉 f32：`time` 會一直變大，直接轉 f32 久了會失去小數精度，轉起來一頓一頓的。
fn spin_angle(time: f64) -> f32 {
    (time.rem_euclid(SPIN_PERIOD) / SPIN_PERIOD) as f32 * TAU
}

/// 圖示從右上方開始，順時針繞大約 4/5 圈，終點在正上方偏左，箭頭朝右（↻）。
const ARC_START: f32 = -TAU * 40.0 / 360.0;
const ARC_SWEEP: f32 = TAU * 290.0 / 360.0;

/// 重新整理圖示的形狀：圓弧（折線）＋終點的三角形箭頭。和畫圖分開，才能不靠畫面測試。
///
/// `rotation`：整個圖示順時針轉多少（弧度）。螢幕座標的 y 軸朝下，所以角度變大是順時針。
fn refresh_icon(center: Pos2, radius: f32, rotation: f32, color: Color32) -> Vec<Shape> {
    const STEPS: usize = 24;
    let start = ARC_START + rotation;
    let at = |angle: f32| center + Vec2::angled(angle) * radius;
    let points: Vec<Pos2> = (0..=STEPS)
        .map(|i| at(start + ARC_SWEEP * i as f32 / STEPS as f32))
        .collect();

    // 箭頭沿著終點的切線方向（順時針前進的方向）
    let end_angle = start + ARC_SWEEP;
    let end = at(end_angle);
    let dir = Vec2::angled(end_angle + TAU / 4.0);
    let normal = dir.rot90();
    let back = end - dir * 2.0;
    let head = vec![end + dir * 3.0, back + normal * 3.5, back - normal * 3.5];

    vec![
        Shape::line(points, Stroke::new(1.8, color)),
        Shape::convex_polygon(head, color, Stroke::NONE),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::Rect;

    #[test]
    fn refresh_icon_stays_inside_button() {
        let center = Pos2::new(14.0, 14.0);
        let button = Rect::from_center_size(center, Vec2::splat(28.0));
        // 轉到任何角度都不能超出按鈕
        for step in 0..8 {
            let rotation = TAU * step as f32 / 8.0;
            let shapes = refresh_icon(center, 7.0, rotation, Color32::WHITE);
            assert_eq!(shapes.len(), 2);
            for shape in &shapes {
                assert!(
                    button.contains_rect(shape.visual_bounding_rect()),
                    "轉 {rotation} 時超出：{shape:?}"
                );
            }
        }
    }

    #[test]
    fn spin_angle_wraps_every_period() {
        assert_eq!(spin_angle(0.0), 0.0);
        assert!((spin_angle(0.25) - TAU / 4.0).abs() < 1e-5);
        // 開了一整天之後還是同一個角度，不會因為精度變差而跳動
        assert!((spin_angle(86_400.25) - TAU / 4.0).abs() < 1e-5);
    }

    #[test]
    fn arrow_points_clockwise_at_the_top() {
        // 終點在上半部（y 比圓心小），箭頭往右（x 方向為正）
        let end_angle = ARC_START + ARC_SWEEP;
        assert!(Vec2::angled(end_angle).y < 0.0);
        assert!(Vec2::angled(end_angle + TAU / 4.0).x > 0.0);
    }
}
