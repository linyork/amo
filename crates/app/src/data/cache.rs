//! 本機快取：上一次成功抓到的資料，啟動時先拿它顯示（PLAN §6）。
//!
//! 位置是 `directories` 的快取目錄，例如 Windows 的
//! `%LOCALAPPDATA%\amo\cache\portfolio.cache.json`。內容是 core 的資料加上抓取時間，
//! **不含 Sheet ID**。
//!
//! 快取只是加速用的：讀不到、壞掉、版本不對，都當作「沒有快取」，app 照樣能開。

use std::fs;
use std::path::{Path, PathBuf};

use amo_core::model::Portfolio;
use amo_sheets::SheetData;
use anyhow::{Context, bail};
use chrono::{DateTime, Utc};
use directories::ProjectDirs;
use serde::{Deserialize, Serialize};

const CACHE_FILE: &str = "portfolio.cache.json";

/// 快取格式的版本。core 的 struct 改了欄位就加 1，舊快取會被當作不存在。
const CACHE_VERSION: u32 = 1;

/// 從快取讀回來的一份資料。
#[derive(Debug, Clone, PartialEq)]
pub struct Cached {
    /// 這份資料當初從 Google 抓下來的時間
    pub fetched_at: DateTime<Utc>,
    pub data: SheetData,
}

/// 寫入用：欄位全是**借用**，存檔時不用把 5000 多筆消費複製一份。
#[derive(Serialize)]
struct CacheFileRef<'a> {
    version: u32,
    fetched_at: DateTime<Utc>,
    portfolio: &'a Portfolio,
    skipped_foreign_expenses: usize,
}

/// 讀取用：欄位是**擁有**的，因為讀完檔案後，字串緩衝區就會被丟掉。
#[derive(Deserialize)]
struct CacheFile {
    version: u32,
    fetched_at: DateTime<Utc>,
    portfolio: Portfolio,
    skipped_foreign_expenses: usize,
}

/// 預設的快取路徑；找不到使用者目錄時是 `None`。
pub fn default_path() -> Option<PathBuf> {
    ProjectDirs::from("", "", "amo").map(|dirs| dirs.cache_dir().join(CACHE_FILE))
}

/// 序列化成快取 JSON：帶版本號，借用 `data` 不複製。
pub fn encode(fetched_at: DateTime<Utc>, data: &SheetData) -> anyhow::Result<String> {
    let file = CacheFileRef {
        version: CACHE_VERSION,
        fetched_at,
        portfolio: &data.portfolio,
        skipped_foreign_expenses: data.skipped_foreign_expenses,
    };
    Ok(serde_json::to_string(&file)?)
}

/// 解析快取 JSON。格式不對或版本不同都是錯誤（呼叫端會略過快取、重新抓）。
pub fn decode(json: &str) -> anyhow::Result<Cached> {
    let file: CacheFile = serde_json::from_str(json).context("快取格式不對")?;
    if file.version != CACHE_VERSION {
        bail!("快取版本 {} 不是目前的 {CACHE_VERSION}", file.version);
    }
    Ok(Cached {
        fetched_at: file.fetched_at,
        data: SheetData {
            portfolio: file.portfolio,
            skipped_foreign_expenses: file.skipped_foreign_expenses,
        },
    })
}

/// 讀取快取。檔案不存在是正常情況（第一次啟動），回傳 `Ok(None)`；其他問題回傳錯誤。
pub fn load(path: &Path) -> anyhow::Result<Option<Cached>> {
    if !path.exists() {
        return Ok(None);
    }
    let json =
        fs::read_to_string(path).with_context(|| format!("讀取快取 {} 失敗", path.display()))?;
    decode(&json).map(Some)
}

