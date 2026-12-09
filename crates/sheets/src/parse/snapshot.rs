//! 「每日快照」分頁：欄位 `日期, 類型, 鍵, 單價, 市值, 狀態`（PLAN §3.2）。
//!
//! 只取 `類型=合計` 且 `鍵=總資產` 的列，值在 `市值` 欄。
//! 同一天多列的處理（取最後一列）交給 core 的 `trend::daily_series`，這裡保持原順序。

use amo_core::model::AssetPoint;

use crate::cell::Grid;
use crate::error::SheetsError;

/// 分頁名稱（也用在錯誤訊息）
pub const SHEET: &str = "每日快照";

/// 取出每一筆「總資產」，依原本的順序。
pub fn parse(grid: Grid<'_>) -> Result<Vec<AssetPoint>, SheetsError> {
    // 依表頭名稱找欄位：試算表以後插欄也不會壞
    let date = grid.find_column("日期")?;
    let kind = grid.find_column("類型")?;
    let key = grid.find_column("鍵")?;
    let value = grid.find_column("市值")?;

    let mut points = Vec::new();
    for row in 1..grid.len() {
        if !(grid.text_is(row, kind, "合計") && grid.text_is(row, key, "總資產")) {
            continue;
        }
        points.push(AssetPoint {
            date: grid.date(row, date)?,
            total: grid.number(row, value)?,
        });
    }
    Ok(points)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cell::rows;
    use serde_json::json;

    #[test]
    fn keeps_only_total_asset_rows_in_order() {
        let data = rows(json!([
            ["日期", "類型", "鍵", "單價", "市值", "狀態"],
            ["2026-12-06", "合計", "總資產", "", 10000000.5, "休市"],
            ["2026-12-06", "合計", "股票市值", "", 6000000, "休市"],
            ["2026-12-06", "持股", "0056", 40, 400000, "休市"],
            ["2026-12-07", "合計", "總資產", "", 10100000, "交易日"],
            ["2026-12-07", "應收", "某人", "", 100000, "交易日"]
        ]));
        let points = parse(Grid::new(SHEET, &data)).expect("應能解析");
        let totals: Vec<f64> = points.iter().map(|p| p.total).collect();
        assert_eq!(totals, [10_000_000.5, 10_100_000.0]);
    }

    #[test]
    fn finds_columns_by_header_name() {
        // 欄位順序跟真實分頁不同，照樣找得到
        let data = rows(json!([
            ["狀態", "市值", "鍵", "類型", "日期"],
            ["交易日", 123, "總資產", "合計", "2026-12-07"]
        ]));
        let points = parse(Grid::new(SHEET, &data)).expect("應能解析");
        assert_eq!(points[0].total, 123.0);
    }

    #[test]
    fn bad_date_on_total_row_is_an_error() {
        let data = rows(json!([
            ["日期", "類型", "鍵", "單價", "市值"],
            ["12月7日", "合計", "總資產", "", 1]
        ]));
        let err = parse(Grid::new(SHEET, &data)).expect_err("應該失敗");
        assert_eq!(
            err.to_string(),
            "「每日快照」A2 應該是日期（YYYY-MM-DD），實際是「12月7日」"
        );
    }
}
