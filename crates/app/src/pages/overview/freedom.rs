//! 總覽頁的「財務自由進度」卡片。計算在 core 的 `freedom` 模組，這裡只負責畫和收輸入。
//!
//! 三個輸入：預期年報酬、要撐幾年（兩條刻度滑桿），以及每月花費（輸入框＋兩個快捷按鈕）。
//! 提領率不是輸入，是算出來的結果（為什麼見 core 的 `freedom` 模組說明）。
//!
//! 滑桿是自己畫的，不用 egui 內建的 `Slider`：它沒有刻度點，而且軌道兩端的位置是它的內部細節，
//! 在底下另外畫刻度很難對齊。自己畫的話，「數值 ↔ x 座標」是幾個純函式，可以測試。
//! 兩條滑桿共用同一個元件，差別只在 [`Scale`]（範圍、間距、單位）。

use std::ops::RangeInclusive;
use std::path::PathBuf;

use amo_core::budget::Budget;
use amo_core::freedom::{
    self, Assumptions, Duration, FreedomProgress, INFLATION, MIN_MONTHLY_SPENDING, PERCENT_STEP,
    RETURN_PERCENT_RANGE, Settings, SpendingSource, YEARS_RANGE, YEARS_STEP,
};
use eframe::egui::{self, Align2, CursorIcon, FontId, Rect, Sense, Stroke, Vec2, pos2};

use super::budget;
use crate::data::{self, Loaded};
use crate::ui::format::{self, Money};
use crate::ui::theme::{self, space, text};
use crate::ui::widgets::UiExt;

/// 進度條高度
const BAR_HEIGHT: f32 = 12.0;
/// 左邊「預期年報酬」這些標籤的寬度：三列對齊
const LABEL_WIDTH: f32 = 76.0;
/// 滑桿寬度
const SLIDER_WIDTH: f32 = 260.0;
/// 滑桿整塊的高度：上面是軌道，下面是刻度數字
const SLIDER_HEIGHT: f32 = 34.0;
/// 軌道中心離滑桿頂端多遠
const TRACK_Y: f32 = 9.0;
/// 拖拉的圓點半徑；軌道左右各留這麼多，兩端的圓點才不會被切掉
const HANDLE_RADIUS: f32 = 7.0;
/// 每月花費輸入框的上限（只是防呆）
const MAX_MONTHLY_SPENDING: f64 = 10_000_000.0;

/// 一條刻度滑桿的刻度：範圍、每格多少、單位，以及每隔多少寫一個數字。
struct Scale {
    range: RangeInclusive<f64>,
    step: f64,
    unit: &'static str,
    label_every: f64,
}

/// 預期年報酬：2%～10%，每格 0.5%，整數寫數字
const RETURN_SCALE: Scale = Scale {
    range: RETURN_PERCENT_RANGE,
    step: PERCENT_STEP,
    unit: "%",
    label_every: 1.0,
};
/// 要撐幾年：10～70 年，每格 2 年，每 10 年寫數字
const YEARS_SCALE: Scale = Scale {
    range: YEARS_RANGE,
    step: YEARS_STEP,
    unit: " 年",
    label_every: 10.0,
};

