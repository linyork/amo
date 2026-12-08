//! 實際連一次 Google，確認設定、金鑰、分享權限都正確。
//!
//! ```text
//! cargo run -p amo-sheets --example fetch
//! ```
//!
//! 🔒 只印出設定檔路徑、筆數與日期範圍；不印 Sheet ID、金鑰、token，也不印任何金額。

use std::process::ExitCode;
use std::time::Instant;

use amo_sheets::config::default_config_path;
use amo_sheets::{Config, SheetsError, fetch_portfolio};

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("❌ {error}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), SheetsError> {
    let path = default_config_path().ok_or(SheetsError::NoConfigDir)?;
    println!("設定檔：{}", path.display());
    let config = Config::load(&path)?;
    println!("金鑰檔存在：{}", config.service_account_key.exists());

    let started = Instant::now();
    let data = fetch_portfolio(&config)?;
    let p = &data.portfolio;
    println!("✅ 讀取成功（{:.1} 秒）", started.elapsed().as_secs_f64());
    println!(
        "圖表：其他標籤 {} 個、配置 {} 類、持倉 {} 檔",
        p.summary.extra.len(),
        p.allocations.len(),
        p.holdings.len()
    );

    let first_last = |dates: Vec<chrono::NaiveDate>| match (dates.iter().min(), dates.iter().max())
    {
        (Some(first), Some(last)) => format!("{first}～{last}"),
        _ => "（無資料）".to_owned(),
    };
    println!(
        "每日快照（總資產）：{} 筆，{}",
        p.asset_history.len(),
        first_last(p.asset_history.iter().map(|a| a.date).collect())
    );
    println!(
        "消費（已歸類）：{} 筆，{}；非 TWD 略過 {} 筆",
        p.transactions.len(),
        first_last(p.transactions.iter().map(|t| t.date).collect()),
        data.skipped_foreign_expenses
    );
    Ok(())
}
