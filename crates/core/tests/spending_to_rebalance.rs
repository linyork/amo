//! 整合測試：從「消費紀錄」一路算到「再平衡建議」。
//!
//! 和 `src/` 裡的單元測試不同，這裡站在**外部使用者**的角度：
//! 只能 `use amo_core::…` 公開的東西，把好幾個模組串起來，就像 app 實際在用的那樣：
//!
//! 消費紀錄 → 每月彙總 → 生活開銷摘要 → 可撐月數、準備金 → 再平衡
//!
//! 情境（全部是假資料）：今天是 2026-12-09。
//! - 2024-12 ～ 2026-11 每個月：住 20,000、食 10,000
//! - 但最近 3 個月（2026-09 ～ 11）食變成 17,800；其中 10 月是 20,800 再退款 3,000
//! - 一次性支出：2025-06 旅遊 50,000（超過 12 個月前）、2026-06 旅遊 120,000
//! - 本月（12 月，還沒過完）：12/03 食 8,000
//! - 每月薪資 60,000（收入，不能算進支出）

mod common;

use amo_core::allocation::{self, CASH_CATEGORY};
use amo_core::cashflow::{self, MonthTotals};
use amo_core::model::{Allocation, Transaction, TxKind};
use amo_core::month::YearMonth;
use chrono::NaiveDate;
use common::{assert_close, d, tx};

const TODAY: &str = "2026-12-09";

/// 情境裡的全部消費紀錄。
fn household() -> Vec<Transaction> {
    let mut txs = Vec::new();
    // through：從 2024-12 逐月走到 2026-11（含頭尾）
    for month in YearMonth::new(2024, 12).through(YearMonth::new(2026, 11)) {
        let day5 = NaiveDate::from_ymd_opt(month.year(), month.month(), 5)
            .expect("每個月都有 5 號")
            .to_string();
        let recent_three = month >= YearMonth::new(2026, 9);
        let food = match (recent_three, month == YearMonth::new(2026, 10)) {
            (true, true) => 20_800.0,
            (true, false) => 17_800.0,
            (false, _) => 10_000.0,
        };
        txs.push(tx(&day5, 20_000.0, TxKind::Living, "住"));
        txs.push(tx(&day5, food, TxKind::Living, "食"));
        txs.push(tx(&day5, 60_000.0, TxKind::Salary, "薪資"));
    }
    txs.push(tx("2026-10-20", 3_000.0, TxKind::Refund, "食"));
    txs.push(tx("2025-06-15", 50_000.0, TxKind::OneOff, "旅遊"));
    txs.push(tx("2026-06-15", 120_000.0, TxKind::OneOff, "旅遊"));
    txs.push(tx("2026-12-03", 8_000.0, TxKind::Living, "食"));
    txs
}

fn months() -> Vec<MonthTotals> {
    cashflow::monthly_totals(&household(), d(TODAY))
}

#[test]
fn monthly_totals_cover_every_month_up_to_today() {
    let months = months();
    // 2024-12 ～ 2026-12：25 個月，本月也有一列
    assert_eq!(months.len(), 25);
    assert_eq!(
        months.first().map(|m| m.month),
        Some(YearMonth::new(2024, 12))
    );
    assert_eq!(
        months.last().map(|m| m.month),
        Some(YearMonth::new(2026, 12))
    );
}

#[test]
fn spending_summary_uses_complete_months_only() {
    let summary = cashflow::spending_summary(&months(), d(TODAY));

    // 近 12 個完整月（2025-12 ～ 2026-11）：9 個月 30,000 ＋ 3 個月 37,800
    let avg_12 = summary.avg_12.expect("有完整月份");
    assert_close(avg_12, (9.0 * 30_000.0 + 3.0 * 37_800.0) / 12.0); // 31,950
    // 10 月：20,000 ＋ 20,800 − 退款 3,000 = 37,800，和 9、11 月一樣
    assert_close(summary.avg_3.expect("有完整月份"), 37_800.0);
    // 只算近 12 月內的一次性支出：2025-06 那筆不算
    assert_close(summary.one_off_12, 120_000.0);
    // 本月到目前：只有 12/03 那筆；薪資不算支出
    assert_close(summary.month_to_date, 8_000.0);
    // 37,800 ÷ 31,950 − 1 ≈ +18.3%，超過 15% 要警示
    assert!(summary.is_spending_up());
}

