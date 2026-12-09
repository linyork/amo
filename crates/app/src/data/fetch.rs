//! 背景抓資料：UI thread 不能卡住，所以 1～2 秒的網路請求放到另一個 thread，
//! 結果透過 channel 傳回來（PLAN §6）。
//!
//! ```text
//! UI thread（每一幀 logic()）              背景 thread
//!   start() ──spawn────────────────────▶ fetch_portfolio → 寫快取
//!   poll()：try_recv → Empty，繼續畫                │
//!   poll()：try_recv → 拿到結果 ◀────────── tx.send(結果)
//!                                         ctx.request_repaint()  ← 叫醒 UI
//! ```

use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::thread;

use amo_sheets::{Config, SheetData, SheetsError};
use chrono::{DateTime, Utc};
use eframe::egui;

use crate::data::cache;

/// 背景 thread 成功抓到的資料。
#[derive(Debug)]
pub struct Fetched {
    pub fetched_at: DateTime<Utc>,
    pub data: SheetData,
    /// 寫快取失敗的原因。資料本身沒問題，只是下次啟動會沒有快取。
    pub cache_error: Option<String>,
}

/// 背景 thread 傳回來的結果：成功的資料，或 sheets 的錯誤。
pub type FetchResult = Result<Fetched, SheetsError>;

/// 「抓最新資料」這件事的狀態。畫面上的資料另外放（`AmoApp::data`），
/// 所以「有舊資料，同時正在抓新的」可以同時成立。
#[derive(Debug)]
pub enum FetchState {
    Idle,
    /// 接收端放在 `Loading` 裡：不會有「狀態是 Loading 卻沒有 receiver」這種組合。
    Loading(Receiver<FetchResult>),
    /// 抓失敗。畫面上的舊資料不受影響，只多顯示這段訊息。
    Failed(String),
    /// 設定檔不存在或有誤，根本沒開始抓。app 看到這個狀態會打開設定畫面。
    NeedsConfig(String),
}

impl FetchState {
    /// 正在背景抓（畫面顯示轉圈、停用「重新整理」）。
    pub fn is_loading(&self) -> bool {
        matches!(self, FetchState::Loading(_))
    }

    /// 沒有可用的設定檔，要打開設定畫面。
    pub fn needs_config(&self) -> bool {
        matches!(self, FetchState::NeedsConfig(_))
    }

    /// 每一幀呼叫一次：正在抓的話，看看結果到了沒有。到了就回傳，狀態變回 `Idle`。
    pub fn poll(&mut self) -> Option<FetchResult> {
        let FetchState::Loading(rx) = self else {
            return None;
        };
        // rx 借自 self；try_recv 回傳的是擁有的值，借用到這一行就結束了，下面才能改寫 *self
        match rx.try_recv() {
            Ok(result) => {
                *self = FetchState::Idle;
                Some(result)
            }
            Err(TryRecvError::Empty) => None,
            // 背景 thread 沒送東西就結束了（panic）
            Err(TryRecvError::Disconnected) => {
                *self = FetchState::Failed("背景讀取意外中止".to_owned());
                None
            }
        }
    }
}

/// 讀設定檔並開始在背景抓資料。設定檔有問題就直接回傳 `NeedsConfig`，不開 thread。
pub fn start(ctx: &egui::Context, cache_path: Option<PathBuf>) -> FetchState {
    match Config::load_default() {
        Ok(config) => FetchState::Loading(spawn(ctx.clone(), move || {
            fetch_and_cache(&config, cache_path.as_deref())
        })),
        Err(error) => FetchState::NeedsConfig(describe(&error)),
    }
}

/// 在新 thread 執行 `job`，回傳接收結果的那一端。
///
/// - `FnOnce`：job 只會被呼叫一次，所以可以把捕獲的值（config）整個吃掉
/// - `Send`：job 要被送到另一個 thread，裡面的東西都必須能安全跨 thread
/// - `'static`：新 thread 可能比呼叫端活得久，job 不能借用呼叫端的區域變數
fn spawn<F>(ctx: egui::Context, job: F) -> Receiver<FetchResult>
where
    F: FnOnce() -> FetchResult + Send + 'static,
{
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let result = job();
        // UI 已經關掉時 send 會失敗：沒有人要收了，丟掉結果就好
        let _ = tx.send(result);
        // 先送再叫醒，UI 醒來時 try_recv 一定拿得到
        ctx.request_repaint();
    });
    rx
}