/// 卡片的三個假設，加上花費預算。全部存在本機的 `freedom.toml`，下次打開還在。
///
/// 三個假設是**一改就存**（[`State::save_settings_if_changed`]）；預算是改草稿、按儲存才存。
///
/// 不能 `#[derive(Default)]`：那樣數值欄位會是 `f64` 的預設值 0.0（報酬 0%、撐 0 年），
/// 而 `SpendingSource` 根本沒有「預設是哪一個」的概念。所以手寫。
#[derive(Debug)]
pub struct State {
    /// 預期年報酬（名目，百分比：6% 存成 `6.0`）
    pub return_percent: f64,
    /// 要撐幾年
    pub years: f64,
    /// 每月花費從哪來
    pub spending: SpendingSource,
    /// 已儲存的預算；還沒設定過是 `None`
    pub budget: Option<Budget>,
    /// 上次寫進檔案的三個假設：和現在的比，不一樣才寫檔
    pub(super) saved_settings: Settings,
    /// 設定檔的位置；`None` = 不存檔（預覽截圖、測試、找不到使用者資料夾）
    pub(super) file_path: Option<PathBuf>,
    /// 預算設定蓋板：`Some` = 開著（裡面是正在改的草稿），`None` = 關著
    pub(super) editor: Option<Budget>,
    /// 設定頁「花費設定」的草稿；離開設定頁時清掉
    pub(super) settings_draft: Option<Budget>,
    /// 讀檔或存檔失敗的訊息
    pub(super) file_error: Option<String>,
}

impl Default for State {
    fn default() -> Self {
        let settings = Settings::default();
        State {
            return_percent: settings.return_percent,
            years: settings.years,
            spending: settings.spending,
            budget: None,
            saved_settings: settings,
            file_path: None,
            editor: None,
            settings_draft: None,
            file_error: None,
        }
    }
}

impl State {
    /// 正式啟動用：讀本機的 `freedom.toml`，還原上次的三個假設和預算。
    pub fn load_saved() -> Self {
        let file_path = data::freedom::default_path();
        let mut state = State {
            file_path: file_path.clone(),
            ..State::default()
        };
        match file_path.as_deref().map(data::freedom::load) {
            Some(Ok(Some(saved))) => state.restore(saved),
            Some(Err(error)) => {
                state.file_error = Some(format!("設定讀取失敗，先用預設值：{error:#}"));
            }
            // 找不到使用者資料夾，或還沒設定過
            None | Some(Ok(None)) => {}
        }
        state
    }

    /// 把讀進來的內容放進畫面狀態。檔案可能被手動改過，數字先整理過（`sanitized`）。
    fn restore(&mut self, saved: data::freedom::Saved) {
        let mut settings = saved.freedom.sanitized();
        let has_spending = saved
            .budget
            .as_ref()
            .is_some_and(|budget| budget.monthly_spending().is_some());
        if saved.legacy && has_spending {
            // 舊的 budget.toml 沒有存花費來源：沿用以前「有預算就用預算」的規則
            settings.spending = SpendingSource::Budget;
        } else if settings.spending == SpendingSource::Budget && !has_spending {
            // 存的是 [預算]，但預算被手動刪光了
            settings.spending = SpendingSource::WithOneOff;
        }
        self.apply(settings);
        // 舊檔讀進來時，saved_settings 刻意留預設值：和現在不同，下一幀就會存成新的 freedom.toml
        if !saved.legacy {
            self.saved_settings = settings;
        }
        self.budget = saved.budget;
    }

    /// 現在畫面上的三個假設。
    pub(super) fn settings(&self) -> Settings {
        Settings {
            return_percent: self.return_percent,
            years: self.years,
            spending: self.spending,
        }
    }

    fn apply(&mut self, settings: Settings) {
        self.return_percent = settings.return_percent;
        self.years = settings.years;
        self.spending = settings.spending;
    }

    /// 三個假設和上次存的不一樣就寫檔。每一幀呼叫，但只有真的改了才會碰硬碟。
    ///
    /// `settled`：使用者是不是已經放開滑鼠。拖滑桿的過程中值一直在變，
    /// 等放開了再存一次就好，不用拖一格存一次。
    pub(super) fn save_settings_if_changed(&mut self, settled: bool) {
        let settings = self.settings();
        if !settled || settings == self.saved_settings {
            return;
        }
        // 不管成功或失敗都記成「存過了」：失敗時不要每一幀都重試、一直跳錯誤
        self.saved_settings = settings;
        match self.write(&settings, self.budget.as_ref()) {
            Ok(()) => self.file_error = None,
            Err(error) => self.file_error = Some(format!("設定儲存失敗：{error:#}")),
        }
    }

