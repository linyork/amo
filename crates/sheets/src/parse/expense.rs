//! 「消費」分頁（PLAN §3.3）：依 `分析類型` 歸類，其他類型（內部轉帳、代墊往來…）略過。

use amo_core::model::{Transaction, TxKind};

use crate::cell::Grid;
use crate::error::SheetsError;

/// 分頁名稱（也用在錯誤訊息）
pub const SHEET: &str = "消費";

/// 目前只處理新台幣；其他幣別略過並計數，收支頁會提醒略過了幾筆。
const HOME_CURRENCY: &str = "TWD";

/// 「消費」分頁的解析結果。
#[derive(Debug)]
pub struct Expenses {
    pub transactions: Vec<Transaction>,
    /// 因為不是 TWD 而略過的筆數（只計算「有被歸類」的列）
    pub skipped_foreign: usize,
}

/// `分析類型` → 歸類。不在清單內的回傳 `None`（忽略）。
fn kind_of(analysis: &str) -> Option<TxKind> {
    match analysis {
        "生活支出" | "未分類" => Some(TxKind::Living),
        "退款" => Some(TxKind::Refund),
        "一次性支出" => Some(TxKind::OneOff),
        "薪資收入" => Some(TxKind::Salary),
        _ => None,
    }
}

/// 依表頭名稱找欄位，逐列歸類。分析類型不在清單內的列直接略過。
pub fn parse(grid: Grid<'_>) -> Result<Expenses, SheetsError> {
    let date = grid.find_column("日期")?;
    let amount = grid.find_column("金額")?;
    let currency = grid.find_column("幣別")?;
    let category = grid.find_column("分類")?;
    let subcategory = grid.find_column("子分類")?;
    let analysis = grid.find_column("分析類型")?;

    let mut transactions = Vec::new();
    let mut skipped_foreign = 0;
    for row in 1..grid.len() {
        // 先決定要不要這一列，再解析數字：被忽略的列格式怪怪的也不會讓整個讀取失敗
        let Some(kind) = grid.text(row, analysis).and_then(kind_of) else {
            continue;
        };
        // 幣別空白視為 TWD
        if grid.text(row, currency).is_some_and(|c| c != HOME_CURRENCY) {
            skipped_foreign += 1;
            continue;
        }
        transactions.push(Transaction {
            date: grid.date(row, date)?,
            amount: grid.number(row, amount)?,
            kind,
            category: grid.text(row, category).unwrap_or_default().to_owned(),
            subcategory: grid.text(row, subcategory).unwrap_or_default().to_owned(),
        });
    }
    Ok(Expenses {
        transactions,
        skipped_foreign,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cell::rows;
    use serde_json::json;

    fn header() -> serde_json::Value {
        json!([
            "日期",
            "時間",
            "收支",
            "金額",
            "幣別",
            "分類",
            "子分類",
            "帳戶",
            "備註",
            "分析類型",
            "計入支出"
        ])
    }

    #[test]
    fn maps_analysis_types_and_skips_others() {
        let data = rows(json!([
            header(),
            [
                "2026-11-01",
                "12:00",
                "支出",
                160,
                "TWD",
                "食",
                "午餐",
                "現金",
                "",
                "生活支出",
                true
            ],
            [
                "2026-11-02",
                "12:00",
                "支出",
                80,
                "TWD",
                "食",
                "",
                "現金",
                "",
                "未分類",
                true
            ],
            [
                "2026-11-03",
                "12:00",
                "收入",
                200,
                "TWD",
                "購物",
                "退貨",
                "信用卡",
                "",
                "退款",
                true
            ],
            [
                "2026-11-04",
                "12:00",
                "支出",
                30000,
                "TWD",
                "住",
                "家電",
                "信用卡",
                "",
                "一次性支出",
                true
            ],
            [
                "2026-11-05",
                "06:44",
                "收入",
                50000,
                "TWD",
                "工資",
                "",
                "薪資戶",
                "",
                "薪資收入",
                false
            ],
            [
                "2026-11-05",
                "07:52",
                "支出",
                500,
                "TWD",
                "其他",
                "自動加值",
                "信用卡",
                "",
                "內部轉帳",
                false
            ],
            [
                "2026-11-05",
                "13:38",
                "支出",
                160,
                "TWD",
                "代付",
                "",
                "現金",
                "",
                "代墊往來",
                false
            ]
        ]));
        let e = parse(Grid::new(SHEET, &data)).expect("應能解析");
        let kinds: Vec<TxKind> = e.transactions.iter().map(|t| t.kind).collect();
        assert_eq!(
            kinds,
            [
                TxKind::Living,
                TxKind::Living,
                TxKind::Refund,
                TxKind::OneOff,
                TxKind::Salary
            ]
        );
        assert_eq!(e.transactions[0].subcategory, "午餐");
        assert_eq!(e.transactions[1].subcategory, "");
        assert_eq!(e.skipped_foreign, 0);
    }

    #[test]
    fn skips_and_counts_foreign_currency() {
        let data = rows(json!([
            header(),
            [
                "2026-11-01",
                "",
                "支出",
                10,
                "JPY",
                "食",
                "",
                "",
                "",
                "生活支出"
            ],
            [
                "2026-11-01",
                "",
                "支出",
                20,
                "USD",
                "其他",
                "",
                "",
                "",
                "內部轉帳"
            ],
            [
                "2026-11-02",
                "",
                "支出",
                30,
                "",
                "食",
                "",
                "",
                "",
                "生活支出"
            ]
        ]));
        let e = parse(Grid::new(SHEET, &data)).expect("應能解析");
        // JPY 生活支出 → 略過並計數；USD 內部轉帳本來就忽略，不計數；幣別空白當 TWD
        assert_eq!(e.skipped_foreign, 1);
        assert_eq!(e.transactions.len(), 1);
        assert_eq!(e.transactions[0].amount, 30.0);
    }

    #[test]
    fn ignored_rows_may_be_malformed() {
        let data = rows(json!([
            header(),
            [
                "壞掉的日期",
                "",
                "支出",
                "壞掉的金額",
                "TWD",
                "",
                "",
                "",
                "",
                "內部轉帳"
            ]
        ]));
        let e = parse(Grid::new(SHEET, &data)).expect("被忽略的列不影響解析");
        assert!(e.transactions.is_empty());
    }

    #[test]
    fn bad_amount_on_counted_row_is_an_error() {
        let data = rows(json!([
            header(),
            [
                "2026-11-01",
                "",
                "支出",
                "一百",
                "TWD",
                "食",
                "",
                "",
                "",
                "生活支出"
            ]
        ]));
        let err = parse(Grid::new(SHEET, &data)).expect_err("應該失敗");
        assert_eq!(err.to_string(), "「消費」D2 應該是數字，實際是「一百」");
    }
}
