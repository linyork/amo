//! 三個分頁籤。

/// `#[derive(...)]` 讓編譯器自動幫你產生這些 trait 的實作：
/// - `Debug`：可以 `{:?}` 印出來（測試失敗時要用）
/// - `Clone, Copy`：`Tab` 很小（只是一個標記），複製比借用還便宜，所以允許隱式複製
/// - `PartialEq, Eq`：可以用 `==` 比較（`selectable_value` 需要）
/// - `Default`：`Tab::default()` 會是標了 `#[default]` 的那個
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Tab {
    #[default]
    Overview,
    Invest,
    Cashflow,
}

impl Tab {
    /// 分頁籤的顯示順序：總覽 → 投資 → 收支
    pub const ALL: [Tab; 3] = [Tab::Overview, Tab::Invest, Tab::Cashflow];

    /// 分頁籤上的中文標題。
    ///
    /// 回傳 `&'static str`：字串字面值寫死在執行檔裡，借出去不用配置記憶體；
    /// 參數用 `self`（而非 `&self`）是因為 `Tab` 是 `Copy`，傳值跟傳參考一樣便宜。
    pub fn label(self) -> &'static str {
        match self {
            Tab::Overview => "總覽",
            Tab::Invest => "投資",
            Tab::Cashflow => "收支",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_is_overview() {
        assert_eq!(Tab::default(), Tab::Overview);
    }

    #[test]
    fn all_is_in_display_order() {
        assert_eq!(Tab::ALL, [Tab::Overview, Tab::Invest, Tab::Cashflow]);
    }

    #[test]
    fn labels_are_chinese() {
        assert_eq!(Tab::Overview.label(), "總覽");
        assert_eq!(Tab::Invest.label(), "投資");
        assert_eq!(Tab::Cashflow.label(), "收支");
    }

    #[test]
    fn labels_are_unique() {
        let labels: Vec<&str> = Tab::ALL.iter().map(|tab| tab.label()).collect();
        for (i, a) in labels.iter().enumerate() {
            for b in &labels[i + 1..] {
                assert_ne!(a, b, "分頁標題重複：{a}");
            }
        }
    }
}