/// 寫入快取。先寫到暫存檔再改名，寫到一半當機也不會留下壞掉的快取。
pub fn save(path: &Path, fetched_at: DateTime<Utc>, data: &SheetData) -> anyhow::Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).with_context(|| format!("建立 {} 失敗", dir.display()))?;
    }
    let json = encode(fetched_at, data)?;
    let tmp = path.with_extension("json.tmp");
    fs::write(&tmp, json).with_context(|| format!("寫入 {} 失敗", tmp.display()))?;
    fs::rename(&tmp, path).with_context(|| format!("改名成 {} 失敗", path.display()))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use amo_core::model::{AssetPoint, Summary, Transaction, TxKind};
    use chrono::{NaiveDate, TimeZone};
    use std::collections::BTreeMap;

    fn date(y: i32, m: u32, d: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, d).expect("合法日期")
    }

    fn fetched_at() -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 12, 8, 9, 30, 0)
            .single()
            .expect("合法時間")
    }

    /// 數字都是編的。
    fn sample() -> SheetData {
        SheetData {
            portfolio: Portfolio {
                summary: Summary {
                    total_assets: 10_000_000.0,
                    stock_value: 6_000_000.0,
                    total_gain: 1_000_000.0,
                    gain_rate: 0.2,
                    cash_total: 3_000_000.0,
                    physical_assets: 1_000_000.0,
                    receivables: 0.0,
                    extra: BTreeMap::from([("累計股利".to_owned(), 500_000.0)]),
                },
                allocations: vec![],
                holdings: vec![],
                asset_history: vec![AssetPoint {
                    date: date(2026, 12, 7),
                    total: 10_000_000.0,
                }],
                transactions: vec![Transaction {
                    date: date(2026, 11, 30),
                    amount: 120.0,
                    kind: TxKind::Living,
                    category: "食".to_owned(),
                    subcategory: "早餐".to_owned(),
                }],
            },
            skipped_foreign_expenses: 2,
        }
    }

    #[test]
    fn round_trip_keeps_everything() {
        let json = encode(fetched_at(), &sample()).expect("應能編碼");
        let cached = decode(&json).expect("應能解碼");
        assert_eq!(
            cached,
            Cached {
                fetched_at: fetched_at(),
                data: sample(),
            }
        );
    }

    #[test]
    fn dates_are_stored_as_iso_strings() {
        let json = encode(fetched_at(), &sample()).expect("應能編碼");
        assert!(json.contains(r#""date":"2026-12-07""#), "{json}");
        assert!(json.contains(r#""kind":"Living""#), "{json}");
    }

    #[test]
    fn other_version_is_rejected() {
        let json = encode(fetched_at(), &sample())
            .expect("應能編碼")
            .replace(r#""version":1"#, r#""version":999"#);
        let err = decode(&json).expect_err("版本不對");
        assert!(err.to_string().contains("999"), "{err}");
    }

    #[test]
    fn garbage_is_rejected() {
        assert!(decode("{}").is_err());
        assert!(decode("not json").is_err());
    }

    #[test]
    fn default_path_is_in_amo_cache_dir() {
        let path = default_path().expect("測試環境有使用者目錄");
        assert!(path.ends_with(CACHE_FILE), "{}", path.display());
        assert!(path.to_string_lossy().contains("amo"), "{}", path.display());
    }

    #[test]
    fn missing_file_is_not_an_error() {
        let cached = load(Path::new("does-not-exist/portfolio.cache.json")).expect("不算錯誤");
        assert_eq!(cached, None);
    }

    #[test]
    fn save_then_load() {
        let dir = std::env::temp_dir().join(format!("amo-cache-test-{}", std::process::id()));
        let path = dir.join(CACHE_FILE);
        save(&path, fetched_at(), &sample()).expect("應能寫入");
        // 覆寫一次，確認改名時目標已存在也沒問題
        save(&path, fetched_at(), &sample()).expect("應能覆寫");
        let cached = load(&path).expect("應能讀取");
        fs::remove_dir_all(&dir).expect("清掉測試目錄");
        assert_eq!(cached.map(|c| c.data), Some(sample()));
    }
}
