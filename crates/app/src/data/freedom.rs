//! 財務自由進度的設定存在本機的 `freedom.toml`（和 `config.toml` 同一個資料夾，但是不同檔案）。
//!
//! 裡面兩段：
//! - `[freedom]`：卡片上的預期年報酬、要撐幾年、每月花費來源（[`Settings`]）
//! - `[budget]`：花費預算，每月固定花費、年度大額開銷（[`Budget`]）；還沒設定過就沒有這一段
//!
//! 這些都是使用者在 app 裡輸入的，試算表裡沒有，而 app 對試算表只有唯讀權限，所以只能存在本機。
//! 用 TOML 而不是 JSON：人看得懂、可以手動備份或修改。檔案在 repo 外面，不會進 git。
//!
//! 早期版本只存預算、檔名是 `budget.toml`：找不到 `freedom.toml` 時會改讀它，下次存檔就換成新檔名。

use std::fs;
use std::path::{Path, PathBuf};

use amo_core::budget::Budget;
use amo_core::freedom::Settings;
use amo_sheets::config::config_dir;
use anyhow::Context;
use serde::{Deserialize, Serialize};

/// 設定檔的檔名
pub const FILE: &str = "freedom.toml";
/// 早期版本的預算檔（只有預算，沒有 `[budget]` 這層）
const LEGACY_BUDGET_FILE: &str = "budget.toml";

/// 讀進來的內容。
#[derive(Debug, Default, PartialEq, Deserialize)]
pub struct Saved {
    /// 檔案裡沒有 `[freedom]` 時是預設值
    #[serde(default)]
    pub freedom: Settings,
    /// 還沒設定過預算是 `None`
    #[serde(default)]
    pub budget: Option<Budget>,
    /// 是不是從舊的 `budget.toml` 讀的（那時還沒存報酬、年數、花費來源）
    #[serde(skip)]
    pub legacy: bool,
}

/// 要寫出去的內容：欄位是**借來的**，存檔不用為了寫檔複製一份預算。
///
/// 讀和寫用兩個不同的 struct：讀進來要擁有資料（`Saved`），寫出去只要借著看（`ToSave<'a>`）。
/// `'a` 說的是「這個 struct 活得不能比它借的預算久」。
#[derive(Serialize)]
pub struct ToSave<'a> {
    pub freedom: &'a Settings,
    /// `None` 就整段不寫（而不是寫出一個空的 `[budget]`）
    #[serde(skip_serializing_if = "Option::is_none")]
    pub budget: Option<&'a Budget>,
}

/// 預設的設定檔路徑；找不到使用者目錄時是 `None`（就不存檔）。
pub fn default_path() -> Option<PathBuf> {
    config_dir().map(|dir| dir.join(FILE))
}

/// 讀取設定。檔案不存在是正常情況（還沒設定過），回傳 `Ok(None)`；格式不對回傳錯誤。
///
/// `freedom.toml` 不存在時，改讀同一個資料夾裡舊的 `budget.toml`。
pub fn load(path: &Path) -> anyhow::Result<Option<Saved>> {
    if path.exists() {
        let text = read(path)?;
        let saved = toml::from_str(&text).context("設定檔格式不對")?;
        return Ok(Some(saved));
    }
    let legacy = path.with_file_name(LEGACY_BUDGET_FILE);
    if legacy.exists() {
        let text = read(&legacy)?;
        let budget = toml::from_str(&text).context("舊的預算檔格式不對")?;
        return Ok(Some(Saved {
            freedom: Settings::default(),
            budget: Some(budget),
            legacy: true,
        }));
    }
    Ok(None)
}

fn read(path: &Path) -> anyhow::Result<String> {
    fs::read_to_string(path).with_context(|| format!("讀取 {} 失敗", path.display()))
}

