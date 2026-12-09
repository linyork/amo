//! 預覽截圖用的假資料（只在 `cargo test` 時編譯）。
//!
//! 🔒 全部是程式產生的假數字，和真實試算表無關。
//! 用固定的公式產生（不用亂數），每次跑出來的畫面都一樣。

use std::collections::BTreeMap;

use amo_core::model::{Allocation, AssetPoint, Holding, Portfolio, Summary, Transaction, TxKind};
use amo_sheets::SheetData;
use chrono::{DateTime, Datelike, Days, NaiveDate, Utc};

use crate::derived::Loaded;

/// 假資料的「今天」
pub fn today() -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, 12, 8).expect("合法日期")
}

/// 一份看起來像真的、但完全是編出來的資料。
pub fn loaded() -> Loaded {
    let asset_history = asset_history();
    let total_assets = asset_history.last().map_or(0.0, |p| p.total);
    let portfolio = Portfolio {
        summary: Summary {
            total_assets,
            stock_value: 5_620_000.0,
            total_gain: 812_000.0,
            gain_rate: 0.169,
            cash_total: 1_450_000.0,
            physical_assets: 320_000.0,
            receivables: 60_000.0,
            extra: BTreeMap::new(),
        },
        allocations: vec![
            allocation("現金流", 2_150_000.0, 0.29, 0.30),
            allocation("攻擊", 2_480_000.0, 0.33, 0.40),
            allocation("避險", 610_000.0, 0.08, 0.10),
            allocation("防禦", 760_000.0, 0.10, 0.05),
            allocation("現金", 1_450_000.0, 0.20, 0.15),
        ],
        holdings: vec![
            holding(
                "0050",
                "示範台灣50",
                9_000.0,
                1_310_000.0,
                1_720_000.0,
                0.313,
                0.352,
            ),
            holding(
                "0056",
                "示範高股息",
                28_000.0,
                1_020_000.0,
                1_090_000.0,
                0.069,
                0.164,
            ),
            holding(
                "006208",
                "示範市值型",
                11_000.0,
                980_000.0,
                1_240_000.0,
                0.265,
                0.301,
            ),
            holding(
                "00878",
                "示範永續高息",
                30_000.0,
                640_000.0,
                650_000.0,
                0.016,
                0.098,
            ),
            holding(
                "00679B",
                "示範美債",
                14_000.0,
                470_000.0,
                420_000.0,
                -0.106,
                -0.061,
            ),
            holding(
                "00713",
                "示範低波",
                6_000.0,
                300_000.0,
                330_000.0,
                0.100,
                0.158,
            ),
            holding(
                "00635U",
                "示範黃金",
                5_000.0,
                150_000.0,
                170_000.0,
                0.133,
                0.133,
            ),
        ],
        asset_history,
        transactions: transactions(),
    };
    let data = SheetData {
        portfolio,
        skipped_foreign_expenses: 0,
    };
    let fetched_at = DateTime::<Utc>::from_timestamp(1_796_628_600, 0).expect("合法時間");
    Loaded::new(fetched_at, data, false, today())
}

fn allocation(category: &str, value: f64, current_ratio: f64, target_ratio: f64) -> Allocation {
    Allocation {
        category: category.to_owned(),
        value,
        current_ratio,
        target_ratio,
    }
}

fn holding(
    code: &str,
    name: &str,
    shares: f64,
    total_cost: f64,
    value: f64,
    change_rate: f64,
    net_change_rate: f64,
) -> Holding {
    Holding {
        code: code.to_owned(),
        name: name.to_owned(),
        shares,
        total_cost,
        unit_cost: total_cost / shares,
        price: value / shares,
        value,
        change_rate,
        net_change_rate,
    }
}

/// 兩年的每日總資產：緩慢上升＋幾段起伏，中間有一次明顯回撤。
fn asset_history() -> Vec<AssetPoint> {
    let start = today() - Days::new(730);
    (0..730u32)
        .map(|i| {
            let t = f64::from(i);
            let trend = 6_800_000.0 + t * 1_550.0;
            let wave = (t / 23.0).sin() * 90_000.0 + (t / 7.0).sin() * 25_000.0;
            // 第 400～520 天：一段回撤再慢慢回來
            let dip = if (400..520).contains(&i) {
                -((t - 400.0) / 120.0 * std::f64::consts::PI).sin() * 650_000.0
            } else {
                0.0
            };
            AssetPoint {
                date: start + Days::new(u64::from(i)),
                total: trend + wave + dip,
            }
        })
        .collect()
}

/// 兩年的消費：每天幾筆生活支出，每月薪資，偶爾一次性支出。
fn transactions() -> Vec<Transaction> {
    const DAILY: [(&str, &str, f64); 6] = [
        ("食", "早餐", 85.0),
        ("食", "午餐", 160.0),
        ("食", "晚餐", 220.0),
        ("行", "捷運", 60.0),
        ("日用", "超市", 140.0),
        ("娛樂", "串流", 25.0),
    ];
    const MONTHLY: [(&str, &str, f64); 5] = [
        ("住", "房租", 18_000.0),
        ("住", "水電", 1_600.0),
        ("通訊", "手機", 699.0),
        ("保險", "壽險", 2_400.0),
        ("醫療", "看診", 450.0),
    ];

    let start = today() - Days::new(730);
    let mut out = Vec::new();
    for i in 0..730u64 {
        let date = start + Days::new(i);
        // 讓每天的金額有點變化，但仍是固定公式
        let jitter = 1.0 + ((i % 9) as f64 - 4.0) * 0.06;
        for (category, sub, amount) in DAILY {
            out.push(tx(date, amount * jitter, TxKind::Living, category, sub));
        }
        if date.day() == 5 {
            out.push(tx(date, 72_000.0, TxKind::Salary, "薪資", "月薪"));
            for (category, sub, amount) in MONTHLY {
                out.push(tx(date, amount, TxKind::Living, category, sub));
            }
        }
        if date.day() == 18 && date.month().is_multiple_of(3) {
            out.push(tx(date, 3_200.0, TxKind::Living, "購物", "衣服"));
        }
        if date.day() == 20 && date.month() % 5 == 1 {
            out.push(tx(date, 46_000.0, TxKind::OneOff, "旅遊", "機票"));
        }
        if date.day() == 25 && date.month() == 7 {
            out.push(tx(date, 1_200.0, TxKind::Refund, "購物", "衣服"));
        }
    }
    out
}

fn tx(date: NaiveDate, amount: f64, kind: TxKind, category: &str, sub: &str) -> Transaction {
    Transaction {
        date,
        amount,
        kind,
        category: category.to_owned(),
        subcategory: sub.to_owned(),
    }
}
