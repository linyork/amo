//! 花費設定：每月固定花費、年度大額開銷，以及即時算出的目標與達成率。
//!
//! 同一套版面出現在兩個地方，共用 [`goal_card`] 和 [`list_cards`]：
//! - **蓋板**（[`show_editor`]）：總覽頁財務自由進度卡片的「設定」按鈕打開。草稿是 `State::editor`。
//!   按「取消」、點蓋板外面或按 Esc 都是丟掉草稿。
//! - **設定頁**（[`settings_section`]）：「Google 試算表連線」下面。草稿是 `State::settings_draft`，
//!   離開設定頁時丟掉。
//!
//! 兩邊都是改草稿，按儲存才寫檔、換掉正本（`State::save_budget`）。

use amo_core::budget::{Budget, BudgetItem, MAX_ITEMS};
use amo_core::freedom::{self, Assumptions};
use eframe::egui::{self, Id, Modal};

use super::freedom::{State, parse_amount};
use crate::ui::format::{self, Money};
use crate::ui::theme::{self, space, text};
use crate::ui::widgets::UiExt;

/// 金額輸入框的上限（只是防呆）
const MAX_AMOUNT: f64 = 100_000_000.0;
/// 蓋板寬度
const WIDTH: f32 = 480.0;
/// 項目清單最高多高，超過就捲動（每月、年度各 10 項時整個蓋板不會比視窗高）
const LIST_MAX_HEIGHT: f32 = 460.0;

/// 這一幀使用者在蓋板上做了什麼。
enum Action {
    /// 還在編輯
    Keep,
    /// 取消：丟掉草稿
    Cancel,
    /// 儲存並套用
    Save,
}

/// 蓋板開著（`state.editor` 是 `Some`）就畫出來。
pub(super) fn show_editor(ctx: &egui::Context, state: &mut State, assets: f64, money: Money) {
    // 先把草稿「拿出來」：`take()` 把 `state.editor` 換成 None，草稿的所有權交給這個函式。
    // 這樣畫蓋板時只借用草稿，`state` 的其他欄位（報酬、年數、錯誤訊息）還能自由讀，
    // 也不會有「一邊借著 state.editor、一邊又要改 state」的衝突。
    let Some(mut draft) = state.editor.take() else {
        return;
    };
    let assumptions = |monthly_spending| Assumptions {
        monthly_spending,
        nominal_return: state.return_percent / 100.0,
        years: state.years,
    };
    let error = state.file_error.as_deref();

    // 蓋板外框：底色和頁面背景一樣，裡面的三個區塊再用卡片框起來，看起來就像一頁小頁面。
    // 這裡還沒有 `ui`，所以從 ctx 的樣式判斷亮色或暗色
    let style = ctx.global_style();
    let p = if style.visuals.dark_mode {
        &theme::DARK
    } else {
        &theme::LIGHT
    };
    let frame = egui::Frame::popup(&style)
        .fill(p.bg)
        .inner_margin(space::LG);
    let response = Modal::new(Id::unique("budget_editor"))
        .frame(frame)
        .show(ctx, |ui| {
            ui.set_width(WIDTH);
            ui.label(
                egui::RichText::new("花費設定")
                    .size(text::SECTION + 2.0)
                    .strong(),
            );
            ui.add_space(space::SM);

            goal_card(ui, &draft, Some(assets), assumptions, money);
            ui.add_space(space::MD);
            // 蓋板高度有限：清單放在捲動區裡
            egui::ScrollArea::vertical()
                .max_height(LIST_MAX_HEIGHT)
                .show(ui, |ui| list_cards(ui, &mut draft, money));

            if let Some(error) = error {
                ui.add_space(space::SM);
                ui.colored_label(theme::palette(ui).warn, error);
            }
            ui.add_space(space::MD);
            buttons(ui)
        });

    // 點蓋板外面、按 Esc 也算取消
    let action = match response.inner {
        Action::Keep if response.should_close() => Action::Cancel,
        action => action,
    };
    match action {
        // 還在改：草稿放回去，下一幀繼續畫
        Action::Keep => state.editor = Some(draft),
        // 草稿直接丟掉（離開這個函式時自動釋放），正本沒被碰過
        Action::Cancel => state.file_error = None,
        Action::Save => {
            // 存檔失敗：草稿交還回來，放回去讓蓋板繼續開著
            if let Err(draft) = state.save_budget(draft) {
                state.editor = Some(draft);
            }
        }
    }
}