    /// 寫檔。沒有路徑（預覽、測試）就什麼都不做。
    fn write(&self, settings: &Settings, budget: Option<&Budget>) -> anyhow::Result<()> {
        match &self.file_path {
            Some(path) => data::freedom::save(
                path,
                &data::freedom::ToSave {
                    freedom: settings,
                    budget,
                },
            ),
            None => Ok(()),
        }
    }

    /// 打開預算設定蓋板。
    ///
    /// 給蓋板的是一份**複製品**（草稿）：使用者在蓋板裡怎麼改都只動草稿，
    /// 按「儲存並套用」才換掉正本，按「取消」直接丟掉草稿，正本完全沒被碰過。
    /// 這是少數真的需要 `.clone()` 的地方：要同時保有「改之前」和「改到一半」兩份。
    pub fn open_editor(&mut self) {
        self.editor = Some(self.budget.clone().unwrap_or_else(Budget::starter));
    }

    /// 離開設定頁：丟掉設定頁的草稿（下次進來重新從正本複製）。
    pub fn discard_settings_draft(&mut self) {
        self.settings_draft = None;
        self.file_error = None;
    }

    /// 按了儲存（蓋板或設定頁）：整理草稿、寫檔、換掉正本、切到 [預算]。
    ///
    /// 寫檔失敗時把草稿**還給呼叫端**（`Err(draft)`）：草稿的所有權交進來了，
    /// 失敗時不還回去就會跟著這個函式一起消失，使用者打的字全部不見。
    /// 蓋板拿回來放回 `editor`、設定頁放回 `settings_draft`，各自決定放哪。
    ///
    /// 先算好「存檔後會變成怎樣」、寫檔成功了才真的改 `self`：失敗時畫面維持原狀。
    pub(super) fn save_budget(&mut self, draft: Budget) -> Result<(), Budget> {
        let cleaned = draft.cleaned();
        let spending = if cleaned.monthly_spending().is_some() {
            SpendingSource::Budget
        } else if self.spending == SpendingSource::Budget {
            // 預算被清空了：不能再用 [預算]，回到預設
            SpendingSource::WithOneOff
        } else {
            self.spending
        };
        let settings = Settings {
            spending,
            ..self.settings()
        };
        if let Err(error) = self.write(&settings, Some(&cleaned)) {
            self.file_error = Some(format!("預算儲存失敗：{error:#}"));
            return Err(draft);
        }
        self.file_error = None;
        self.apply(settings);
        self.saved_settings = settings;
        self.budget = Some(cleaned);
        Ok(())
    }
}

/// 有沒有足夠的資料畫這張卡：至少要有一個完整月的消費紀錄，才有預設的每月花費。
pub(super) fn available(loaded: &Loaded) -> bool {
    loaded.derived.spending.avg_12.is_some()
}

