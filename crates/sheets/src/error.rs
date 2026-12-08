//! sheets crate 的所有錯誤。
//!
//! 一個 enum 列出「所有可能出錯的情況」，呼叫端可以 `match` 逐一處理，
//! 也可以直接 `to_string()` 拿到給人看的中文訊息（`#[error(...)]` 定義的那句）。

#[derive(Debug, thiserror::Error)]
pub enum SheetsError {
    #[error("API 回應不是預期的 JSON：{0}")]
    Json(#[from] serde_json::Error),

    #[error("API 回應裡沒有「{0}」分頁的資料")]
    MissingSheet(&'static str),

    #[error("「{sheet}」分頁找不到錨點「{anchor}」")]
    MissingAnchor {
        sheet: &'static str,
        anchor: &'static str,
    },

    #[error("「圖表」分頁找不到標籤「{0}」")]
    MissingLabel(&'static str),

    #[error("「{sheet}」分頁的表頭找不到欄位「{column}」")]
    MissingColumn {
        sheet: &'static str,
        column: &'static str,
    },

    /// `cell` 用試算表上看得到的座標，例如 `B13`，方便直接去試算表找。
    #[error("「{sheet}」{cell} 應該是{expected}，實際是「{found}」")]
    BadCell {
        sheet: &'static str,
        cell: String,
        expected: &'static str,
        found: String,
    },
}
