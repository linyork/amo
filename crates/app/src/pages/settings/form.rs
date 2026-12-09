//! 設定表單的資料與檢查：不畫畫面，只處理「使用者打的字 → 合法的 `Config`」。
//!
//! 🔒 輸入的值只會寫進本機的設定檔，不會出現在 log 或其他地方。

use std::path::PathBuf;

use amo_sheets::config::{Config, default_config_path};

/// 表單內容。
///
/// 欄位是 `String`（擁有）：egui 的文字框每一幀都要「改」它（`&mut String`），
/// 所以表單必須自己保存一份可以被修改的字串，不能只借用別人的。
#[derive(Debug, Default)]
pub struct Form {
    /// Sheet ID 欄位（也可以貼整個網址）
    pub(super) id: String,
    /// 金鑰檔路徑欄位
    pub(super) key_path: String,
    /// 上次按「儲存」失敗的原因，顯示在表單下方
    pub(super) error: Option<String>,
}

impl Form {
    /// 打開設定畫面：已經有設定檔就帶入目前的值，沒有就是空白。
    pub fn load() -> Self {
        match Config::load_default() {
            Ok(config) => Form {
                id: config.spreadsheet_id,
                key_path: config.service_account_key.display().to_string(),
                error: None,
            },
            Err(_) => Form::default(),
        }
    }

    /// 檢查 → 確認金鑰可用 → 寫進本機設定檔。
    ///
    /// 錯誤是給人看的中文訊息（`String`），直接顯示在表單下方。
    pub(super) fn save(&self) -> Result<(), String> {
        let config = build(&self.id, &self.key_path)?;
        let path = default_config_path().ok_or("找不到使用者的設定目錄")?;
        config.save(&path).map_err(|e| e.to_string())
    }
}

/// 把表單的兩個欄位變成 `Config`，並確認金鑰檔真的能用。
fn build(id_input: &str, key_input: &str) -> Result<Config, String> {
    let key = PathBuf::from(clean_path(key_input));
    let config = Config::new(extract_id(id_input), key).map_err(|e| e.to_string())?;
    amo_sheets::check_key_file(&config.service_account_key).map_err(|e| e.to_string())?;
    Ok(config)
}

/// 允許直接貼整個試算表網址：取出 `/d/` 後面到下一個 `/`、`?` 或 `#` 之前的那段。
///
/// 回傳的 `&str` 是輸入的一小段（借用，不複製）。只有一個輸入參考，
/// 生命週期省略規則推得出「回傳值借自 input」，不用標 `'a`。
fn extract_id(input: &str) -> &str {
    let input = input.trim();
    match input.split_once("/d/") {
        // split 至少會產生一段，next() 一定是 Some；unwrap_or 只是不想寫 unwrap
        Some((_, rest)) => rest.split(['/', '?', '#']).next().unwrap_or(rest),
        None => input,
    }
}

/// Windows 檔案總管的「複製路徑」會在前後加雙引號，順手拿掉。
fn clean_path(input: &str) -> &str {
    input.trim().trim_matches('"')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_id_is_kept() {
        assert_eq!(extract_id("  test-spreadsheet-id  "), "test-spreadsheet-id");
    }

    #[test]
    fn id_is_extracted_from_url() {
        let url = "https://docs.google.com/spreadsheets/d/test-spreadsheet-id/edit#gid=0";
        assert_eq!(extract_id(url), "test-spreadsheet-id");
        let url = "https://docs.google.com/spreadsheets/d/test-spreadsheet-id?usp=sharing";
        assert_eq!(extract_id(url), "test-spreadsheet-id");
        let url = "https://docs.google.com/spreadsheets/d/test-spreadsheet-id";
        assert_eq!(extract_id(url), "test-spreadsheet-id");
    }

    #[test]
    fn quoted_windows_path_is_cleaned() {
        assert_eq!(
            clean_path(r#" "C:\Users\someone\key.json" "#),
            r"C:\Users\someone\key.json"
        );
    }

    #[test]
    fn build_reports_bad_id_before_touching_key() {
        let err = build("not a valid id!", "key.json").expect_err("ID 不合法");
        assert!(err.contains("spreadsheet_id"), "{err}");
    }

    #[test]
    fn build_reports_missing_key_file() {
        let err = build("test-spreadsheet-id", "does-not-exist/key.json").expect_err("金鑰不存在");
        assert!(err.contains("does-not-exist"), "{err}");
    }
}
