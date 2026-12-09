//! 各頁的畫面。≈ Laravel 的 View（但 egui 每一幀重畫，頁面也直接處理點擊）。
//!
//! 每一頁都是一個 `show(ui, loaded, state, …)` 函式：
//! - `loaded`：唯讀的資料（[`crate::data::Loaded`]）
//! - `state`：這一頁自己的 UI 狀態（排序、下鑽、期間），存在 `AmoApp`，切頁回來還在
//!
//! | 子模組 | 內容 |
//! |---|---|
//! | [`overview`] | 總覽：數字卡片、總資產走勢、回撤 |
//! | [`invest`] | 投資：配置、再平衡、持倉 |
//! | [`cashflow`] | 收支：開銷摘要、每月長條圖、準備金、支出分類 |
//! | [`settings`] | 設定：顯示選項、試算表連線 |
//! | [`header`] | 每頁標題下方那一行摘要 |
//! | [`reserve`] | 準備金月數選擇器（投資、收支兩頁共用） |

pub mod cashflow;
pub mod header;
pub mod invest;
pub mod overview;
pub mod reserve;
pub mod settings;