/// 畫整張卡片。先畫三個輸入（這一幀可能被改），再用改過的值算進度，數字才會跟著手同步變。
pub(super) fn show(ui: &mut egui::Ui, loaded: &Loaded, state: &mut State, money: Money) {
    ui.section_header("財務自由進度", "依你的假設估算");
    ui.add_space(space::SM);

    input_row(ui, "預期年報酬", |ui| {
        scale_slider(ui, &mut state.return_percent, &RETURN_SCALE);
        scale_value(ui, state.return_percent, &RETURN_SCALE);
        ui.note(format!(
            "扣除通膨 {} 後約 {}",
            format::percent(INFLATION),
            format::percent(freedom::real_return(state.return_percent / 100.0))
        ));
    });
    input_row(ui, "要撐幾年", |ui| {
        scale_slider(ui, &mut state.years, &YEARS_SCALE);
        scale_value(ui, state.years, &YEARS_SCALE);
        // 報酬那一列已經畫完（可能剛被拖動），用最新的報酬算
        let safe_rate = freedom::max_withdrawal_rate(
            freedom::real_return(state.return_percent / 100.0),
            state.years,
        );
        ui.note(format!(
            "每年最多可提領資產的 {}",
            format::percent(safe_rate)
        ));
    });
    let spending_summary = &loaded.derived.spending;
    input_row(ui, "每月花費", |ui| {
        spending_input(ui, state, spending_summary, money);
    });
    // 三個輸入有改就存檔；拖滑桿、拖數字時等放開滑鼠再存
    let settled = !ui.input(|input| input.pointer.any_down());
    state.save_settings_if_changed(settled);
    if let Some(error) = &state.file_error {
        let warn = theme::palette(ui).warn;
        ui.note_colored(error.as_str(), warn);
    }
    // 蓋板畫在自己的圖層，放在哪裡呼叫都一樣；放在算進度之前，確保一定會畫到
    budget::show_editor(
        ui.ctx(),
        state,
        loaded.data.portfolio.summary.total_assets,
        money,
    );

    // 三個輸入都畫完了，用這一幀最新的值算
    let Some(monthly_spending) = state
        .spending
        .monthly(spending_summary, state.budget.as_ref())
    else {
        return;
    };
    let assumptions = Assumptions {
        monthly_spending,
        nominal_return: state.return_percent / 100.0,
        years: state.years,
    };
    let Some(progress) =
        freedom::freedom_progress(loaded.data.portfolio.summary.total_assets, assumptions)
    else {
        return;
    };

    ui.add_space(space::MD);
    // 百分比和年數不是金額：隱藏金額時照常顯示
    ui.label(
        egui::RichText::new(format::percent(progress.ratio))
            .size(text::KPI)
            .strong(),
    );
    progress_bar(ui, &progress);
    ui.add_space(space::SM);
    results(ui, &progress, money);
}

/// 一列輸入：左邊固定寬度、靠左的標籤，右邊是內容。
///
/// 太窄時以「整個元件」為單位換行：文字設成不折行（`Extend`），
/// 放不下的灰字會整段移到下一行，而不是從句子中間斷開。
fn input_row(ui: &mut egui::Ui, label: &str, add: impl FnOnce(&mut egui::Ui)) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = space::MD;
        ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
        ui.allocate_ui_with_layout(
            Vec2::new(LABEL_WIDTH, SLIDER_HEIGHT),
            egui::Layout::left_to_right(egui::Align::Center),
            |ui| {
                ui.set_min_size(Vec2::new(LABEL_WIDTH, SLIDER_HEIGHT));
                ui.label(label);
            },
        );
        add(ui);
    });
}

/// 滑桿右邊目前的值，例如 `4%`、`4.5%`、`40 年`。
fn scale_value(ui: &mut egui::Ui, value: f64, scale: &Scale) {
    // `{value}` 印 f64：4.0 印成 `4`、4.5 印成 `4.5`，剛好是想要的樣子
    ui.label(
        egui::RichText::new(format!("{value}{}", scale.unit))
            .size(text::SECTION)
            .strong(),
    );
}

