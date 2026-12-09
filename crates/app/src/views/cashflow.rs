//! 收支頁（PLAN §4）：生活開銷摘要、每月堆疊長條圖、準備金、支出分類。

use amo_core::cashflow::{MonthTotals, recent_months};
use amo_core::month::YearMonth;
use chrono::NaiveDate;
use eframe::egui::{self, Color32, Stroke};
use egui_plot::{Bar, BarChart, HLine, LineStyle, Plot};

use crate::derived::Loaded;
use crate::format::{self, Money, Privacy};
use crate::layout::Breakpoint;
use crate::theme::{self, space};
use crate::views::widgets::{Kpi, UiExt, kpi_row};
use crate::views::{categories, reserve};

/// 長條圖顯示最近幾個月
const CHART_MONTHS: usize = 24;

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
    ui.card(|ui| monthly_chart(ui, loaded, privacy.real()));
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

// ── 每月堆疊長條圖 ─────────────────────────────────────────

/// 長條圖的一根：一個月。
#[derive(Debug, Clone, Copy, PartialEq)]
struct MonthBar {
    month: YearMonth,
    living: f64,
    one_off: f64,
    /// 本月（還沒過完），畫淡一點
    partial: bool,
}

/// 最近 24 個月，標出哪個月是本月。
fn month_bars(months: &[MonthTotals], today: NaiveDate) -> Vec<MonthBar> {
    let current = YearMonth::from_date(today);
    recent_months(months, CHART_MONTHS)
        .iter()
        .map(|m| MonthBar {
            month: m.month,
            living: m.living,
            one_off: m.one_off,
            partial: m.month == current,
        })
        .collect()
}

/// X 軸刻度：第 i 根長條的月份。軸上不是整數的位置（刻度線之間）不顯示文字。
fn month_tick(x: f64, months: &[YearMonth]) -> String {
    let index = x.round();
    if (x - index).abs() > 1e-6 || index < 0.0 {
        return String::new();
    }
    // `as usize`：上面已經確認是非負整數，轉型不會出意外
    months
        .get(index as usize)
        .map(ToString::to_string)
        .unwrap_or_default()
}

/// 每一根長條自己設定顏色（實心）。本月的用半透明。
fn bar(x: usize, value: f64, color: Color32, partial: bool, name: String) -> Bar {
    let color = if partial {
        color.gamma_multiply(0.35)
    } else {
        color
    };
    // `x as f64`：usize → f64 在 64 位元上可能失真（超過 2^53），所以沒有 From；24 根長條沒有這個問題
    Bar::new(x as f64, value)
        .fill(color)
        .stroke(Stroke::new(1.0, color))
        .name(name)
}

/// 滑鼠移到長條上的提示：Bar 的 name 已經寫好「2026-11 生活支出」，這裡只補金額。
///
/// `element_formatter` 要的是 `Box<dyn Fn(&Bar, &BarChart) -> String>`，沒標生命週期 = `'static`。
/// P6a 時這裡是一般函式 `bar_label`；現在要帶著 `money`，就得是閉包，而且要 `move`：
/// `money` 是 `Copy`，move 進去的是一份複製品，閉包不借用任何區域變數，所以符合 `'static`。
type BarFormatter = Box<dyn Fn(&Bar, &BarChart) -> String>;

fn bar_label(money: Money) -> BarFormatter {
    Box::new(move |bar, _| format!("{}\n{}", bar.name, money.amount(bar.value)))
}

