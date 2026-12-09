//! 本機設定檔 `config.toml`（PLAN §7）。
//!
//! 位置由 `directories` 決定（各 OS 的標準設定目錄），例如 Windows 是
//! `%APPDATA%\amo\config\config.toml`。這個檔案永遠不在 repo 裡。

use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

use directories::ProjectDirs;
use serde::{Deserialize, Serialize};

use crate::error::SheetsError;

/// 設定檔的檔名，放在 [`config_dir`] 底下。
pub const CONFIG_FILE: &str = "config.toml";

/// 連到試算表需要的兩個值。🔒 只存在本機的設定檔，不進 git。
#[derive(Clone, Deserialize, Serialize)]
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

    /// 從指定路徑讀取。檔案不存在是 [`SheetsError::ConfigNotFound`]（app 會打開設定畫面）。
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

    /// 解析 TOML 文字，並做和 [`Config::new`] 一樣的檢查。
    pub fn from_toml(text: &str) -> Result<Self, SheetsError> {
        let config: Config = toml::from_str(text)?;
        Self::new(&config.spreadsheet_id, config.service_account_key)
    }

    /// 從設定畫面建立。和讀檔走同一套檢查，兩個入口不會一鬆一緊。
    pub fn new(spreadsheet_id: &str, service_account_key: PathBuf) -> Result<Self, SheetsError> {
        if service_account_key.as_os_str().is_empty() {
            return Err(SheetsError::InvalidConfig("service_account_key 是空的"));
        }
        Ok(Config {
            spreadsheet_id: validate_id(spreadsheet_id)?.to_owned(),
            service_account_key,
        })
    }

    /// 轉成 TOML 文字。Windows 路徑的 `\` 由 toml 負責跳脫，不用自己處理引號。
    pub fn to_toml(&self) -> Result<String, SheetsError> {
        toml::to_string(self).map_err(|_| SheetsError::InvalidConfig("無法轉成 TOML"))
    }

    /// 寫入設定檔（目錄不存在會建立）。先寫暫存檔再改名，寫到一半中斷也不會留下壞掉的設定檔。
    pub fn save(&self, path: &Path) -> Result<(), SheetsError> {
        // 回傳「把 io::Error 包成 SheetsError::Io」的閉包；三個步驟各自帶上出錯的路徑
        let io_error = |path: &Path| {
            let path = path.to_path_buf();
            move |source| SheetsError::Io { path, source }
        };
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir).map_err(io_error(dir))?;
        }
        let tmp = path.with_extension("toml.tmp");
        fs::write(&tmp, self.to_toml()?).map_err(io_error(&tmp))?;
        fs::rename(&tmp, path).map_err(io_error(path))?;
        Ok(())
    }
}

/// 檢查 Sheet ID，回傳去掉前後空白的那段（借用輸入，不複製）。
///
/// ID 會被放進網址路徑，只允許 Google 實際會用到的字元，避免奇怪的值把網址組歪。
fn validate_id(id: &str) -> Result<&str, SheetsError> {
    let id = id.trim();
    if id.is_empty() {
        return Err(SheetsError::InvalidConfig("spreadsheet_id 是空的"));
    }
    if !id
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    {
        return Err(SheetsError::InvalidConfig(
            "spreadsheet_id 只能包含英數字、- 與 _（請只貼網址中 /d/ 與 /edit 之間那段）",
        ));
    }
    Ok(id)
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
    fn new_uses_same_validation_as_file() {
        let err = Config::new("https://docs.google.com/x", PathBuf::from("key.json"))
            .expect_err("網址不是 ID");
        assert!(err.to_string().contains("/d/ 與 /edit"));
        let err = Config::new("test-spreadsheet-id", PathBuf::new()).expect_err("沒有金鑰路徑");
        assert!(err.to_string().contains("service_account_key"));
        let config = Config::new("  test-spreadsheet-id  ", PathBuf::from("key.json"))
            .expect("前後空白會被去掉");
        assert_eq!(config.spreadsheet_id, "test-spreadsheet-id");
    }

    #[test]
    fn windows_path_survives_toml_round_trip() {
        let key =
            PathBuf::from(r"C:\Users\someone\AppData\Roaming\amo\config\service-account.json");
        let config = Config::new("test-spreadsheet-id", key.clone()).expect("合法");
        let text = config.to_toml().expect("能轉成 TOML");
        let back = Config::from_toml(&text).expect("能讀回來");
        assert_eq!(back.spreadsheet_id, "test-spreadsheet-id");
        assert_eq!(back.service_account_key, key);
    }

    #[test]
    fn save_then_load() {
        let dir = std::env::temp_dir().join(format!("amo-config-test-{}", std::process::id()));
        let path = dir.join(CONFIG_FILE);
        let config = Config::new("test-spreadsheet-id", PathBuf::from("key.json")).expect("合法");
        config.save(&path).expect("能寫入");
        let back = Config::load(&path).expect("能讀回來");
        fs::remove_dir_all(&dir).expect("清掉測試目錄");
        assert_eq!(back.spreadsheet_id, "test-spreadsheet-id");
    }

    #[test]
    fn missing_file_reports_path() {
        let err = Config::load(Path::new("does-not-exist/config.toml")).expect_err("不存在");
        assert!(matches!(err, SheetsError::ConfigNotFound(_)));
    }
}
