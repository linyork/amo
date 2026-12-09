//! 收支計算（PLAN §4 收支、§5）。
//!
//! | 子模組 | 負責 |
//! |---|---|
//! | [`monthly`] | 消費紀錄 → 每月合計（缺的月份補 0） |
//! | [`summary`] | 生活開銷摘要：近 12／3 月平均、本月到目前 |
//! | [`reserve`] | 可撐月數、準備金、可動用現金 |
//! | [`categories`] | 支出分類：近 12 月 vs 前 12 月、子分類下鑽 |
//!
//! 共同約定：
//! - **本月** = `today` 所在的月份，視為未完成；所有平均只算本月之前的完整月份。
//! - `today` 由呼叫端傳入（core 讀不到系統時間）。
//! - 金額單位是元（`f64`），比率是小數（`0.15` = 15%）。
//!
//! 呼叫端一律寫 `cashflow::spending_summary(…)`，不用知道它在哪個子模組：
//! 下面的 `pub use` 把子模組的公開項目「重新匯出」到 `cashflow` 這一層。

mod categories;
mod monthly;
mod reserve;
mod summary;

pub use categories::{CategoryStat, category_breakdown};
pub use monthly::{MonthTotals, monthly_totals, recent_months};
pub use reserve::{
    DEFAULT_RESERVE_MONTHS, RESERVE_MONTH_OPTIONS, Reserve, months_of_runway, reserve,
};
pub use summary::{RECENT_SPENDING_ALERT, SpendingSummary, latest_date, spending_summary};
