//! 讀取 Google 試算表「資產管理」，轉成 [`amo_core`] 的資料（唯讀）。
//!
//! 流程：`config`（本機設定檔）→ `auth`（service account 換 access token）
//! → `client`（呼叫 batchGet）→ `parse`（JSON → core 的 struct）。
//!
//! 對外只公開「讀設定、抓資料、解析」需要的東西；認證細節、儲存格轉換都是內部實作。

mod auth;
mod cell;
mod client;
pub mod config;
pub mod error;
mod parse;

pub use crate::auth::check_key_file;
pub use crate::client::fetch_portfolio;
pub use crate::config::Config;
pub use crate::error::SheetsError;
pub use crate::parse::{RANGES, SheetData, parse_batch_get};
