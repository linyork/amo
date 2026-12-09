//! 持倉明細表（PLAN §4 投資 3）：點欄位標題排序，預設依市值由大到小。

use std::cmp::Ordering;

use amo_core::allocation::{HoldingRow, holding_rows};
use amo_core::model::Holding;
use eframe::egui::{self, Rect, Sense, Vec2};

use crate::format::{self, Money};
use crate::theme::{self, space, text};
use crate::views::widgets::{
    self, HEADER_HEIGHT, ROW_HEIGHT, UiExt, framed_table, header_divider, number_cell,
    number_column,
};
use egui_extras::Column;

/// 市值欄小橫條的大小
const VALUE_BAR_SIZE: Vec2 = Vec2::new(60.0, 8.0);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SortColumn {
    Code,
    Name,
    Shares,
    Cost,
    Value,
    Weight,
    Change,
    NetChange,
}

impl SortColumn {
    /// 表頭的順序
    pub const ALL: [SortColumn; 8] = [
        SortColumn::Code,
        SortColumn::Name,
        SortColumn::Shares,
        SortColumn::Cost,
        SortColumn::Value,
        SortColumn::Weight,
        SortColumn::Change,
        SortColumn::NetChange,
    ];

    pub fn label(self) -> &'static str {
        match self {
            SortColumn::Code => "代號",
            SortColumn::Name => "名稱",
            SortColumn::Shares => "股數",
            SortColumn::Cost => "成本",
            SortColumn::Value => "市值",
            SortColumn::Weight => "占股票比",
            SortColumn::Change => "幅度",
            SortColumn::NetChange => "淨幅度",
        }
    }

    /// 文字欄位第一次點是 A→Z；數字欄位第一次點是大→小（通常想先看最大的）。
    fn default_descending(self) -> bool {
        !matches!(self, SortColumn::Code | SortColumn::Name)
    }

    fn is_numeric(self) -> bool {
        self.default_descending()
    }

    /// 這一欄怎麼比較兩列（升冪）。
    ///
    /// `f64` 沒有實作 `Ord`（因為 NaN 和誰比都不成立），所以不能用 `cmp`，
    /// 要用 `total_cmp`：它定了一個完整的順序（NaN 排在最後），一定回傳 `Ordering`。
    fn compare(self, a: &HoldingRow<'_>, b: &HoldingRow<'_>) -> Ordering {
        let (x, y): (&Holding, &Holding) = (a.holding, b.holding);
        match self {
            SortColumn::Code => x.code.cmp(&y.code),
            // 中文是依 Unicode 編碼比，不是筆畫或注音；7 檔持倉夠用了
            SortColumn::Name => x.name.cmp(&y.name),
            SortColumn::Shares => x.shares.total_cmp(&y.shares),
            SortColumn::Cost => x.total_cost.total_cmp(&y.total_cost),
            SortColumn::Value => x.value.total_cmp(&y.value),
            SortColumn::Weight => a.weight.total_cmp(&b.weight),
            SortColumn::Change => x.change_rate.total_cmp(&y.change_rate),
            SortColumn::NetChange => x.net_change_rate.total_cmp(&y.net_change_rate),
        }
    }
}

/// 目前的排序方式。預設：市值、由大到小。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sort {
    pub column: SortColumn,
    pub descending: bool,
}

impl Default for Sort {
    fn default() -> Self {
        Sort {
            column: SortColumn::Value,
            descending: true,
        }
    }
}

impl Sort {
    /// 點了某個欄位標題之後的排序：同一欄就反過來，別欄就換過去（用那欄的預設方向）。
    pub fn click(self, column: SortColumn) -> Sort {
        if column == self.column {
            Sort {
                descending: !self.descending,
                ..self
            }
        } else {
            Sort {
                column,
                descending: column.default_descending(),
            }
        }
    }

    /// 標題旁的箭頭
    fn arrow(self, column: SortColumn) -> &'static str {
        match (column == self.column, self.descending) {
            (false, _) => "",
            (true, true) => " ▼",
            (true, false) => " ▲",
        }
    }
}

