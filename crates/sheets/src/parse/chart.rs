//! 「圖表」分頁（A:J）：區塊式版面，要按位置解析（PLAN §3.1）。
//!
//! ```text
//!     A        B      C       D      E         F      G       H     I        J
//!  1  總成本   …      淨總成本 …      國泰證券戶 …      定義    價值   當前占比  期望占比
//!  2  總收益   …      …              …                現金流  …      …        …
//!  …  （標籤／數值對，直到 A 欄出現「代號」）            （配置表，直到 G 欄空白）
//! 12  代號     名稱    股數    總成本  單位成本   當前市價 當前價值 幅度  淨幅度
//! 13  0056     …                                                    （持倉，直到 A 欄空白）
//! ```

use std::collections::BTreeMap;

use amo_core::model::{Allocation, Holding, Summary};

use crate::cell::Grid;
use crate::error::SheetsError;

/// 分頁名稱（也用在錯誤訊息）
pub const SHEET: &str = "圖表";

const HOLDINGS_ANCHOR: &str = "代號";
const ALLOCATION_ANCHOR: &str = "定義";
/// 配置表從 G 欄開始
const ALLOCATION_COL: usize = 6;

#[derive(Debug)]
pub struct Chart {
    pub summary: Summary,
    pub allocations: Vec<Allocation>,
    pub holdings: Vec<Holding>,
}

/// 依錨點（「代號」「定義」）找出三個區塊並解析。找不到錨點或必填欄位是錯誤。
pub fn parse(grid: Grid<'_>) -> Result<Chart, SheetsError> {
    let holdings_header = grid.find_row(0, HOLDINGS_ANCHOR)?;
    Ok(Chart {
        summary: parse_summary(grid, holdings_header)?,
        allocations: parse_allocations(grid)?,
        holdings: parse_holdings(grid, holdings_header)?,
    })
}

/// 第 1 列到「代號」的前一列，每列有三組 (A,B)、(C,D)、(E,F)，標籤非空才收。
fn parse_summary(grid: Grid<'_>, end_row: usize) -> Result<Summary, SheetsError> {
    let mut labels: BTreeMap<String, f64> = BTreeMap::new();
    for row in 0..end_row {
        for label_col in [0, 2, 4] {
            let Some(label) = grid.text(row, label_col) else {
                continue;
            };
            // 值不是數字的標籤（目前沒有）就不收；真正需要的標籤缺了，下面 take() 會報錯
            if let Ok(value) = grid.number(row, label_col + 1) {
                labels.insert(label.to_owned(), value);
            }
        }
    }

    // `take` 是閉包：它「可變借用」了 labels，每次呼叫就從 map 裡拿走一個標籤。
    // 拿走（remove）而不是讀取（get），最後 labels 剩下的就是 extra。
    let mut take =
        |label: &'static str| labels.remove(label).ok_or(SheetsError::MissingLabel(label));
    let summary = Summary {
        total_assets: take("總資產")?,
        stock_value: take("總價值")?,
        total_gain: take("總收益")?,
        gain_rate: take("收益率")?,
        cash_total: take("現金合計")?,
        physical_assets: take("實體資產")?,
        receivables: take("應收款項")?,
        extra: BTreeMap::new(),
    };
    // take 最後一次使用在上面，它對 labels 的借用到此結束，下面才能把 labels 整個搬進 extra
    Ok(Summary {
        extra: labels,
        ..summary
    })
}

/// 找 G 欄等於「定義」的列，往下讀 G=類別、H=價值、I=當前占比、J=期望占比，直到 G 欄空白。
fn parse_allocations(grid: Grid<'_>) -> Result<Vec<Allocation>, SheetsError> {
    let header = grid.find_row(ALLOCATION_COL, ALLOCATION_ANCHOR)?;
    let c = ALLOCATION_COL;
    let mut allocations = Vec::new();
    for row in header + 1..grid.len() {
        let Some(category) = grid.text(row, c) else {
            break;
        };
        allocations.push(Allocation {
            category: category.to_owned(),
            value: grid.number(row, c + 1)?,
            current_ratio: grid.number(row, c + 2)?,
            target_ratio: grid.number(row, c + 3)?,
        });
    }
    Ok(allocations)
}

