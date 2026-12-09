//! 資料層：資料從哪裡來、存在哪裡、進來後先算好什麼。≈ Laravel 的 Repository＋快取。
//!
//! | 子模組 | 負責 |
//! |---|---|
//! | [`fetch`] | 在背景 thread 呼叫 `amo_sheets` 抓最新資料，不卡住畫面 |
//! | [`cache`] | 把上次抓到的資料存成本機 JSON，下次啟動先顯示 |
//! | [`loaded`] | 畫面用的那份資料（[`Loaded`]）＋進來時一次算好的衍生值（`Derived`） |
//!
//! 這一層不畫任何東西；`pages` 只透過 [`Loaded`] 讀資料。

pub mod cache;
pub mod fetch;
mod loaded;

pub use loaded::Loaded;