/// 每月花費：輸入框＋[當前]／[含一次性]。
///
/// 只有顯示真實金額時才能編輯；隱藏金額（`***`）或展示模式（×0.1）時只顯示、按鈕停用——
/// 不然輸入框裡的數字和實際用來計算的數字會不一樣。
fn spending_input(
    ui: &mut egui::Ui,
    state: &mut State,
    summary: &amo_core::cashflow::SpendingSummary,
    money: Money,
) {
    let Some(current) = state.spending.monthly(summary, state.budget.as_ref()) else {
        return;
    };
    let editable = money.is_exact();

    if editable {
        let mut value = current;
        let response = ui.add(
            egui::DragValue::new(&mut value)
                .range(MIN_MONTHLY_SPENDING..=MAX_MONTHLY_SPENDING)
                .speed(100.0)
                // money 是 Copy，move 進閉包的是一份複製品
                .custom_formatter(move |v, _| money.amount(v))
                .custom_parser(parse_amount),
        );
        // 只有使用者真的改了才變成 Custom；不然資料或預算更新時，其他來源要能跟著變
        if response.changed() {
            state.spending = SpendingSource::Custom(value);
        }
    } else {
        ui.label(egui::RichText::new(money.amount(current)).strong());
    }
    ui.label("元");

    ui.add_enabled_ui(editable, |ui| {
        ui.selectable_value(&mut state.spending, SpendingSource::LivingOnly, "當前")
            .on_hover_text("收支頁的「近 12 月平均」：只算生活支出");
        ui.selectable_value(&mut state.spending, SpendingSource::WithOneOff, "含一次性")
            .on_hover_text("近 12 月平均生活支出＋一次性支出攤到每月");
        let has_budget = state
            .budget
            .as_ref()
            .and_then(Budget::monthly_spending)
            .is_some();
        ui.add_enabled_ui(has_budget, |ui| {
            ui.selectable_value(&mut state.spending, SpendingSource::Budget, "預算")
                .on_hover_text("「設定」裡列的每月花費＋年度大額開銷 ÷ 12")
                .on_disabled_hover_text("還沒有預算：按「設定」填寫");
        });
        if ui
            .button("設定")
            .on_hover_text("列出每月固定花費和年度大額開銷")
            .clicked()
        {
            state.open_editor();
        }
    });
}

/// 輸入框的文字 → 數字。允許千分位逗號：`66,609` → 66609。看不懂就回傳 `None`（egui 會忽略這次輸入）。
pub(super) fn parse_amount(input: &str) -> Option<f64> {
    input.trim().replace(',', "").parse().ok()
}

/// 進度條下面的幾行結果。
fn results(ui: &mut egui::Ui, progress: &FreedomProgress, money: Money) {
    let goal = format!(
        "目標 {}（撐 {} 年所需）",
        money.amount(progress.target),
        progress.assumptions.years
    );
    if progress.shortfall() > 0.0 {
        ui.note(format!(
            "{goal}　差距 {}",
            money.amount(progress.shortfall())
        ));
    } else {
        ui.note(format!("{goal}　已達目標"));
    }

    // 實際提領率超過安全上限：照目前的花費撐不到設定的年數，用警示色
    let rates = format!(
        "實際提領率 {}（每年花費 ÷ 目前資產），安全上限 {}",
        format::percent(progress.actual_rate),
        format::percent(progress.safe_rate)
    );
    if progress.is_sustainable() {
        ui.note(rates);
    } else {
        let warn = theme::palette(ui).warn;
        ui.note_colored(rates, warn);
    }

    ui.note(format!(
        "照目前的資產和花費，{}",
        duration_text(progress.duration)
    ));
    ui.note("以固定報酬估算，未計入市場漲跌");
}

/// `Duration` 一定要兩種都處理：少寫一個分支，`match` 就編譯不過。
fn duration_text(duration: Duration) -> String {
    match duration {
        Duration::Forever => "本金不會減少，領不完".to_owned(),
        Duration::Years(years) => format!("約 {years:.1} 年領完"),
    }
}

// ── 刻度滑桿 ───────────────────────────────────────────────

/// 軌道的左右端（x 座標）。兩端各內縮一個圓點半徑。
fn track_ends(rect: Rect) -> (f32, f32) {
    (rect.left() + HANDLE_RADIUS, rect.right() - HANDLE_RADIUS)
}

/// 所有刻度，例如 2.0, 2.5, …, 8.0。
fn ticks(scale: &Scale) -> impl Iterator<Item = f64> {
    let (min, max, step) = (*scale.range.start(), *scale.range.end(), scale.step);
    let count = ((max - min) / step).round() as usize;
    // 用「第幾格 × 間距」算，不用一直 += step 累加，避免浮點誤差越積越多
    (0..=count).map(move |i| min + i as f64 * step)
}

