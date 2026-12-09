//! 試算表的一格，以及「一整個分頁」的唯讀檢視 `Grid`。

use chrono::NaiveDate;
use serde::Deserialize;

use crate::error::SheetsError;

/// `valueRenderOption=UNFORMATTED_VALUE` 時，API 回傳的每一格是 JSON 的數字、字串或布林。
///
/// `#[serde(untagged)]`：JSON 裡沒有標示「這是哪一種」，serde 會依序嘗試每個變體，
/// 第一個解析得過的就是它。類似 TypeScript 的 `number | string | boolean`。
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(untagged)]
pub enum Cell {
    Number(f64),
    Text(String),
    Bool(bool),
}

/// 一個分頁的資料（借用，不複製），提供「依座標取值＋轉型」。
///
/// API 回傳的每一列長度不一（尾端的空格會被省略），所以不能直接 `rows[r][c]`，
/// 統一透過這裡存取：超出範圍或空字串都當作「空格」。
///
/// `'a` 是被借用的原始資料的生命週期：`Grid` 本身只是個「窗口」，
/// 它交出去的 `&'a str` 也是借自原始資料，所以 `Grid` 用完丟掉了，那些字串仍然有效。
#[derive(Clone, Copy)]
pub struct Grid<'a> {
    sheet: &'static str,
    rows: &'a [Vec<Cell>],
}

impl<'a> Grid<'a> {
    /// `sheet` 是分頁名稱，只用在錯誤訊息裡（「圖表」第幾列）。
    pub fn new(sheet: &'static str, rows: &'a [Vec<Cell>]) -> Self {
        Self { sheet, rows }
    }

    /// 列數（含表頭）
    pub fn len(&self) -> usize {
        self.rows.len()
    }

    /// 取一格；不存在或是空字串就是 `None`。`row`、`col` 從 0 開始。
    pub fn cell(&self, row: usize, col: usize) -> Option<&'a Cell> {
        let cell = self.rows.get(row)?.get(col)?;
        match cell {
            Cell::Text(s) if s.trim().is_empty() => None,
            _ => Some(cell),
        }
    }

    /// 取文字（去掉前後空白）。數字或布林不算文字。
    pub fn text(&self, row: usize, col: usize) -> Option<&'a str> {
        match self.cell(row, col)? {
            Cell::Text(s) => Some(s.trim()),
            _ => None,
        }
    }

    /// 這一格的文字是否等於 `expected`（找錨點用）
    pub fn text_is(&self, row: usize, col: usize, expected: &str) -> bool {
        self.text(row, col) == Some(expected)
    }

    /// 取數字。也接受「看起來像數字的文字」（例如 `"1,080,000"`），以防某格被設成純文字格式。
    pub fn number(&self, row: usize, col: usize) -> Result<f64, SheetsError> {
        match self.cell(row, col) {
            Some(Cell::Number(n)) => Ok(*n),
            Some(Cell::Text(s)) => s
                .trim()
                .replace(',', "")
                .parse()
                .map_err(|_| self.bad_cell(row, col, "數字")),
            _ => Err(self.bad_cell(row, col, "數字")),
        }
    }

    /// 取「代號」這種識別字：文字原樣保留；若被存成數字（例如 `2330`）就轉回整數字串。
    pub fn code(&self, row: usize, col: usize) -> Result<String, SheetsError> {
        match self.cell(row, col) {
            Some(Cell::Text(s)) => Ok(s.trim().to_owned()),
            Some(Cell::Number(n)) if n.fract() == 0.0 => Ok(format!("{n:.0}")),
            _ => Err(self.bad_cell(row, col, "代號")),
        }
    }

    /// 取日期。`dateTimeRenderOption=FORMATTED_STRING` 時日期是文字，例如 `2026-12-07`。
    pub fn date(&self, row: usize, col: usize) -> Result<NaiveDate, SheetsError> {
        self.text(row, col)
            .and_then(|s| {
                NaiveDate::parse_from_str(s, "%Y-%m-%d")
                    .or_else(|_| NaiveDate::parse_from_str(s, "%Y/%m/%d"))
                    .ok()
            })
            .ok_or_else(|| self.bad_cell(row, col, "日期（YYYY-MM-DD）"))
    }

    /// 在第 `col` 欄由上往下找第一個等於 `anchor` 的列。
    pub fn find_row(&self, col: usize, anchor: &'static str) -> Result<usize, SheetsError> {
        (0..self.len())
            .find(|&row| self.text_is(row, col, anchor))
            .ok_or(SheetsError::MissingAnchor {
                sheet: self.sheet,
                anchor,
            })
    }

    /// 在第 0 列（表頭）找欄位名稱。
    pub fn find_column(&self, column: &'static str) -> Result<usize, SheetsError> {
        let width = self.rows.first().map_or(0, Vec::len);
        (0..width)
            .find(|&col| self.text_is(0, col, column))
            .ok_or(SheetsError::MissingColumn {
                sheet: self.sheet,
                column,
            })
    }

    fn bad_cell(&self, row: usize, col: usize, expected: &'static str) -> SheetsError {
        let found = match self.cell(row, col) {
            None => "（空白）".to_owned(),
            Some(Cell::Number(n)) => n.to_string(),
            Some(Cell::Text(s)) => s.clone(),
            Some(Cell::Bool(b)) => b.to_string(),
        };
        SheetsError::BadCell {
            sheet: self.sheet,
            cell: a1(row, col),
            expected,
            found,
        }
    }
}

