//! 花費預算：使用者自己列的每月固定花費、年度大額開銷。
//!
//! 財務自由進度的「每月花費」可以來自消費紀錄（過去實際花的），也可以來自這份預算（打算怎麼花）。
//! 預算是使用者在 app 裡輸入、存在本機的；這裡只放資料長什麼樣和怎麼加總，讀寫檔案是 app 的事。

use serde::{Deserialize, Serialize};

/// 每月項目、年度項目各最多幾個
pub const MAX_ITEMS: usize = 10;

/// 預算的一個項目，例如「房租 25,000」。
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct BudgetItem {
    pub name: String,
    pub amount: f64,
}

impl BudgetItem {
    pub fn new(name: &str, amount: f64) -> Self {
        BudgetItem {
            name: name.to_owned(),
            amount,
        }
    }

    /// 要不要算進小計：有名稱、金額是大於 0 的正常數字。
    /// 名稱空白的是還沒填完的列；金額 0 的是先列著、還沒決定的項目（例如預設的「旅遊預算」）。
    pub fn counts(&self) -> bool {
        !self.name.trim().is_empty() && self.amount.is_finite() && self.amount > 0.0
    }

    /// 完全空白的列（沒名稱、沒金額）。存檔時丟掉。
    fn is_blank(&self) -> bool {
        // 金額「不是正數」要連 NaN 一起算進來：NaN <= 0.0 是 false，所以另外檢查
        self.name.trim().is_empty() && (self.amount.is_nan() || self.amount <= 0.0)
    }
}

/// 整份預算。
///
/// `#[serde(default)]`：檔案裡少了某一段（例如只寫了 `[[monthly]]`）時，那一段當成空的，不算錯誤。
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Budget {
    /// 每月固定花費
    #[serde(default)]
    pub monthly: Vec<BudgetItem>,
    /// 年度大額開銷
    #[serde(default)]
    pub yearly: Vec<BudgetItem>,
}

impl Budget {
    /// 第一次打開設定時的起始內容：年度先列兩個常見項目，金額讓使用者填。
    pub fn starter() -> Self {
        Budget {
            monthly: Vec::new(),
            yearly: vec![
                BudgetItem::new("旅遊預算", 0.0),
                BudgetItem::new("保險費", 0.0),
            ],
        }
    }

    /// 每月小計
    pub fn monthly_subtotal(&self) -> f64 {
        subtotal(&self.monthly)
    }

    /// 年度大額開銷小計
    pub fn yearly_subtotal(&self) -> f64 {
        subtotal(&self.yearly)
    }

    /// 預估年總開銷 = 每月小計 × 12 ＋ 年度小計
    pub fn yearly_total(&self) -> f64 {
        self.monthly_subtotal() * 12.0 + self.yearly_subtotal()
    }

    /// 換算成每月花費（年總開銷 ÷ 12）。什麼都沒填（總額是 0）時是 `None`。
    pub fn monthly_spending(&self) -> Option<f64> {
        Some(self.yearly_total() / 12.0).filter(|&m| m > 0.0)
    }

    /// 存檔用：丟掉完全空白的列，最多各留 [`MAX_ITEMS`] 個。
    pub fn cleaned(&self) -> Budget {
        let keep = |items: &[BudgetItem]| -> Vec<BudgetItem> {
            items
                .iter()
                .filter(|item| !item.is_blank())
                .take(MAX_ITEMS)
                .cloned()
                .collect()
        };
        Budget {
            monthly: keep(&self.monthly),
            yearly: keep(&self.yearly),
        }
    }
}

fn subtotal(items: &[BudgetItem]) -> f64 {
    items
        .iter()
        .filter(|item| item.counts())
        .map(|item| item.amount)
        .sum()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_util::assert_close;

    fn sample() -> Budget {
        Budget {
            monthly: vec![
                BudgetItem::new("房租", 25_000.0),
                BudgetItem::new("餐費", 15_000.0),
            ],
            yearly: vec![
                BudgetItem::new("旅遊預算", 120_000.0),
                BudgetItem::new("保險費", 60_000.0),
            ],
        }
    }

    #[test]
    fn subtotals_and_yearly_total() {
        let b = sample();
        assert_close(b.monthly_subtotal(), 40_000.0);
        assert_close(b.yearly_subtotal(), 180_000.0);
        assert_close(b.yearly_total(), 40_000.0 * 12.0 + 180_000.0);
        assert_close(b.monthly_spending().expect("有填"), 55_000.0);
    }

    #[test]
    fn unfinished_rows_do_not_count() {
        let mut b = sample();
        b.monthly.push(BudgetItem::new("", 9_999.0)); // 沒名稱
        b.monthly.push(BudgetItem::new("交通", 0.0)); // 還沒填金額
        b.monthly.push(BudgetItem::new("壞掉", f64::NAN));
        b.monthly.push(BudgetItem::new("退款", -500.0));
        assert_close(b.monthly_subtotal(), 40_000.0);
    }

    #[test]
    fn empty_budget_has_no_monthly_spending() {
        assert_eq!(Budget::default().monthly_spending(), None);
        assert_eq!(Budget::starter().monthly_spending(), None);
    }

    #[test]
    fn cleaned_drops_blank_rows_but_keeps_named_placeholders() {
        let mut b = Budget::starter();
        b.monthly.push(BudgetItem::default());
        b.monthly.push(BudgetItem::new("房租", 25_000.0));
        let cleaned = b.cleaned();
        assert_eq!(cleaned.monthly, vec![BudgetItem::new("房租", 25_000.0)]);
        // 「旅遊預算 0」有名稱，留著讓使用者之後填
        assert_eq!(cleaned.yearly.len(), 2);
    }

    #[test]
    fn cleaned_caps_at_max_items() {
        let b = Budget {
            monthly: (0..15)
                .map(|i| BudgetItem::new(&format!("項目{i}"), 1_000.0))
                .collect(),
            yearly: Vec::new(),
        };
        assert_eq!(b.cleaned().monthly.len(), MAX_ITEMS);
    }
}
