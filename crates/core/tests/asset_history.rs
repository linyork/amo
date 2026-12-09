//! 整合測試：從「每日快照」到走勢、回撤與資料健康檢查。
//!
//! 每日快照 → 整理成每天一筆 → 期間變化、回撤摘要
//!                           ↘ 健康檢查（快照、消費多久沒更新）
//!
//! 情境（全部是假資料）：總資產 100 萬 → 3 月漲到 125 萬 → 6 月跌回 100 萬 → 12 月創新高 130 萬。
//! 3/1 那天快照跑了兩次（120 萬、125 萬），要取最後一筆。

mod common;

use amo_core::health::{self, Issue};
use amo_core::model::{AssetPoint, TxKind};
use amo_core::trend::{self, Period};
use common::{assert_close, d, tx};

fn snapshots() -> Vec<AssetPoint> {
    [
        ("2026-01-01", 1_000_000.0),
        ("2026-03-01", 1_200_000.0),
        ("2026-03-01", 1_250_000.0), // 同一天第二次：這筆才算
        ("2026-06-01", 1_000_000.0),
        ("2026-12-08", 1_300_000.0),
    ]
    .into_iter()
    .map(|(date, total)| AssetPoint {
        date: d(date),
        total,
    })
    .collect()
}

#[test]
fn daily_series_keeps_the_last_snapshot_of_each_day() {
    let series = trend::daily_series(&snapshots());
    assert_eq!(series.len(), 4);
    assert_close(series[1].total, 1_250_000.0);
}

#[test]
fn one_year_change_falls_back_to_earliest_when_history_is_short() {
    let series = trend::daily_series(&snapshots());
    // 往回 365 天是 2025-12-08，那天之前沒資料 → 用最早一筆（2026-01-01）
    let change = trend::period_change(&series, Period::OneYear).expect("有資料");
    assert_eq!(change.from.date, d("2026-01-01"));
    assert_close(change.amount, 300_000.0);
    assert_close(change.rate.expect("起點不是 0"), 0.3);
}

#[test]
fn drawdown_finds_the_trough_after_the_old_peak() {
    let series = trend::daily_series(&snapshots());
    let summary = trend::drawdown_summary(&series).expect("有資料");

    // 最新一筆就是歷史新高：目前沒有回撤
    assert_eq!(summary.peak.date, d("2026-12-08"));
    assert_close(summary.current, 0.0);
    // 最大回撤：6/1 的 100 萬對比當時的高點 125 萬 = −20%
    assert_eq!(summary.max.date, d("2026-06-01"));
    assert_close(summary.max.drawdown, -0.2);
}

#[test]
fn health_check_is_quiet_when_data_is_fresh() {
    let expenses = [tx("2026-12-03", 500.0, TxKind::Living, "食")];
    assert_eq!(health::check(&snapshots(), &expenses, d("2026-12-09")), []);
}

#[test]
fn health_check_reports_stale_snapshots_and_expenses() {
    let expenses = [tx("2026-12-03", 500.0, TxKind::Living, "食")];
    let issues = health::check(&snapshots(), &expenses, d("2027-01-20"));
    assert_eq!(
        issues,
        [
            Issue::StaleSnapshots {
                latest: d("2026-12-08"),
                days: 43
            },
            Issue::StaleExpenses {
                latest: d("2026-12-03"),
                days: 48
            },
        ]
    );
    // Display：給人看的訊息裡要有日期
    assert!(issues[0].to_string().contains("2026-12-08"));
}