#[test]
fn runway_reserve_and_rebalance_chain_together() {
    let cash_total = 1_000_000.0;
    let avg_12 = cashflow::spending_summary(&months(), d(TODAY)).avg_12;

    // 可撐月數 = 1,000,000 ÷ 31,950
    let runway = cashflow::months_of_runway(cash_total, avg_12).expect("平均大於 0");
    assert_close(runway, 1_000_000.0 / 31_950.0);

    // 準備金 12 個月 = 383,400；可動用現金 = 616,600
    let reserve = cashflow::reserve(cash_total, avg_12, cashflow::DEFAULT_RESERVE_MONTHS);
    assert_close(reserve.amount, 383_400.0);
    assert_close(reserve.available_cash, 616_600.0);

    // 把準備金交給再平衡：總額 = 4,000,000 − 383,400 = 3,616,600
    let allocations = vec![
        allocation_row("攻擊", 2_000_000.0, 0.48),
        allocation_row("防禦", 1_000_000.0, 0.32),
        allocation_row(CASH_CATEGORY, cash_total, 0.20),
    ];
    let rows = allocation::rebalance(&allocations, reserve.amount);

    let cash = rows
        .iter()
        .find(|r| r.category == CASH_CATEGORY)
        .expect("有現金類");
    // 現金類的現值要先扣準備金
    assert_close(cash.current, reserve.available_cash);
    assert_close(cash.target, 3_616_600.0 * 0.20);

    // 不變量：買進和賣出剛好抵銷（錢只是在類別之間移動）
    let net: f64 = rows.iter().map(|r| r.adjustment).sum();
    assert_close(net, 0.0);
}

#[test]
fn largest_gap_points_to_the_most_off_target_category() {
    // 當前占比 50% / 25% / 25%，期望 48% / 32% / 20%：差距 +2、−7、+5 個百分點
    let allocations = vec![
        allocation_row("攻擊", 2_000_000.0, 0.48),
        allocation_row("防禦", 1_000_000.0, 0.32),
        allocation_row(CASH_CATEGORY, 1_000_000.0, 0.20),
    ];
    let gap = allocation::largest_gap(&allocations).expect("有配置");
    assert_eq!(gap.allocation.category, "防禦");
    assert_close(gap.gap_points, -7.0);
    assert!(gap.is_alert());
}

#[test]
fn category_breakdown_compares_with_previous_year() {
    let stats = cashflow::category_breakdown(&household(), d(TODAY), None);
    let names: Vec<&str> = stats.iter().map(|s| s.name.as_str()).collect();
    // 只算生活支出：薪資、旅遊（一次性）都不會出現；依近 12 月合計由大到小
    assert_eq!(names, ["住", "食"]);

    let (housing, food) = (&stats[0], &stats[1]);
    assert_close(housing.recent_total, 240_000.0);
    // 食：9 個月 10,000 ＋ 3 個月 17,800（退款已扣）
    assert_close(food.recent_total, 143_400.0);
    assert_close(housing.share + food.share, 1.0);
    // 住和前 12 月一樣；食比前 12 月（120,000）多 19.5%
    assert_close(housing.change.expect("前 12 月資料完整"), 0.0);
    assert_close(food.change.expect("前 12 月資料完整"), 0.195);
}

/// 配置表的一列：當前占比依 4,000,000 的總額算
fn allocation_row(category: &str, value: f64, target_ratio: f64) -> Allocation {
    Allocation {
        category: category.to_owned(),
        value,
        current_ratio: value / 4_000_000.0,
        target_ratio,
    }
}