/// 數值 → 軌道上的 x 座標。
fn value_to_x(value: f64, scale: &Scale, (left, right): (f32, f32)) -> f32 {
    let (min, max) = (*scale.range.start(), *scale.range.end());
    let t = ((value - min) / (max - min)).clamp(0.0, 1.0) as f32;
    left + (right - left) * t
}

/// 滑鼠的 x 座標 → 最近的刻度。拖出軌道外就停在兩端。
fn x_to_value(x: f32, scale: &Scale, (left, right): (f32, f32)) -> f64 {
    let (min, max) = (*scale.range.start(), *scale.range.end());
    let t = f64::from(((x - left) / (right - left)).clamp(0.0, 1.0));
    let steps = (t * (max - min) / scale.step).round();
    min + steps * scale.step
}

/// 自己畫的刻度滑桿：點或拖都可以，停在最近的刻度。
fn scale_slider(ui: &mut egui::Ui, value: &mut f64, scale: &Scale) -> egui::Response {
    let (rect, mut response) = ui.allocate_exact_size(
        Vec2::new(SLIDER_WIDTH, SLIDER_HEIGHT),
        Sense::click_and_drag(),
    );
    let ends = track_ends(rect);

    // 按著或拖著時，滑鼠在哪就跳到最近的刻度
    if let Some(pointer) = response.interact_pointer_pos() {
        let snapped = x_to_value(pointer.x, scale, ends);
        // 兩邊都是同一套「min + 格數 × 間距」算出來的，比相等是安全的
        if snapped != *value {
            *value = snapped;
            response.mark_changed();
        }
    }

    let p = theme::palette(ui);
    let painter = ui.painter();
    let y = rect.top() + TRACK_Y;
    let handle_x = value_to_x(*value, scale, ends);

    // 軌道：灰色整條，左邊到圓點的那段填色（像音量條）
    painter.line_segment(
        [pos2(ends.0, y), pos2(ends.1, y)],
        Stroke::new(4.0, p.track),
    );
    painter.line_segment(
        [pos2(ends.0, y), pos2(handle_x, y)],
        Stroke::new(4.0, theme::TREND),
    );

    for tick in ticks(scale) {
        let x = value_to_x(tick, scale, ends);
        let color = if tick <= *value {
            theme::TREND
        } else {
            p.muted
        };
        // 刻度很密（撐幾年有 31 格）時點畫小一點
        painter.circle_filled(pos2(x, y), 2.0, color);
        if (tick / scale.label_every).fract() == 0.0 {
            painter.text(
                pos2(x, rect.bottom()),
                Align2::CENTER_BOTTOM,
                format!("{tick}"),
                FontId::proportional(text::SMALL - 1.0),
                p.muted,
            );
        }
    }

    // 圓點：卡片底色描邊，壓在刻度上面也看得清楚
    painter.circle(
        pos2(handle_x, y),
        HANDLE_RADIUS,
        theme::TREND,
        Stroke::new(2.0, p.card),
    );

    response
        .on_hover_cursor(CursorIcon::PointingHand)
        .on_hover_text(format!("拖動或點選，每格 {}{}", scale.step, scale.unit))
}

// ── 進度條 ─────────────────────────────────────────────────

