//! 支出分類的 UI 狀態：目前下鑽到哪個分類，以及子分類的計算快取。

use amo_core::cashflow::{CategoryStat, category_breakdown};
use chrono::{DateTime, NaiveDate, Utc};

use crate::data::Loaded;

#[derive(Debug, Default)]
pub struct State {
    /// 目前下鑽的分類，例如 `"食"`；`None` = 全部分類。
    ///
    /// 存 `String`（擁有）而不是 `&str`（借用 `Loaded` 裡的名稱）：State 是 `AmoApp` 的欄位，
    /// 如果它借用 `Loaded`，`AmoApp` 就得帶生命週期參數，而且 `Loaded` 和它在同一個 struct 裡
    /// → 自我參照（struct 的欄位借用同一個 struct 的另一個欄位），Rust 不允許。
    /// 點一下複製一個幾個字的名稱，是最簡單也正確的做法。
    pub(super) drill: Option<String>,
    cache: Option<SubCache>,
}

/// 子分類的計算結果，以及它是用什麼條件算出來的。
#[derive(Debug)]
struct SubCache {
    category: String,
    fetched_at: DateTime<Utc>,
    today: NaiveDate,
    stats: Vec<CategoryStat>,
}

impl SubCache {
    /// 條件都一樣才能沿用。用借用來比，每一幀檢查時不需要複製任何字串。
    fn matches(&self, category: &str, fetched_at: DateTime<Utc>, today: NaiveDate) -> bool {
        self.category == category && self.fetched_at == fetched_at && self.today == today
    }
}

impl State {
    /// 目前要顯示的那一層：全部分類，或某個分類底下的子分類。
    ///
    /// 回傳的切片可能借自 `loaded`（第一層），也可能借自 `self`（子分類快取），
    /// 所以兩個參數和回傳值用同一個生命週期 `'a` 綁在一起。
    pub(super) fn current<'a>(&'a mut self, loaded: &'a Loaded) -> &'a [CategoryStat] {
        let Some(category) = &self.drill else {
            return &loaded.derived.categories;
        };
        let (fetched_at, today) = (loaded.fetched_at, loaded.derived.today);
        // is_some_and：有快取「而且」條件相同 → 可以沿用
        let fresh = self
            .cache
            .as_ref()
            .is_some_and(|cache| cache.matches(category, fetched_at, today));
        if !fresh {
            self.cache = None;
        }
        // get_or_insert_with：是 None 才呼叫閉包算一份放進去，然後借出裡面的值
        let cache = self.cache.get_or_insert_with(|| SubCache {
            stats: category_breakdown(&loaded.data.portfolio.transactions, today, Some(category)),
            // 只有真的要重算時才複製分類名稱
            category: category.clone(),
            fetched_at,
            today,
        });
        &cache.stats
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use amo_core::model::{Portfolio, Summary, Transaction, TxKind};
    use amo_sheets::SheetData;
    use std::collections::BTreeMap;

    fn date(y: i32, m: u32, d: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, d).expect("合法日期")
    }

    fn tx(category: &str, subcategory: &str, amount: f64) -> Transaction {
        Transaction {
            date: date(2026, 11, 3),
            amount,
            kind: TxKind::Living,
            category: category.to_owned(),
            subcategory: subcategory.to_owned(),
        }
    }

    fn loaded(fetched_at: DateTime<Utc>) -> Loaded {
        let portfolio = Portfolio {
            summary: Summary {
                total_assets: 0.0,
                stock_value: 0.0,
                total_gain: 0.0,
                gain_rate: 0.0,
                cash_total: 0.0,
                physical_assets: 0.0,
                receivables: 0.0,
                extra: BTreeMap::new(),
            },
            allocations: vec![],
            holdings: vec![],
            asset_history: vec![],
            transactions: vec![
                tx("食", "早餐", 100.0),
                tx("食", "午餐", 300.0),
                tx("行", "捷運", 50.0),
            ],
        };
        let data = SheetData {
            portfolio,
            skipped_foreign_expenses: 0,
        };
        Loaded::new(fetched_at, data, false, date(2026, 12, 8))
    }

    fn names(stats: &[CategoryStat]) -> Vec<&str> {
        stats.iter().map(|s| s.name.as_str()).collect()
    }

    #[test]
    fn top_level_then_drill_down() {
        let loaded = loaded(DateTime::<Utc>::MIN_UTC);
        let mut state = State::default();
        assert_eq!(names(state.current(&loaded)), ["食", "行"]);

        state.drill = Some("食".to_owned());
        assert_eq!(names(state.current(&loaded)), ["午餐", "早餐"]);
    }

    #[test]
    fn cache_is_reused_then_invalidated() {
        let first = loaded(DateTime::<Utc>::MIN_UTC);
        let mut state = State {
            drill: Some("食".to_owned()),
            cache: None,
        };
        state.current(&first);
        let cached_at = state.cache.as_ref().map(|c| c.fetched_at);
        assert_eq!(cached_at, Some(DateTime::<Utc>::MIN_UTC));

        // 換了一個分類 → 重算
        state.drill = Some("行".to_owned());
        assert_eq!(names(state.current(&first)), ["捷運"]);

        // 資料重新整理（抓取時間不同）→ 重算
        let refreshed = loaded(DateTime::<Utc>::MAX_UTC);
        state.current(&refreshed);
        let cached_at = state.cache.as_ref().map(|c| c.fetched_at);
        assert_eq!(cached_at, Some(DateTime::<Utc>::MAX_UTC));
    }
}
