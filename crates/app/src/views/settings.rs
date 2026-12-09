//! 設定畫面（PLAN §7）：填 Sheet ID、選金鑰檔，存成本機的 `config.toml`。
//!
//! 找不到設定檔時自動出現；平常從右上角的「設定」打開。
//! 🔒 輸入的值只會寫進本機的設定檔，不會出現在 log 或其他地方。

use std::path::PathBuf;

use amo_sheets::config::{Config, config_dir, default_config_path};
use eframe::egui::{self, Theme, ThemePreference};

use crate::format::Privacy;
use crate::theme::space;
use crate::views::widgets::UiExt;

/// 表單內容。
///
/// 欄位是 `String`（擁有）：egui 的文字框每一幀都要「改」它（`&mut String`），
/// 所以表單必須自己保存一份可以被修改的字串，不能只借用別人的。
#[derive(Debug, Default)]
pub struct Form {
    id: String,
    key_path: String,
    error: Option<String>,
}

pub enum Outcome {
    Saved,
    Cancelled,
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
}

/// 顯示設定：深色模式、隱藏金額、展示模式。改了馬上生效，不用按儲存。
///
/// 深色模式由 egui 自己記住（eframe 的 persistence，存在本機的 app 資料夾）；
/// 隱藏金額、展示模式刻意不記，每次開 app 都是關的。
pub fn display(ui: &mut egui::Ui, privacy: &mut Privacy) {
    ui.section_header("顯示", "立即生效");
    ui.add_space(space::SM);

    // 深色模式不是 app 自己的狀態，是 egui 的全域選項：讀出來、給開關改、有變再寫回去
    let ctx = ui.ctx().clone();
    let mut dark = ctx.theme() == Theme::Dark;
    let following_system = ctx.options(|o| o.theme_preference) == ThemePreference::System;
    let description = if following_system {
        "目前跟隨系統設定；切換後會記住你的選擇"
    } else {
        "已記住你的選擇"
    };
    if ui.toggle_row(&mut dark, "深色模式", description).changed() {
        ctx.set_theme(if dark { Theme::Dark } else { Theme::Light });
    }
    if !following_system && ui.small_button("改回跟隨系統").clicked() {
        ctx.set_theme(ThemePreference::System);
    }

    ui.separator();
    ui.toggle_row(
        &mut privacy.hide_amounts,
        "隱藏金額",
        "所有金額顯示成 ***，適合在公共場合打開",
    );
    ui.separator();
    ui.toggle_row(
        &mut privacy.demo,
        "展示模式",
        "投資相關金額 ×0.1，收支頁維持真實金額，適合截圖分享；關掉 app 後恢復",
    );
}

pub fn show(ui: &mut egui::Ui, form: &mut Form) -> Option<Outcome> {
    let mut outcome = None;
    ui.section_header("Google 試算表連線", "");
    if let Some(path) = default_config_path() {
        ui.note(format!("設定檔位置：{}", path.display()));
    }
    ui.add_space(space::MD);

    egui::Grid::new("settings")
        .num_columns(2)
        .spacing([space::MD, space::SM])
        .show(ui, |ui| {
            ui.label("Sheet ID");
            ui.add(
                egui::TextEdit::singleline(&mut form.id)
                    .hint_text("試算表網址中 /d/ 與 /edit 之間那段，或直接貼整個網址")
                    .desired_width(480.0),
            );
            ui.end_row();

            ui.label("金鑰檔");
            ui.horizontal(|ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut form.key_path)
                        .hint_text("service account 金鑰 JSON 的路徑")
                        .desired_width(380.0),
                );
                if ui.button("選擇檔案…").clicked()
                    && let Some(path) = pick_key_file()
                {
                    form.key_path = path.display().to_string();
                }
            });
            ui.end_row();
        });

    ui.add_space(space::MD);
    ui.horizontal(|ui| {
        if ui.primary_button("儲存並重新整理").clicked() {
            match save(form) {
                Ok(()) => outcome = Some(Outcome::Saved),
                Err(message) => form.error = Some(message),
            }
        }
        if ui.button("取消").clicked() {
            outcome = Some(Outcome::Cancelled);
        }
    });
    if let Some(error) = &form.error {
        ui.colored_label(ui.visuals().warn_fg_color, error);
    }
    ui.add_space(space::MD);
    ui.note("第一次設定請參考 docs/service-account-setup.md：建立 service account、下載金鑰、把試算表分享給它（檢視者）。");
    outcome
}

/// 作業系統原生的開檔視窗。開著的時候 app 會等它關掉（這段時間畫面不更新，是正常的）。
fn pick_key_file() -> Option<PathBuf> {
    let mut dialog = rfd::FileDialog::new()
        .set_title("選擇 service account 金鑰")
        .add_filter("JSON", &["json"]);
    if let Some(dir) = config_dir() {
        dialog = dialog.set_directory(dir);
    }
    dialog.pick_file()
}

/// 檢查 → 確認金鑰可用 → 寫檔。錯誤訊息直接顯示在表單下方。
fn save(form: &Form) -> Result<(), String> {
    let config = build(&form.id, &form.key_path)?;
    let path = default_config_path().ok_or("找不到使用者的設定目錄")?;
    config.save(&path).map_err(|e| e.to_string())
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