/// 背景 thread 實際做的事：抓資料，成功就順便寫快取（寫檔也不要佔用 UI thread）。
fn fetch_and_cache(config: &Config, cache_path: Option<&Path>) -> FetchResult {
    let data = amo_sheets::fetch_portfolio(config)?;
    let fetched_at = Utc::now();
    let cache_error = cache_path
        .and_then(|path| cache::save(path, fetched_at, &data).err())
        // `{:#}` 會把 anyhow 的 context 串起來：「寫入 … 失敗: 拒絕存取」
        .map(|error| format!("{error:#}"));
    Ok(Fetched {
        fetched_at,
        data,
        cache_error,
    })
}

/// 錯誤訊息，有些情況多一句「可能的原因」。
pub fn describe(error: &SheetsError) -> String {
    match error {
        SheetsError::ConfigNotFound(_) => {
            format!("{error}。請在設定畫面填寫，或照 docs/service-account-setup.md 建立")
        }
        // 找不到錨點／標籤／欄位：網路和認證都正常，是試算表的版面和程式預期的不一樣
        SheetsError::MissingAnchor { .. }
        | SheetsError::MissingLabel(_)
        | SheetsError::MissingColumn { .. } => {
            format!("{error}。可能是試算表版面改了")
        }
        _ => error.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use amo_core::model::{Portfolio, Summary};
    use std::collections::BTreeMap;
    use std::path::PathBuf;
    use std::time::Duration;

    fn fake_data() -> SheetData {
        SheetData {
            portfolio: Portfolio {
                summary: Summary {
                    total_assets: 10_000_000.0,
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
                transactions: vec![],
            },
            skipped_foreign_expenses: 0,
        }
    }

    /// 一直 poll 到有結果為止（測試用；app 裡是每一幀 poll 一次）。
    fn wait(state: &mut FetchState) -> Option<FetchResult> {
        for _ in 0..200 {
            if let Some(result) = state.poll() {
                return Some(result);
            }
            if !state.is_loading() {
                return None;
            }
            thread::sleep(Duration::from_millis(10));
        }
        panic!("等太久了");
    }

    #[test]
    fn result_arrives_through_channel() {
        let ctx = egui::Context::default();
        let mut state = FetchState::Loading(spawn(ctx, || {
            Ok(Fetched {
                fetched_at: Utc::now(),
                data: fake_data(),
                cache_error: None,
            })
        }));
        let fetched = wait(&mut state)
            .expect("應該有結果")
            .expect("假資料一定成功");
        assert_eq!(fetched.data, fake_data());
        assert!(matches!(state, FetchState::Idle));
    }

    #[test]
    fn errors_arrive_too() {
        let ctx = egui::Context::default();
        let mut state = FetchState::Loading(spawn(ctx, || {
            Err(SheetsError::ConfigNotFound(PathBuf::from("config.toml")))
        }));
        let error = wait(&mut state).expect("應該有結果").expect_err("是錯誤");
        assert!(describe(&error).contains("docs/service-account-setup.md"));
    }

    #[test]
    fn panicking_job_becomes_failed() {
        let ctx = egui::Context::default();
        let mut state = FetchState::Loading(spawn(ctx, || panic!("測試用的 panic")));
        assert!(wait(&mut state).is_none());
        assert!(matches!(state, FetchState::Failed(_)));
    }

    #[test]
    fn idle_and_failed_have_nothing_to_poll() {
        assert!(FetchState::Idle.poll().is_none());
        assert!(FetchState::Failed("x".to_owned()).poll().is_none());
    }

    #[test]
    fn missing_anchor_hints_layout_change() {
        let error = SheetsError::MissingAnchor {
            sheet: "圖表",
            anchor: "代號",
        };
        assert_eq!(
            describe(&error),
            "「圖表」分頁找不到錨點「代號」。可能是試算表版面改了"
        );
        // 其他錯誤不加這句
        let error = SheetsError::Auth("invalid_grant".to_owned());
        assert!(!describe(&error).contains("版面"));
    }
}
