//! sheets crate 的所有錯誤。
//!
//! 一個 enum 列出「所有可能出錯的情況」，呼叫端可以 `match` 逐一處理，
//! 也可以直接 `to_string()` 拿到給人看的中文訊息（`#[error(...)]` 定義的那句）。
//!
//! 🔒 錯誤訊息會顯示在畫面上、可能被貼到別處，所以**不可以**包含 Sheet ID、金鑰或 token。

use std::path::PathBuf;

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

    // ── 設定檔 ──
    #[error("找不到這台電腦的使用者設定目錄")]
    NoConfigDir,

    #[error("找不到設定檔：{}", .0.display())]
    ConfigNotFound(PathBuf),

    #[error("讀取 {} 失敗：{source}", .path.display())]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },

    #[error("設定檔格式錯誤：{0}")]
    Toml(#[from] toml::de::Error),

    #[error("設定檔有誤：{0}")]
    InvalidConfig(&'static str),

    // ── 認證 ──
    #[error("service account 金鑰無效：{0}")]
    InvalidKey(String),

    #[error("簽署 JWT 失敗：{0}")]
    Jwt(#[from] jsonwebtoken::errors::Error),

    #[error("Google 拒絕認證：{0}")]
    Auth(String),

    // ── HTTP ──
    /// 不用 `#[from]`：下面手寫的 `From` 會先把網址拿掉（網址裡有 Sheet ID）
    #[error("連線失敗：{0}")]
    Http(reqwest::Error),

    #[error("Sheets API 回應錯誤（HTTP {status}）：{message}")]
    Api { status: u16, message: String },
}

/// 讓 `?` 能把 `reqwest::Error` 轉成 `SheetsError`。
///
/// reqwest 的錯誤訊息預設會附上請求的網址，而 batchGet 的網址是
/// `.../spreadsheets/<Sheet ID>/values:batchGet`。`without_url()` 把它拿掉，ID 就不會出現在錯誤訊息裡。
impl From<reqwest::Error> for SheetsError {
    fn from(error: reqwest::Error) -> Self {
        SheetsError::Http(error.without_url())
    }
}
