//! 本機設定檔 `config.toml`（PLAN §7）。
//!
//! 位置由 `directories` 決定（各 OS 的標準設定目錄），例如 Windows 是
//! `%APPDATA%\amo\config\config.toml`。這個檔案永遠不在 repo 裡。

use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

use directories::ProjectDirs;
use serde::Deserialize;

use crate::error::SheetsError;

pub const CONFIG_FILE: &str = "config.toml";

#[derive(Clone, Deserialize)]
pub struct Config {
    /// 「資產管理」試算表的 ID
    pub spreadsheet_id: String,
    /// service account 金鑰 JSON 的路徑（repo 外）
    pub service_account_key: PathBuf,
}

/// 手寫 `Debug`：Sheet ID 只顯示頭尾，避免 `{:?}` 把它整個印進 log。
impl fmt::Debug for Config {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Config")
            .field("spreadsheet_id", &mask(&self.spreadsheet_id))
            .field("service_account_key", &self.service_account_key)
            .finish()
    }
}

/// `1AbC…xyz9` 這種只露頭尾 4 個字元的樣子；太短就全部遮掉。
fn mask(secret: &str) -> String {
    let chars: Vec<char> = secret.chars().collect();
    if chars.len() <= 8 {
        return "****".to_owned();
    }
    let head: String = chars[..4].iter().collect();
    let tail: String = chars[chars.len() - 4..].iter().collect();
    format!("{head}…{tail}")
}

/// 這個 app 的設定目錄；極少數環境（找不到使用者家目錄）會是 `None`。
pub fn config_dir() -> Option<PathBuf> {
    ProjectDirs::from("", "", "amo").map(|dirs| dirs.config_dir().to_path_buf())
}

/// 預設的設定檔路徑。
pub fn default_config_path() -> Option<PathBuf> {
    config_dir().map(|dir| dir.join(CONFIG_FILE))
}

impl Config {
    /// 從預設位置讀取。
    pub fn load_default() -> Result<Self, SheetsError> {
        let path = default_config_path().ok_or(SheetsError::NoConfigDir)?;
        Self::load(&path)
    }

    pub fn load(path: &Path) -> Result<Self, SheetsError> {
        if !path.exists() {
            return Err(SheetsError::ConfigNotFound(path.to_path_buf()));
        }
        let text = fs::read_to_string(path).map_err(|source| SheetsError::Io {
            path: path.to_path_buf(),
            source,
        })?;
        Self::from_toml(&text)
    }

    pub fn from_toml(text: &str) -> Result<Self, SheetsError> {
        let config: Config = toml::from_str(text)?;
        let id = config.spreadsheet_id.trim();
        if id.is_empty() {
            return Err(SheetsError::InvalidConfig("spreadsheet_id 是空的"));
        }
        // ID 會被放進網址路徑，只允許 Google 實際會用到的字元，避免奇怪的值把網址組歪
        if !id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
        {
            return Err(SheetsError::InvalidConfig(
                "spreadsheet_id 只能包含英數字、- 與 _（請只貼網址中 /d/ 與 /edit 之間那段）",
            ));
        }
        Ok(Config {
            spreadsheet_id: id.to_owned(),
            ..config
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_windows_path_in_single_quotes() {
        let config = Config::from_toml(
            r#"
            spreadsheet_id = "test-spreadsheet-id"
            service_account_key = 'C:\Users\someone\AppData\Roaming\amo\config\service-account.json'
            "#,
        )
        .expect("應能解析");
        assert_eq!(config.spreadsheet_id, "test-spreadsheet-id");
        assert!(config.service_account_key.ends_with("service-account.json"));
    }

    #[test]
    fn missing_field_is_an_error() {
        let err = Config::from_toml(r#"spreadsheet_id = "test-spreadsheet-id""#)
            .expect_err("缺 service_account_key");
        assert!(matches!(err, SheetsError::Toml(_)));
    }

    #[test]
    fn empty_spreadsheet_id_is_an_error() {
        let err = Config::from_toml(
            r#"
            spreadsheet_id = "  "
            service_account_key = 'key.json'
            "#,
        )
        .expect_err("ID 是空的");
        assert_eq!(err.to_string(), "設定檔有誤：spreadsheet_id 是空的");
    }

    #[test]
    fn pasting_whole_url_is_rejected() {
        let err = Config::from_toml(
            r#"
            spreadsheet_id = "https://docs.google.com/spreadsheets/d/test-id/edit"
            service_account_key = 'key.json'
            "#,
        )
        .expect_err("貼了整個網址");
        assert!(err.to_string().contains("/d/ 與 /edit"));
    }

    #[test]
    fn debug_masks_spreadsheet_id() {
        let config = Config {
            spreadsheet_id: "test-spreadsheet-id-0123456789".to_owned(),
            service_account_key: PathBuf::from("key.json"),
        };
        let printed = format!("{config:?}");
        assert!(printed.contains("test…6789"), "{printed}");
        assert!(!printed.contains("spreadsheet-id-0123"), "{printed}");
    }

    #[test]
    fn missing_file_reports_path() {
        let err = Config::load(Path::new("does-not-exist/config.toml")).expect_err("不存在");
        assert!(matches!(err, SheetsError::ConfigNotFound(_)));
    }
}