/// 依 `sort` 排序。主要欄位相同時再依代號排，結果才穩定（不會每一幀跳來跳去）。
pub fn sort_rows(rows: &mut [HoldingRow<'_>], sort: Sort) {
    rows.sort_by(|a, b| {
        let primary = sort.column.compare(a, b);
        let primary = if sort.descending {
            primary.reverse()
        } else {
            primary
        };
        // then_with：前面是 Equal 才會呼叫閉包算第二順位
        primary.then_with(|| a.holding.code.cmp(&b.holding.code))
    });
}

// ── 畫面 ───────────────────────────────────────────────────

pub fn show(ui: &mut egui::Ui, holdings: &[Holding], sort: &mut Sort, money: Money) {
    ui.section_header("持倉明細", "點欄位標題排序");
    // 借用 holdings 算出占股票比；7 檔，每一幀重排也不到一微秒
    let mut rows = holding_rows(holdings);
    sort_rows(&mut rows, *sort);
    let max_value = rows.iter().map(|r| r.holding.value).fold(0.0, f64::max);
    let neutral = ui.visuals().text_color();
    let muted = theme::palette(ui).muted;
    // 表頭點了哪一欄：先記下來，表格畫完（sort 的借用結束）才改
    let mut clicked = None;

    // 外框裡面整張表；`framed_table` 回傳的是閉包的回傳值，這裡用不到
    framed_table(ui, |ui| {
        widgets::table(ui)
            .id_salt("holdings")
            .column(Column::auto().at_least(70.0))
            // 名稱欄吃掉剩下的寬度，整張表撐滿卡片，數字欄靠右
            .column(Column::remainder().at_least(110.0))
            .columns(number_column(80.0), 2)
            // 市值欄：數字＋小橫條
            .column(number_column(170.0))
            .columns(number_column(80.0), 3)
            .header(HEADER_HEIGHT, |mut header| {
                for column in SortColumn::ALL {
                    header.col(|ui| {
                        header_divider(ui);
                        let title = format!("{}{}", column.label(), sort.arrow(column));
                        let text = egui::RichText::new(title)
                            .size(text::SMALL)
                            .strong()
                            .color(muted);
                        // 沒有外框的按鈕：看起來像表頭文字，但可以點
                        let button = egui::Button::new(text).frame(false);
                        let response = if column.is_numeric() {
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                ui.add(button)
                            })
                            .inner
                        } else {
                            ui.add(button)
                        };
                        if response.clicked() {
                            clicked = Some(column);
                        }
                    });
                }
            })
            .body(|mut body| {
                for row in &rows {
                    let h = row.holding;
                    body.row(ROW_HEIGHT, |mut tr| {
                        tr.col(|ui| {
                            ui.label(h.code.as_str());
                        });
                        tr.col(|ui| {
                            ui.label(h.name.as_str());
                        });
                        // 股數也跟著縮放／隱藏：不然「股數 × 市價」就能算回真實市值
                        tr.col(|ui| number_cell(ui, money.amount(h.shares)));
                        tr.col(|ui| {
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    ui.label(money.amount(h.total_cost))
                                        .on_hover_text(format!("單位成本 {:.2}", h.unit_cost));
                                },
                            );
                        });
                        tr.col(|ui| {
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    ui.label(money.amount(h.value));
                                    value_bar(ui, h.value, max_value);
                                },
                            );
                        });
                        tr.col(|ui| number_cell(ui, format::percent(row.weight)));
                        tr.col(|ui| {
                            number_cell(
                                ui,
                                egui::RichText::new(format::signed_percent(h.change_rate))
                                    .color(theme::change_color(h.change_rate, neutral)),
                            );
                        });
                        tr.col(|ui| {
                            number_cell(
                                ui,
                                egui::RichText::new(format::signed_percent(h.net_change_rate))
                                    .color(theme::change_color(h.net_change_rate, neutral)),
                            );
                        });
                    });
                }
            });
    });
    if let Some(column) = clicked {
        *sort = sort.click(column);
    }
    ui.add_space(space::SM);
    ui.note("淨幅度含股利；滑鼠移到成本上看單位成本");
}

