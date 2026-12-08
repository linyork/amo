//! 整合測試：只能用 crate 的公開 API（`amo_sheets::...`），跟 app 使用它的方式一樣。
//! fixture 是假資料：ID 是 test-spreadsheet-id，金額都是編的。

use amo_core::model::TxKind;
use amo_sheets::{SheetsError, parse_batch_get};

const FIXTURE: &str = include_str!("fixtures/batch_get.json");

#[test]
fn parses_all_three_sheets() {
    let data = parse_batch_get(FIXTURE).expect("fixture 應能解析");
    let p = &data.portfolio;

    assert_eq!(p.summary.total_assets, 10_000_000.0);
    assert_eq!(p.allocations.len(), 5);
    assert_eq!(p.holdings.len(), 2);

    // 快照保持原順序（同日多列交給 core 處理）
    assert_eq!(p.asset_history.len(), 4);
    assert_eq!(p.asset_history.last().map(|a| a.total), Some(10_000_000.0));

    // 消費：內部轉帳忽略、JPY 略過並計數
    let kinds: Vec<TxKind> = p.transactions.iter().map(|t| t.kind).collect();
    assert_eq!(kinds, [TxKind::Living, TxKind::Salary]);
    assert_eq!(data.skipped_foreign_expenses, 1);
}

#[test]
fn not_json_is_an_error() {
    let err = parse_batch_get("<html>502 Bad Gateway</html>").expect_err("不是 JSON");
    assert!(matches!(err, SheetsError::Json(_)));
}

#[test]
fn missing_value_range_is_an_error() {
    let err = parse_batch_get(r#"{"valueRanges": []}"#).expect_err("沒有分頁");
    assert_eq!(err.to_string(), "API 回應裡沒有「圖表」分頁的資料");
}