/// 「代號」表頭之後往下讀到 A 欄空白。
fn parse_holdings(grid: Grid<'_>, header: usize) -> Result<Vec<Holding>, SheetsError> {
    let mut holdings = Vec::new();
    for row in header + 1..grid.len() {
        if grid.cell(row, 0).is_none() {
            break;
        }
        holdings.push(Holding {
            code: grid.code(row, 0)?,
            name: grid.text(row, 1).unwrap_or_default().to_owned(),
            shares: grid.number(row, 2)?,
            total_cost: grid.number(row, 3)?,
            unit_cost: grid.number(row, 4)?,
            price: grid.number(row, 5)?,
            value: grid.number(row, 6)?,
            change_rate: grid.number(row, 7)?,
            net_change_rate: grid.number(row, 8)?,
        });
    }
    Ok(holdings)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cell::{Cell, rows};
    use serde_json::json;

    /// 版面照真實「圖表」分頁，數字全是編的。
    #[rustfmt::skip] // 保持「一列一行」，看起來才像試算表
    fn sample() -> Vec<Vec<Cell>> {
        rows(json!([
            ["總成本", 5000000, "淨總成本", 5000000, "甲銀行證券戶", 800000, "定義", "價值", "當前占比", "期望占比"],
            ["總收益", 1000000, "淨收益", 1000000, "甲銀行現金戶", 200000, "現金流", 3000000, 0.30, 0.30],
            ["總價值", 6000000, "淨收益率", 0.2, "", "", "攻擊", 3000000, 0.30, 0.40],
            ["收益率", 0.2, "累計股利", 500000, "", "", "避險", 1000000, 0.10, 0.08],
            ["總資產", 10000000, "", "", "", "", "防禦", 0, 0.0, 0.07],
            ["", "", "", "", "", "", "現金", 3000000, 0.30, 0.15],
            ["", "", "", "", "現金合計", 3000000],
            ["", "", "", "", "實體資產", 1000000],
            ["", "", "", "", "應收款項", 0],
            ["代號", "名稱", "股數", "總成本", "單位成本", "當前市價", "當前價值", "幅度", "淨幅度"],
            ["0056", "測試高股息", 10000, 300000, 30, 40, 400000, 0.333, 0.5],
            ["00679B", "測試美債", 5000, 150000, 30, 28, 140000, -0.0667, -0.0667]
        ]))
    }

    #[test]
    fn parses_summary_labels_and_extras() {
        let data = sample();
        let chart = parse(Grid::new(SHEET, &data)).expect("應能解析");
        let s = &chart.summary;
        assert_eq!(s.total_assets, 10_000_000.0);
        assert_eq!(s.stock_value, 6_000_000.0);
        assert_eq!(s.gain_rate, 0.2);
        assert_eq!(s.cash_total, 3_000_000.0);
        assert_eq!(s.receivables, 0.0);
        // 沒有具名欄位的標籤進 extra；已經放進具名欄位的不會重複出現
        assert_eq!(s.extra.get("累計股利"), Some(&500_000.0));
        assert_eq!(s.extra.get("甲銀行證券戶"), Some(&800_000.0));
        assert!(!s.extra.contains_key("總資產"));
    }

    #[test]
    fn parses_allocation_table() {
        let data = sample();
        let chart = parse(Grid::new(SHEET, &data)).expect("應能解析");
        let names: Vec<&str> = chart
            .allocations
            .iter()
            .map(|a| a.category.as_str())
            .collect();
        assert_eq!(names, ["現金流", "攻擊", "避險", "防禦", "現金"]);
        assert_eq!(chart.allocations[1].target_ratio, 0.40);
    }

    #[test]
    fn parses_holdings_until_blank() {
        let data = sample();
        let chart = parse(Grid::new(SHEET, &data)).expect("應能解析");
        assert_eq!(chart.holdings.len(), 2);
        let h = &chart.holdings[0];
        assert_eq!(h.code, "0056");
        assert_eq!(h.name, "測試高股息");
        assert_eq!(h.value, 400_000.0);
        assert_eq!(chart.holdings[1].net_change_rate, -0.0667);
    }

    #[test]
    fn missing_holdings_anchor_is_an_error() {
        let mut data = sample();
        data.truncate(9); // 砍掉「代號」之後的所有列
        let err = parse(Grid::new(SHEET, &data)).expect_err("應該失敗");
        assert_eq!(err.to_string(), "「圖表」分頁找不到錨點「代號」");
    }

    #[test]
    fn missing_allocation_anchor_is_an_error() {
        let mut data = sample();
        data[0][6] = Cell::Text("定義改名".to_owned());
        let err = parse(Grid::new(SHEET, &data)).expect_err("應該失敗");
        assert_eq!(err.to_string(), "「圖表」分頁找不到錨點「定義」");
    }

    #[test]
    fn missing_required_label_is_an_error() {
        let mut data = sample();
        data[4][0] = Cell::Text("總資產（舊）".to_owned());
        let err = parse(Grid::new(SHEET, &data)).expect_err("應該失敗");
        assert_eq!(err.to_string(), "「圖表」分頁找不到標籤「總資產」");
    }

    #[test]
    fn bad_holding_number_points_at_the_cell() {
        let mut data = sample();
        data[10][6] = Cell::Text("#N/A".to_owned()); // 0056 的當前價值
        let err = parse(Grid::new(SHEET, &data)).expect_err("應該失敗");
        assert_eq!(err.to_string(), "「圖表」G11 應該是數字，實際是「#N/A」");
    }
}