fn monthly_chart(ui: &mut egui::Ui, loaded: &Loaded, money: Money) {
    let d = &loaded.derived;
    ui.horizontal(|ui| {
        ui.section_header("每月支出", "最近 24 個月");
        // 圖例接在標題後面，不蓋在長條上
        ui.add_space(space::LG);
        ui.legend_item(theme::LIVING, "生活支出");
        ui.add_space(space::SM);
        ui.legend_item(theme::ONE_OFF, "一次性支出");
        ui.add_space(space::SM);
        ui.note("虛線：近 12 月平均");
    });
    let bars = month_bars(&d.months, d.today);
    let months: Vec<YearMonth> = bars.iter().map(|b| b.month).collect();

    let living = BarChart::new(
        "生活支出",
        bars.iter()
            .enumerate()
            .map(|(i, b)| {
                bar(
                    i,
                    b.living,
                    theme::LIVING,
                    b.partial,
                    format!("{} 生活支出", b.month),
                )
            })
            .collect(),
    )
    .color(theme::LIVING)
    .width(0.7)
    .element_formatter(bar_label(money));

    let one_off = BarChart::new(
        "一次性支出",
        bars.iter()
            .enumerate()
            .map(|(i, b)| {
                bar(
                    i,
                    b.one_off,
                    theme::ONE_OFF,
                    b.partial,
                    format!("{} 一次性支出", b.month),
                )
            })
            .collect(),
    )
    .color(theme::ONE_OFF)
    .width(0.7)
    .element_formatter(bar_label(money))
    // 疊在生活支出上面：stack_on 只「借」living 一下讀它每根的高度，借完就還，
    // 所以下面還能把 living 整個交給 plot_ui
    .stack_on(&[&living]);

    let average = d.spending.avg_12.map(|avg| {
        HLine::new("近 12 月平均", avg)
            .color(ui.visuals().strong_text_color())
            .style(LineStyle::dashed_loose())
    });

    Plot::new("monthly_spending")
        .height(240.0)
        .allow_zoom(false)
        .allow_drag(false)
        .allow_scroll(false)
        .allow_boxed_zoom(false)
        .show_background(false)
        .show_grid([false, true])
        .x_axis_formatter(|mark, _| month_tick(mark.value, &months))
        .y_axis_formatter(|mark, _| money.wan(mark.value))
        // 長條自己有提示，不要再顯示游標座標
        .label_formatter(|_| None)
        .show(ui, |plot_ui| {
            plot_ui.bar_chart(living);
            plot_ui.bar_chart(one_off);
            if let Some(line) = average {
                plot_ui.hline(line);
            }
        });
    ui.note("最右邊淡色的是本月（還沒過完）");
}

// ── 準備金 ─────────────────────────────────────────────────

fn reserve_section(ui: &mut egui::Ui, loaded: &Loaded, reserve_months: &mut u32, privacy: Privacy) {
    ui.section_header("準備金", "保留幾個月的生活支出不拿去投資");
    reserve::picker(ui, reserve_months);
    ui.add_space(space::SM);
    let r = reserve::compute(loaded, *reserve_months);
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

#[cfg(test)]
mod tests {
    use super::*;

    fn date(y: i32, m: u32, d: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, d).expect("合法日期")
    }

    fn months_from(start: YearMonth, count: usize) -> Vec<MonthTotals> {
        let mut month = start;
        let mut out = Vec::new();
        for i in 0..count {
            out.push(MonthTotals {
                month,
                living: 1_000.0 * (i as f64 + 1.0),
                one_off: 0.0,
                salary: 0.0,
            });
            month = month.next();
        }
        out
    }

    #[test]
    fn keeps_last_24_months_and_marks_current() {
        // 2024-11 ～ 2026-12，共 26 個月；今天在 2026-12
        let months = months_from(YearMonth::new(2024, 11), 26);
        let bars = month_bars(&months, date(2026, 12, 8));
        assert_eq!(bars.len(), 24);
        assert_eq!(bars[0].month, YearMonth::new(2025, 1));
        let last = bars.last().expect("有資料");
        assert_eq!(last.month, YearMonth::new(2026, 12));
        assert!(last.partial);
        assert!(bars[..23].iter().all(|b| !b.partial));
    }

    #[test]
    fn fewer_months_than_24_is_fine() {
        let months = months_from(YearMonth::new(2026, 10), 3);
        assert_eq!(month_bars(&months, date(2026, 12, 8)).len(), 3);
    }

    #[test]
    fn ticks_only_on_whole_bars() {
        let months = [YearMonth::new(2026, 11), YearMonth::new(2026, 12)];
        assert_eq!(month_tick(0.0, &months), "2026-11");
        assert_eq!(month_tick(1.0, &months), "2026-12");
        assert_eq!(month_tick(0.5, &months), "");
        assert_eq!(month_tick(-1.0, &months), "");
        assert_eq!(month_tick(2.0, &months), "");
    }

    #[test]
    fn current_month_bar_is_faded() {
        let solid = bar(0, 1.0, theme::LIVING, false, String::new());
        let faded = bar(0, 1.0, theme::LIVING, true, String::new());
        assert_eq!(solid.fill, theme::LIVING);
        assert!(faded.fill.a() < solid.fill.a());
    }
}
