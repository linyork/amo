//! 收支頁（PLAN §4 收支）：生活開銷摘要、每月長條圖、準備金、支出分類，由上而下四張卡片。
//!
//! | 子模組 | 負責 |
//! |---|---|
//! | [`monthly`] | 每月堆疊長條圖 |
//! | [`categories`] | 支出分類：圓環圖＋表格，可下鑽 |
//!
//! 摘要和準備金比較短，直接寫在這個檔案。

mod categories;
mod monthly;

use eframe::egui;

use crate::data::Loaded;
use crate::pages::reserve;
use crate::ui::format::{self, Privacy};
use crate::ui::layout::Breakpoint;
use crate::ui::theme::space;
use crate::ui::widgets::{Kpi, UiExt, kpi_row};

/// 收支頁自己的 UI 狀態（切換分頁再回來時要保留）。
#[derive(Debug, Default)]
pub struct State {
    /// 支出分類的下鑽狀態與子分類快取
    pub categories: categories::State,
}

/// 收支頁同時用到兩種金額，所以收的是 `Privacy`，不是單一個 `Money`：
/// - 生活支出、準備金：`privacy.real()`，展示模式也維持真實金額
/// - 現金合計、可動用現金：`privacy.investment()`，展示模式時 ×0.1
pub fn show(
    ui: &mut egui::Ui,
    loaded: &Loaded,
    state: &mut State,
    reserve_months: &mut u32,
    privacy: Privacy,
    bp: Breakpoint,
) {
    summary_cards(ui, loaded, privacy);
    ui.add_space(space::MD);
    ui.card(|ui| monthly::show(ui, loaded, privacy.real()));
    ui.add_space(space::MD);
    ui.card(|ui| reserve_section(ui, loaded, reserve_months, privacy));
    ui.add_space(space::MD);
    ui.card(|ui| categories::show(ui, loaded, &mut state.categories, privacy.real(), bp));
}

// ── 生活開銷摘要 ───────────────────────────────────────────

fn summary_cards(ui: &mut egui::Ui, loaded: &Loaded, privacy: Privacy) {
    let (real, cash) = (privacy.real(), privacy.investment());
    let d = &loaded.derived;
    let s = &d.spending;
    let dash = || "—".to_owned();

    kpi_row(
        ui,
        "cashflow_kpis",
        vec![
            Kpi::new(
                "近 12 月平均",
                s.avg_12.map_or_else(dash, |v| real.amount(v)),
                |ui| {
                    ui.note(format!("一次性支出合計 {}", real.amount(s.one_off_12)));
                },
            ),
            Kpi::new(
                "近 3 月平均",
                s.avg_3.map_or_else(dash, |v| real.amount(v)),
                |ui| {
                    if let Some(change) = s.change_3_vs_12 {
                        let text = format!("比近 12 月 {}", format::signed_percent(change));
                        if s.is_spending_up() {
                            // 支出變多不是「漲」，用警示色不用紅
                            ui.note_colored(text, ui.visuals().warn_fg_color);
                        } else {
                            ui.note(text);
                        }
                    }
                },
            ),
            Kpi::new("本月到目前", real.amount(s.month_to_date), |ui| {
                if let Some(date) = d.latest_expense {
                    ui.note(format!("資料截至 {date}"));
                }
            }),
            Kpi::new(
                "現金可撐",
                d.runway.map_or_else(dash, format::months),
                |ui| {
                    ui.note(format!(
                        "現金 {}",
                        // 現金是投資相關的金額，展示模式時跟著縮小
                        cash.amount(loaded.data.portfolio.summary.cash_total)
                    ));
                },
            ),
        ],
    );

    let skipped = loaded.data.skipped_foreign_expenses;
    if skipped > 0 {
        ui.note(format!("（略過 {skipped} 筆非台幣支出）"));
    }
}

// ── 準備金 ─────────────────────────────────────────────────

fn reserve_section(ui: &mut egui::Ui, loaded: &Loaded, reserve_months: &mut u32, privacy: Privacy) {
    ui.section_header("準備金", "保留幾個月的生活支出不拿去投資");
    reserve::picker(ui, reserve_months);
    ui.add_space(space::SM);
    let r = loaded.reserve(*reserve_months);
    let warn = ui.visuals().warn_fg_color;
    let (real, cash) = (privacy.real(), privacy.investment());

    egui::Grid::new("reserve")
        .num_columns(2)
        .spacing([space::LG, space::SM])
        .show(ui, |ui| {
            ui.note("準備金");
            ui.label(format!(
                "{}（{} 個月 × 近 12 月平均）",
                real.amount(r.amount),
                r.months
            ));
            ui.end_row();

            ui.note("可動用現金");
            // 展示模式（你選的 B）：可動用現金 = (現金 − 準備金) × 0.1，整個結果一起縮小。
            // 這時「縮小後的現金 − 真實的準備金」不等於畫面上的可動用現金，所以不列算式的數字
            let text = if privacy.demo {
                format!("{}（(現金 − 準備金) × 0.1）", cash.amount(r.available_cash))
            } else {
                format!(
                    "{}（現金 {} − 準備金）",
                    cash.amount(r.available_cash),
                    cash.amount(loaded.data.portfolio.summary.cash_total)
                )
            };
            if r.available_cash < 0.0 {
                ui.colored_label(warn, format!("{text}　現金不足以支應準備金"));
            } else {
                ui.label(text);
            }
            ui.end_row();
        });
    if loaded.derived.spending.avg_12.is_none() {
        ui.note("近 12 月平均算不出來，準備金視為 0");
    }
}