/// 寫入設定。先寫到暫存檔再改名：寫到一半當機或斷電，原本的檔案也不會壞掉。
pub fn save(path: &Path, content: &ToSave) -> anyhow::Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).with_context(|| format!("建立 {} 失敗", dir.display()))?;
    }
    let text = toml::to_string_pretty(content).context("設定轉成 TOML 失敗")?;
    let tmp = path.with_extension("toml.tmp");
    fs::write(&tmp, text).with_context(|| format!("寫入 {} 失敗", tmp.display()))?;
    fs::rename(&tmp, path).with_context(|| format!("改名成 {} 失敗", path.display()))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use amo_core::budget::BudgetItem;
    use amo_core::freedom::SpendingSource;

    /// 數字都是編的。
    fn sample_budget() -> Budget {
        Budget {
            monthly: vec![
                BudgetItem::new("房租", 25_000.0),
                BudgetItem::new("餐費", 15_000.0),
            ],
            yearly: vec![BudgetItem::new("旅遊預算", 120_000.0)],
        }
    }

    fn sample_settings() -> Settings {
        Settings {
            return_percent: 5.5,
            years: 30.0,
            spending: SpendingSource::Custom(48_000.0),
        }
    }

    /// 每個測試用自己的暫存資料夾，不會碰到使用者真正的設定資料夾。
    fn temp_dir(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!("amo-freedom-{name}-{}", std::process::id()))
    }

    #[test]
    fn save_then_load_round_trips() {
        let dir = temp_dir("round-trip");
        let path = dir.join(FILE);
        let budget = sample_budget();
        let content = ToSave {
            freedom: &sample_settings(),
            budget: Some(&budget),
        };
        save(&path, &content).expect("應能寫入");
        // 覆寫一次，確認改名時目標已存在也沒問題
        save(&path, &content).expect("應能覆寫");
        let loaded = load(&path).expect("應能讀取");
        fs::remove_dir_all(&dir).expect("清掉測試目錄");
        assert_eq!(
            loaded,
            Some(Saved {
                freedom: sample_settings(),
                budget: Some(sample_budget()),
                legacy: false,
            })
        );
    }

    #[test]
    fn settings_without_budget_leave_budget_unset() {
        let text = toml::to_string_pretty(&ToSave {
            freedom: &Settings::default(),
            budget: None,
        })
        .expect("轉成 TOML");
        assert!(!text.contains("budget]"), "沒有預算就不寫那一段：{text}");
        let saved: Saved = toml::from_str(&text).expect("讀回來");
        assert_eq!(saved.budget, None);
    }

    #[test]
    fn spending_source_is_written_readably() {
        let text = toml::to_string_pretty(&ToSave {
            freedom: &Settings {
                spending: SpendingSource::Budget,
                ..Settings::default()
            },
            budget: None,
        })
        .expect("轉成 TOML");
        assert!(text.contains(r#"spending = "budget""#), "{text}");
    }

    #[test]
    fn missing_file_is_not_an_error() {
        let path = temp_dir("missing").join(FILE);
        assert_eq!(load(&path).expect("不存在不是錯誤"), None);
    }

    #[test]
    fn falls_back_to_the_old_budget_file() {
        let dir = temp_dir("legacy");
        fs::create_dir_all(&dir).expect("建立測試目錄");
        fs::write(
            dir.join(LEGACY_BUDGET_FILE),
            "[[monthly]]\nname = \"房租\"\namount = 25000\n",
        )
        .expect("寫入");
        let loaded = load(&dir.join(FILE)).expect("應能讀取");
        fs::remove_dir_all(&dir).expect("清掉測試目錄");
        let saved = loaded.expect("有舊檔");
        assert!(saved.legacy);
        assert_eq!(saved.freedom, Settings::default());
        let budget = saved.budget.expect("有預算");
        assert_eq!(budget.monthly, vec![BudgetItem::new("房租", 25_000.0)]);
        assert!(budget.yearly.is_empty());
    }

    #[test]
    fn hand_written_file_with_some_fields() {
        // 使用者手動改檔時只寫了年數：其他欄位用預設值（#[serde(default)]）
        let saved: Saved = toml::from_str("[freedom]\nyears = 50\n").expect("合法 TOML");
        assert_eq!(saved.freedom.years, 50.0);
        assert_eq!(
            saved.freedom.return_percent,
            Settings::default().return_percent
        );
        assert_eq!(saved.budget, None);
    }

    #[test]
    fn broken_file_is_an_error() {
        let dir = temp_dir("broken");
        let path = dir.join(FILE);
        fs::create_dir_all(&dir).expect("建立測試目錄");
        fs::write(&path, "freedom = 3").expect("寫入");
        let result = load(&path);
        fs::remove_dir_all(&dir).expect("清掉測試目錄");
        assert!(result.is_err());
    }
}
