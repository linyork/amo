//! 投資：配置差距、再平衡、占股票比（PLAN §4 投資、§5）。
//!
//! 這裡的結果 struct 都「借用」原本的 `Allocation`／`Holding`，不複製名稱字串，
//! 所以 struct 本身要帶生命週期參數 `<'a>`：它不能活得比被借用的 `Portfolio` 久。

use crate::model::{Allocation, Holding};

// ── 配置差距 ───────────────────────────────────────────────

/// 差距達到這麼多個百分點就用警示色。
pub const GAP_ALERT_POINTS: f64 = 5.0;

/// 某一類的配置差距。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AllocationGap<'a> {
    pub allocation: &'a Allocation,
    /// (當前占比 − 期望占比) × 100，四捨五入到小數 2 位；正數 = 超配
    pub gap_points: f64,
}

impl AllocationGap<'_> {
    /// |差距| ≥ 5 個百分點
    pub fn is_alert(&self) -> bool {
        self.gap_points.abs() >= GAP_ALERT_POINTS
    }
}

/// 配置差距百分點 = (當前占比 − 期望占比) × 100，四捨五入到小數 2 位。
pub fn gap_points(allocation: &Allocation) -> f64 {
    round2((allocation.current_ratio - allocation.target_ratio) * 100.0)
}

fn round2(x: f64) -> f64 {
    (x * 100.0).round() / 100.0
}

/// 每一類的差距，順序同配置表。
pub fn allocation_gaps(allocations: &[Allocation]) -> Vec<AllocationGap<'_>> {
    allocations
        .iter()
        .map(|allocation| AllocationGap {
            allocation,
            gap_points: gap_points(allocation),
        })
        .collect()
}

/// 偏離期望最多的類別（看絕對值；同值時取配置表上較前面的）。給頂部摘要用。
pub fn largest_gap(allocations: &[Allocation]) -> Option<AllocationGap<'_>> {
    allocation_gaps(allocations).into_iter().reduce(|best, g| {
        if g.gap_points.abs() > best.gap_points.abs() {
            g
        } else {
            best
        }
    })
}

// ── 再平衡 ─────────────────────────────────────────────────

/// 配置表裡代表「現金」的類別名稱：再平衡時它的現值要先扣掉準備金。
pub const CASH_CATEGORY: &str = "現金";

/// 再平衡試算的一列。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RebalanceRow<'a> {
    pub category: &'a str,
    /// 現值（現金類已扣掉準備金）
    pub current: f64,
    /// 目標值 = 總額 × 期望占比
    pub target: f64,
    /// 調整 = 目標值 − 現值；正數 = 要買進／補足
    pub adjustment: f64,
}

/// 再平衡：
/// - 總額 = 各類價值加總 − 準備金
/// - 現金類的現值先扣準備金
/// - 目標值 = 總額 × 期望占比；調整 = 目標值 − 現值
pub fn rebalance(allocations: &[Allocation], reserve: f64) -> Vec<RebalanceRow<'_>> {
    let total: f64 = allocations.iter().map(|a| a.value).sum::<f64>() - reserve;
    allocations
        .iter()
        .map(|a| {
            let current = if a.category == CASH_CATEGORY {
                a.value - reserve
            } else {
                a.value
            };
            let target = total * a.target_ratio;
            RebalanceRow {
                category: &a.category,
                current,
                target,
                adjustment: target - current,
            }
        })
        .collect()
}

// ── 持倉 ───────────────────────────────────────────────────

/// 持倉明細表的一列。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HoldingRow<'a> {
    pub holding: &'a Holding,
    /// 占股票比 = 單檔當前價值 ÷ 所有持倉當前價值合計
    pub weight: f64,
}