/// 市值旁的小橫條：最大的那檔填滿，其他按比例。不是漲跌，用藍色。
fn value_bar(ui: &mut egui::Ui, value: f64, max_value: f64) {
    let (rect, _) = ui.allocate_exact_size(VALUE_BAR_SIZE, Sense::hover());
    let fraction = if max_value > 0.0 {
        (value / max_value).clamp(0.0, 1.0) as f32
    } else {
        0.0
    };
    let fill = Rect::from_min_size(rect.min, Vec2::new(rect.width() * fraction, rect.height()));
    let round = rect.height() / 2.0;
    let track = theme::palette(ui).track;
    let painter = ui.painter();
    painter.rect_filled(rect, round, track);
    painter.rect_filled(fill, round, theme::TREND);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn holding(code: &str, name: &str, value: f64, change_rate: f64) -> Holding {
        Holding {
            code: code.to_owned(),
            name: name.to_owned(),
            shares: 1_000.0,
            total_cost: 0.0,
            unit_cost: 0.0,
            price: 0.0,
            value,
            change_rate,
            net_change_rate: change_rate,
        }
    }

    /// 數字都是編的。
    fn sample() -> Vec<Holding> {
        vec![
            holding("0056", "測試高股息", 400_000.0, 0.333),
            holding("00679B", "測試美債", 140_000.0, -0.0667),
            holding("006208", "測試市值", 400_000.0, 0.5),
        ]
    }

    /// 回傳的代號借自 `Holding`（生命週期 'h），不是借自 rows 這個切片，
    /// 所以 rows 用完丟掉之後，代號還能繼續用（sorted() 就是這樣用的）。
    fn codes<'h>(rows: &[HoldingRow<'h>]) -> Vec<&'h str> {
        rows.iter().map(|r| r.holding.code.as_str()).collect()
    }

    fn sorted(holdings: &[Holding], sort: Sort) -> Vec<&str> {
        let mut rows = holding_rows(holdings);
        sort_rows(&mut rows, sort);
        codes(&rows)
    }

    #[test]
    fn default_is_value_descending_with_code_as_tiebreak() {
        let holdings = sample();
        // 0056 和 006208 市值相同 → 依代號排，結果固定
        assert_eq!(
            sorted(&holdings, Sort::default()),
            ["0056", "006208", "00679B"]
        );
    }

    #[test]
    fn ascending_reverses_primary_but_not_tiebreak() {
        let holdings = sample();
        let sort = Sort {
            column: SortColumn::Value,
            descending: false,
        };
        // 主要順序反過來，同市值的兩檔仍然依代號由小到大
        assert_eq!(sorted(&holdings, sort), ["00679B", "0056", "006208"]);
    }

    #[test]
    fn negative_change_sorts_last_when_descending() {
        let holdings = sample();
        let sort = Sort::default().click(SortColumn::Change);
        assert_eq!(sorted(&holdings, sort), ["006208", "0056", "00679B"]);
    }

    #[test]
    fn code_sorts_as_text_keeping_leading_zeros() {
        let holdings = sample();
        let sort = Sort::default().click(SortColumn::Code);
        assert!(!sort.descending, "文字欄位第一次點是 A→Z");
        // 逐字元比：第 4 個字元 '2' < '7'，所以 006208 在 00679B 前面
        assert_eq!(sorted(&holdings, sort), ["0056", "006208", "00679B"]);
    }

    #[test]
    fn nan_does_not_panic() {
        let mut holdings = sample();
        holdings[0].change_rate = f64::NAN;
        let sort = Sort::default().click(SortColumn::Change);
        // total_cmp 把（正的）NaN 排在最大，由大到小時就在最前面；重點是不會 panic、順序固定
        assert_eq!(sorted(&holdings, sort), ["0056", "006208", "00679B"]);
    }

    #[test]
    fn clicking_toggles_and_switches() {
        let sort = Sort::default();
        let toggled = sort.click(SortColumn::Value);
        assert_eq!(
            toggled,
            Sort {
                column: SortColumn::Value,
                descending: false
            }
        );
        let switched = toggled.click(SortColumn::Name);
        assert_eq!(
            switched,
            Sort {
                column: SortColumn::Name,
                descending: false
            }
        );
        assert!(switched.click(SortColumn::Name).descending);
    }

    #[test]
    fn arrows() {
        let sort = Sort::default();
        assert_eq!(sort.arrow(SortColumn::Value), " ▼");
        assert_eq!(sort.click(SortColumn::Value).arrow(SortColumn::Value), " ▲");
        assert_eq!(sort.arrow(SortColumn::Code), "");
    }
}
