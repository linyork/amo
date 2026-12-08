//! Google Sheets API 讀取，轉成 `amo_core` 的 struct。
//!
//! - `config`：讀本機的 `config.toml`
//! - `auth`：service account → JWT → access token
//! - `client`：呼叫 batchGet
//! - `parse`：把回應解析成 core 的 struct（不碰網路，可單獨測試）

mod auth;
mod cell;
mod client;
pub mod config;
pub mod error;
mod parse;

use amo_core::model::Portfolio;
use serde::Deserialize;

pub use crate::auth::check_key_file;
use crate::cell::{Cell, Grid};
pub use crate::client::fetch_portfolio;
pub use crate::config::Config;
pub use crate::error::SheetsError;

/// batchGet 要讀的三個範圍，順序固定：API 回傳的 `valueRanges` 會照這個順序排。
pub const RANGES: [&str; 3] = ["圖表!A:J", "每日快照!A:F", "消費!A:N"];

/// 解析的結果：core 的資料，加上一些「讀取過程中值得提醒」的資訊。
#[derive(Debug, Clone, PartialEq)]
pub struct SheetData {
    pub portfolio: Portfolio,
    /// 「消費」分頁裡因為不是 TWD 而略過的筆數
    pub skipped_foreign_expenses: usize,
}

/// batchGet 回應中我們用得到的部分；其他欄位（spreadsheetId、range…）serde 會直接略過。
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct BatchGetResponse {
    #[serde(default)]
    value_ranges: Vec<ValueRange>,
}

#[derive(Deserialize)]
struct ValueRange {
    /// 整個範圍都是空的時候，API 會直接省略 `values`
    #[serde(default)]
    values: Vec<Vec<Cell>>,
}

/// 把 batchGet 的 JSON 回應解析成 `SheetData`。
pub fn parse_batch_get(json: &str) -> Result<SheetData, SheetsError> {
    // `?` 會把 serde_json::Error 自動轉成 SheetsError::Json（因為 error.rs 寫了 #[from]）
    let response: BatchGetResponse = serde_json::from_str(json)?;
    let sheet = |index: usize, name: &'static str| {
        response
            .value_ranges
            .get(index)
            .map(|range| Grid::new(name, &range.values))
            .ok_or(SheetsError::MissingSheet(name))
    };

    let chart = parse::chart::parse(sheet(0, parse::chart::SHEET)?)?;
    let asset_history = parse::snapshot::parse(sheet(1, parse::snapshot::SHEET)?)?;
    let expenses = parse::expense::parse(sheet(2, parse::expense::SHEET)?)?;

    Ok(SheetData {
        portfolio: Portfolio {
            summary: chart.summary,
            allocations: chart.allocations,
            holdings: chart.holdings,
            asset_history,
            transactions: expenses.transactions,
        },
        skipped_foreign_expenses: expenses.skipped_foreign,
    })
}