/// 設定頁的「花費設定」：和蓋板同一套版面，直接放在頁面上（頁面本身會捲動）。
///
/// `assets`：還沒有任何資料（第一次啟動）時是 `None`，算不出目標與達成率。
pub(super) fn settings_section(
    ui: &mut egui::Ui,
    state: &mut State,
    assets: Option<f64>,
    money: Money,
) {
    ui.section_header("花費設定", "財務自由進度用的每月花費預算");
    if let Some(path) = &state.file_path {
        ui.note(format!("存在：{}", path.display()));
    }
    ui.add_space(space::SM);

    // 第一次畫（剛進設定頁、或剛儲存／還原）時，從正本複製一份草稿
    let saved = state.budget.as_ref();
    let draft = state
        .settings_draft
        .get_or_insert_with(|| saved.cloned().unwrap_or_else(Budget::starter));
    let assumptions = |monthly_spending| Assumptions {
        monthly_spending,
        nominal_return: state.return_percent / 100.0,
        years: state.years,
    };

    // 隱藏金額或展示模式時，輸入框顯示的不是真實金額，不能拿來編輯
    let editable = money.is_exact();
    if !editable {
        ui.note("「隱藏金額」或「展示模式」開著時不能編輯");
    }
    ui.add_enabled_ui(editable, |ui| {
        goal_card(ui, draft, assets, assumptions, money);
        ui.add_space(space::MD);
        list_cards(ui, draft, money);
    });

    ui.add_space(space::MD);
    // 和正本比，就知道有沒有改過（BudgetItem、Budget 都 derive 了 PartialEq）
    let changed = match saved {
        Some(saved) => draft != saved,
        // 還沒存過：和起始內容比
        None => *draft != Budget::starter(),
    };
    let mut save = false;
    let mut revert = false;
    ui.add_enabled_ui(editable, |ui| {
        ui.horizontal(|ui| {
            save = ui.primary_button("儲存花費設定").clicked();
            revert = ui
                .add_enabled(changed, egui::Button::new("還原"))
                .on_hover_text("丟掉這次的修改，回到上次儲存的內容")
                .clicked();
            if changed {
                ui.note_colored("有尚未儲存的修改", theme::palette(ui).warn);
            }
        });
    });
    if let Some(error) = &state.file_error {
        ui.colored_label(theme::palette(ui).warn, error);
    }

    if revert {
        state.settings_draft = None;
        state.file_error = None;
    } else if save && let Some(draft) = state.settings_draft.take() {
        // 成功：草稿清掉，下一幀從新的正本重新複製；失敗：草稿放回去
        if let Err(draft) = state.save_budget(draft) {
            state.settings_draft = Some(draft);
        }
    }
}

/// 第一區：預估年總開銷、目標金額、目前達成率。全部用草稿即時算，邊改邊變。
/// 資料（總資產）還沒讀到時，目標與達成率顯示「—」。
fn goal_card(
    ui: &mut egui::Ui,
    draft: &Budget,
    assets: Option<f64>,
    assumptions: impl Fn(f64) -> Assumptions,
    money: Money,
) {
    ui.card(|ui| goal_rows(ui, draft, assets, assumptions, money));
}