/// (0, 0) → `A1`；(12, 1) → `B13`。只處理到 Z 欄，這個專案用不到更右邊。
fn a1(row: usize, col: usize) -> String {
    let letter = char::from(b'A' + (col % 26) as u8);
    format!("{letter}{}", row + 1)
}

/// 測試用：`json!([["代號", "名稱"], ["0056", 1258470]])` → 列資料
#[cfg(test)]
pub fn rows(value: serde_json::Value) -> Vec<Vec<Cell>> {
    serde_json::from_value(value).expect("測試資料應是二維陣列")
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn ragged_rows_and_blank_text_are_empty() {
        let data = rows(json!([["日期", "", "鍵"], ["2026-12-07"]]));
        let g = Grid::new("每日快照", &data);
        assert_eq!(g.cell(0, 1), None); // 空字串
        assert_eq!(g.cell(1, 2), None); // 尾端被省略
        assert_eq!(g.cell(9, 0), None); // 超出列數
    }

    #[test]
    fn number_accepts_numbers_and_numeric_text() {
        let data = rows(json!([[14075368.33, "1,080,000", "abc"]]));
        let g = Grid::new("圖表", &data);
        assert_eq!(g.number(0, 0).expect("數字"), 14_075_368.33);
        assert_eq!(g.number(0, 1).expect("數字文字"), 1_080_000.0);
        let err = g.number(0, 2).expect_err("不是數字");
        assert_eq!(err.to_string(), "「圖表」C1 應該是數字，實際是「abc」");
    }

    #[test]
    fn code_keeps_leading_zero_and_converts_integers() {
        let data = rows(json!([["0056", 2330, 1.5]]));
        let g = Grid::new("圖表", &data);
        assert_eq!(g.code(0, 0).expect("文字代號"), "0056");
        assert_eq!(g.code(0, 1).expect("數字代號"), "2330");
        assert!(g.code(0, 2).is_err());
    }

    #[test]
    fn date_accepts_dash_and_slash() {
        let data = rows(json!([["2026-12-07", "2026/12/07", "12/07"]]));
        let g = Grid::new("消費", &data);
        let expected = NaiveDate::from_ymd_opt(2026, 12, 7);
        assert_eq!(g.date(0, 0).ok(), expected);
        assert_eq!(g.date(0, 1).ok(), expected);
        assert!(g.date(0, 2).is_err());
    }

    #[test]
    fn find_column_reports_missing() {
        let data = rows(json!([["日期", "類型"]]));
        let g = Grid::new("每日快照", &data);
        assert_eq!(g.find_column("類型").expect("有這欄"), 1);
        let err = g.find_column("市值").expect_err("沒有這欄");
        assert_eq!(err.to_string(), "「每日快照」分頁的表頭找不到欄位「市值」");
    }
}