/// 用 Painter 畫：灰色底條＋藍色填到目前進度。進度不是漲跌，不用紅綠。
fn progress_bar(ui: &mut egui::Ui, progress: &FreedomProgress) {
    let size = Vec2::new(ui.available_width(), BAR_HEIGHT);
    let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
    let p = theme::palette(ui);
    let painter = ui.painter();
    let round = rect.height() / 2.0;
    painter.rect_filled(rect, round, p.track);
    painter.rect_filled(filled(rect, progress.ratio), round, theme::TREND);
    response.on_hover_text(format!(
        "安全上限 {} ÷ 實際提領率 {}",
        format::percent(progress.safe_rate),
        format::percent(progress.actual_rate)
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

    fn bar() -> Rect {
        Rect::from_min_size(pos2(10.0, 20.0), Vec2::new(200.0, BAR_HEIGHT))
    }

    /// 軌道從 x=100 到 x=340，寬 240：報酬（2%～10%）每 0.5% 是 15px，撐幾年每 2 年是 8px
    const ENDS: (f32, f32) = (100.0, 340.0);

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

    #[test]
    fn tick_counts() {
        let ret: Vec<f64> = ticks(&RETURN_SCALE).collect();
        assert_eq!(ret.len(), 17);
        assert_eq!(ret.first(), Some(&2.0));
        assert_eq!(ret.last(), Some(&10.0));
        let years: Vec<f64> = ticks(&YEARS_SCALE).collect();
        assert_eq!(years.len(), 31);
        assert_eq!(years.get(15), Some(&40.0));
        assert_eq!(years.last(), Some(&70.0));
    }

    #[test]
    fn value_and_x_round_trip_on_every_tick() {
        for scale in [&RETURN_SCALE, &YEARS_SCALE] {
            for tick in ticks(scale) {
                assert_eq!(x_to_value(value_to_x(tick, scale, ENDS), scale, ENDS), tick);
            }
        }
        assert_eq!(value_to_x(6.0, &RETURN_SCALE, ENDS), 220.0);
    }

    #[test]
    fn pointer_snaps_to_nearest_tick() {
        // 報酬：240px 分 16 格，每格 15px；6% 在 x=220、6.5% 在 x=235
        assert_eq!(x_to_value(227.0, &RETURN_SCALE, ENDS), 6.0);
        assert_eq!(x_to_value(228.0, &RETURN_SCALE, ENDS), 6.5);
        // 撐幾年：240px 分 30 格，每格 8px；x=100+15×8=220 是 40 年
        assert_eq!(x_to_value(223.0, &YEARS_SCALE, ENDS), 40.0);
        assert_eq!(x_to_value(225.0, &YEARS_SCALE, ENDS), 42.0);
    }

    #[test]
    fn pointer_outside_the_track_stops_at_the_ends() {
        assert_eq!(x_to_value(0.0, &RETURN_SCALE, ENDS), 2.0);
        assert_eq!(x_to_value(999.0, &RETURN_SCALE, ENDS), 10.0);
        assert_eq!(x_to_value(999.0, &YEARS_SCALE, ENDS), 70.0);
    }

    #[test]
    fn parses_amounts_with_commas() {
        assert_eq!(parse_amount("66,609"), Some(66_609.0));
        assert_eq!(parse_amount(" 50000 "), Some(50_000.0));
        assert_eq!(parse_amount("五萬"), None);
    }

    #[test]
    fn duration_text_handles_both_cases() {
        assert_eq!(duration_text(Duration::Forever), "本金不會減少，領不完");
        assert_eq!(duration_text(Duration::Years(17.51)), "約 17.5 年領完");
    }

    #[test]
    fn default_state() {
        let s = State::default();
        assert_eq!(s.return_percent, 6.0);
        assert_eq!(s.years, 40.0);
        assert_eq!(s.spending, SpendingSource::WithOneOff);
        assert_eq!(s.budget, None);
        assert_eq!(s.editor, None);
    }

    // State::default() 的 file_path 是 None：下面這些測試都不會寫檔

    fn filled_budget() -> Budget {
        Budget {
            monthly: vec![amo_core::budget::BudgetItem::new("房租", 25_000.0)],
            yearly: Vec::new(),
        }
    }

    #[test]
    fn first_open_starts_from_the_starter_budget() {
        let mut s = State::default();
        s.open_editor();
        assert_eq!(s.editor, Some(Budget::starter()));
    }

    #[test]
    fn reopening_edits_a_copy_of_the_saved_budget() {
        let mut s = State::default();
        s.save_budget(filled_budget()).expect("沒有路徑，不會寫檔");
        s.open_editor();
        if let Some(draft) = &mut s.editor {
            draft.monthly.clear();
        }
        // 草稿改了，正本不受影響
        assert_eq!(s.budget, Some(filled_budget()));
    }

    #[test]
    fn saving_a_filled_budget_switches_to_it() {
        let mut s = State::default();
        s.save_budget(filled_budget()).expect("沒有路徑，不會寫檔");
        assert_eq!(s.spending, SpendingSource::Budget);
        assert_eq!(s.budget, Some(filled_budget()));
    }

    #[test]
    fn saving_an_empty_budget_falls_back() {
        let mut s = State::default();
        s.save_budget(filled_budget()).expect("沒有路徑，不會寫檔");
        s.save_budget(Budget::starter())
            .expect("沒有路徑，不會寫檔");
        assert_eq!(s.spending, SpendingSource::WithOneOff);
    }

    #[test]
    fn saving_an_empty_budget_keeps_another_choice() {
        let mut s = State {
            spending: SpendingSource::LivingOnly,
            ..State::default()
        };
        s.save_budget(Budget::starter())
            .expect("沒有路徑，不會寫檔");
        assert_eq!(s.spending, SpendingSource::LivingOnly);
    }

    fn saved(freedom: Settings, budget: Option<Budget>, legacy: bool) -> data::freedom::Saved {
        data::freedom::Saved {
            freedom,
            budget,
            legacy,
        }
    }

    #[test]
    fn restore_brings_back_the_saved_settings() {
        let settings = Settings {
            return_percent: 5.0,
            years: 30.0,
            spending: SpendingSource::Custom(48_000.0),
        };
        let mut s = State::default();
        s.restore(saved(settings, None, false));
        assert_eq!(s.settings(), settings);
        // 剛讀進來的就是檔案裡的內容，不需要再存一次
        assert_eq!(s.saved_settings, settings);
    }

    #[test]
    fn restore_drops_a_budget_source_without_a_budget() {
        let settings = Settings {
            spending: SpendingSource::Budget,
            ..Settings::default()
        };
        let mut s = State::default();
        s.restore(saved(settings, Some(Budget::starter()), false));
        assert_eq!(s.spending, SpendingSource::WithOneOff);
    }

    #[test]
    fn restore_from_the_old_budget_file_uses_the_budget() {
        let mut s = State::default();
        s.restore(saved(Settings::default(), Some(filled_budget()), true));
        assert_eq!(s.spending, SpendingSource::Budget);
        // 和「上次存的」不同：下一次就會寫成新的 freedom.toml
        assert_ne!(s.settings(), s.saved_settings);
    }

    #[test]
    fn settings_are_saved_once_changed_and_released() {
        let dir = std::env::temp_dir().join(format!("amo-card-save-{}", std::process::id()));
        let path = dir.join(data::freedom::FILE);
        let mut s = State {
            file_path: Some(path.clone()),
            ..State::default()
        };

        // 沒改：不寫檔
        s.save_settings_if_changed(true);
        assert!(!path.exists());
        // 拖著滑桿還沒放開：不寫檔
        s.years = 50.0;
        s.save_settings_if_changed(false);
        assert!(!path.exists());
        // 放開了：寫檔
        s.save_settings_if_changed(true);
        let loaded = data::freedom::load(&path).expect("應能讀取");
        std::fs::remove_dir_all(&dir).expect("清掉測試目錄");

        let saved = loaded.expect("寫過了");
        assert_eq!(saved.freedom.years, 50.0);
        assert_eq!(saved.budget, None);
        assert_eq!(s.file_error, None);
    }
}
