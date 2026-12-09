//! 投資頁（PLAN §4 投資）：三張卡片由上而下。
//!
//! | 子模組 | 卡片 |
//! |---|---|
//! | `allocations` | 配置：當前 vs 期望 |
//! | `rebalance` | 再平衡試算（扣掉準備金後） |
//! | `holdings` | 持倉明細：可排序，依寬度增減欄位 |

mod allocations;
mod holdings;
mod rebalance;

use eframe::egui;

use crate::data::Loaded;
use crate::ui::format::Money;
use crate::ui::layout::Breakpoint;
use crate::ui::theme::space;
use crate::ui::widgets::UiExt;

/// 投資頁自己的 UI 狀態（切換分頁再回來時要保留）。
#[derive(Debug, Default)]
pub struct State {
    /// 持倉表的排序
    pub sort: holdings::Sort,
}

/// 畫投資頁。`reserve_months` 借用 `AmoApp` 的值，和收支頁共用。
pub fn show(
    ui: &mut egui::Ui,
    loaded: &Loaded,
    state: &mut State,
    reserve_months: &mut u32,
    money: Money,
    bp: Breakpoint,
) {
    ui.card(|ui| allocations::show(ui, loaded, bp));
    ui.add_space(space::MD);
    ui.card(|ui| rebalance::show(ui, loaded, reserve_months, money));
    ui.add_space(space::MD);
    ui.card(|ui| holdings::show(ui, &loaded.data.portfolio.holdings, &mut state.sort, money));
}