/// 持倉明細，預設依市值由大到小。（點欄位標題換排序是 P5 的事）
pub fn holding_rows(holdings: &[Holding]) -> Vec<HoldingRow<'_>> {
    let total: f64 = holdings.iter().map(|h| h.value).sum();
    let mut rows: Vec<HoldingRow<'_>> = holdings
        .iter()
        .map(|holding| HoldingRow {
            holding,
            weight: if total != 0.0 {
                holding.value / total
            } else {
                0.0
            },
        })
        .collect();
    rows.sort_by(|a, b| b.holding.value.total_cmp(&a.holding.value));
    rows
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_util::assert_close;

    fn alloc(category: &str, value: f64, current: f64, target: f64) -> Allocation {
        Allocation {
            category: category.to_owned(),
            value,
            current_ratio: current,
            target_ratio: target,
        }
    }

    /// 總值 1,000 萬的假配置。期望占比加總 = 100%。
    fn sample() -> Vec<Allocation> {
        vec![
            alloc("現金流", 3_100_000.0, 0.31, 0.30),
            alloc("攻擊", 3_500_000.0, 0.35, 0.40),
            alloc("避險", 800_000.0, 0.08, 0.08),
            alloc("防禦", 300_000.0, 0.03, 0.07),
            alloc("現金", 2_300_000.0, 0.23, 0.15),
        ]
    }

    // ── 配置差距 ─────────────────────────────────────────

    #[test]
    fn gap_points_is_rounded_to_two_decimals() {
        // (0.2960 − 0.30) × 100 = −0.4000000000000036 → −0.4
        assert_eq!(gap_points(&alloc("現金流", 0.0, 0.2960, 0.30)), -0.4);
        // 0.123456 − 0.1 = 2.3456 個百分點 → 2.35
        assert_eq!(gap_points(&alloc("攻擊", 0.0, 0.123456, 0.10)), 2.35);
    }

    #[test]
    fn alert_at_five_points_either_direction() {
        let allocations = sample();
        let alerts: Vec<(&str, bool)> = allocation_gaps(&allocations)
            .iter()
            .map(|g| (g.allocation.category.as_str(), g.is_alert()))
            .collect();
        assert_eq!(
            alerts,
            [
                ("現金流", false), // +1
                ("攻擊", true),    // −5：剛好 5 也算
                ("避險", false),   // 0
                ("防禦", false),   // −4
                ("現金", true),    // +8
            ]
        );
    }

    #[test]
    fn largest_gap_uses_absolute_value() {
        let allocations = sample();
        let g = largest_gap(&allocations).expect("非空");
        assert_eq!(g.allocation.category, "現金");
        assert_close(g.gap_points, 8.0);

        let only_under = [
            alloc("攻擊", 0.0, 0.30, 0.40),
            alloc("現金", 0.0, 0.20, 0.15),
        ];
        let g = largest_gap(&only_under).expect("非空");
        assert_eq!(g.allocation.category, "攻擊"); // −10 比 +5 偏得多
    }

    #[test]
    fn largest_gap_of_nothing_is_none() {
        assert_eq!(largest_gap(&[]), None);
    }

    // ── 再平衡 ───────────────────────────────────────────

    #[test]
    fn rebalance_deducts_reserve_from_total_and_cash() {
        let allocations = sample();
        let rows = rebalance(&allocations, 300_000.0);
        // 總額 = 1,000 萬 − 30 萬 = 970 萬
        let cash = rows
            .iter()
            .find(|r| r.category == "現金")
            .expect("有現金類");
        assert_close(cash.current, 2_000_000.0);
        assert_close(cash.target, 9_700_000.0 * 0.15);
        assert_close(cash.adjustment, 1_455_000.0 - 2_000_000.0);

        let attack = rows
            .iter()
            .find(|r| r.category == "攻擊")
            .expect("有攻擊類");
        assert_close(attack.current, 3_500_000.0);
        assert_close(attack.adjustment, 3_880_000.0 - 3_500_000.0);
    }

    #[test]
    fn rebalance_adjustments_sum_to_zero() {
        // 期望占比加總 100% 時，買進與賣出應該剛好抵銷
        let allocations = sample();
        let sum: f64 = rebalance(&allocations, 300_000.0)
            .iter()
            .map(|r| r.adjustment)
            .sum();
        assert_close(sum, 0.0);
    }

    #[test]
    fn rebalance_without_reserve() {
        let allocations = sample();
        let rows = rebalance(&allocations, 0.0);
        let defense = rows
            .iter()
            .find(|r| r.category == "防禦")
            .expect("有防禦類");
        assert_close(defense.target, 700_000.0);
        assert_close(defense.adjustment, 400_000.0);
    }

    // ── 持倉 ─────────────────────────────────────────────

    fn holding(code: &str, value: f64) -> Holding {
        Holding {
            code: code.to_owned(),
            name: String::new(),
            shares: 0.0,
            total_cost: 0.0,
            unit_cost: 0.0,
            price: 0.0,
            value,
            change_rate: 0.0,
            net_change_rate: 0.0,
        }
    }

    #[test]
    fn holding_rows_sorted_by_value_with_weights() {
        let holdings = [
            holding("0056", 1_000_000.0),
            holding("009826", 3_000_000.0),
            holding("00679B", 1_000_000.0),
        ];
        let rows = holding_rows(&holdings);
        let codes: Vec<&str> = rows.iter().map(|r| r.holding.code.as_str()).collect();
        // 同市值保持原順序（sort_by 是穩定排序）
        assert_eq!(codes, ["009826", "0056", "00679B"]);
        assert_close(rows[0].weight, 0.6);
        assert_close(rows.iter().map(|r| r.weight).sum(), 1.0);
    }

    #[test]
    fn holding_rows_with_zero_total_have_zero_weight() {
        let holdings = [holding("0056", 0.0)];
        assert_close(holding_rows(&holdings)[0].weight, 0.0);
    }
}