fn goal_rows(
    ui: &mut egui::Ui,
    draft: &Budget,
    assets: Option<f64>,
    assumptions: impl Fn(f64) -> Assumptions,
    money: Money,
) {
    ui.section_header("目標與進度", "用下面填的金額即時計算");
    let progress = assets
        .zip(draft.monthly_spending())
        .and_then(|(assets, monthly)| freedom::freedom_progress(assets, assumptions(monthly)));
    egui::Grid::new("budget_goal")
        .num_columns(2)
        .spacing([space::LG, space::XS])
        .show(ui, |ui| {
            ui.label("預估年總開銷");
            ui.label(format!("{} 元", money.amount(draft.yearly_total())));
            ui.end_row();
            ui.label("目標金額");
            ui.label(match &progress {
                Some(p) => format!("{} 元", money.amount(p.target)),
                None => "—".to_owned(),
            });
            ui.end_row();
            ui.label("目前達成率");
            ui.label(match &progress {
                Some(p) => format::percent(p.ratio),
                None => "—".to_owned(),
            });
            ui.end_row();
        });
    if progress.is_none() {
        let hint = if assets.is_none() {
            "還沒有資料，算不出目標與達成率"
        } else {
            "填入金額後就會算出目標與達成率"
        };
        ui.add_space(space::XS);
        ui.label(
            egui::RichText::new(hint)
                .size(text::SMALL)
                .color(theme::palette(ui).muted),
        );
    }
}

/// 第二、三區：每月固定花費、年度大額開銷兩張卡片。
fn list_cards(ui: &mut egui::Ui, draft: &mut Budget, money: Money) {
    ui.card(|ui| {
        list_header(ui, "每月固定花費");
        item_rows(ui, "monthly", &mut draft.monthly, money);
        ui.separator();
        subtotal(ui, "每月小計", draft.monthly_subtotal(), money);
    });
    ui.add_space(space::MD);
    ui.card(|ui| {
        list_header(ui, "年度大額開銷");
        item_rows(ui, "yearly", &mut draft.yearly, money);
        ui.separator();
        subtotal(ui, "年度小計", draft.yearly_subtotal(), money);
    });
}

/// 項目清單的標題列：和頁面上其他卡片一樣的標題樣式，後面接「最多幾項、怎樣不計入」。
fn list_header(ui: &mut egui::Ui, title: &str) {
    ui.section_header(
        title,
        &format!("最多 {MAX_ITEMS} 項；名稱空白或金額 0 的不計入"),
    );
    ui.add_space(space::XS);
}

/// 一組項目（每月或年度）：每列是名稱＋金額＋刪除，最後是「新增項目」。
///
/// `id_salt` 讓每月、年度兩組輸入框的 id 不重複（egui 靠 id 記住「游標在哪個輸入框」）。
fn item_rows(ui: &mut egui::Ui, id_salt: &str, items: &mut Vec<BudgetItem>, money: Money) {
    // 迴圈裡只「記下」要刪第幾列：迴圈期間 items 正被 iter_mut 借著，不能同時 remove
    let mut remove = None;
    for (i, item) in items.iter_mut().enumerate() {
        ui.push_id((id_salt, i), |ui| {
            ui.horizontal(|ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut item.name)
                        .hint_text("項目名稱")
                        .desired_width(160.0),
                );
                ui.add(
                    egui::DragValue::new(&mut item.amount)
                        .range(0.0..=MAX_AMOUNT)
                        .speed(100.0)
                        .custom_formatter(move |v, _| money.amount(v))
                        .custom_parser(parse_amount),
                );
                ui.label("元");
                if ui.small_button("刪除").clicked() {
                    remove = Some(i);
                }
            });
        });
    }
    // 迴圈結束，iter_mut 的借用已經放掉，現在可以改 items 了
    if let Some(i) = remove {
        items.remove(i);
    }
    let can_add = items.len() < MAX_ITEMS;
    if ui
        .add_enabled(can_add, egui::Button::new("＋ 新增項目"))
        .on_disabled_hover_text(format!("最多 {MAX_ITEMS} 項"))
        .clicked()
    {
        items.push(BudgetItem::default());
    }
}

fn subtotal(ui: &mut egui::Ui, label: &str, amount: f64, money: Money) {
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new(label).strong());
        ui.label(egui::RichText::new(format!("{} 元", money.amount(amount))).strong());
    });
}

/// 右下角的「取消」「儲存並套用」。
fn buttons(ui: &mut egui::Ui) -> Action {
    let mut action = Action::Keep;
    // right_to_left：先放的在最右邊，所以「儲存並套用」先放
    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        if ui.button("儲存並套用").clicked() {
            action = Action::Save;
        }
        if ui.button("取消").clicked() {
            action = Action::Cancel;
        }
    });
    action
}
