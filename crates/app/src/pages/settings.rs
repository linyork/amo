//! 設定畫面（PLAN §7）：
//!
//! - **顯示**（[`display`]）：深色模式、隱藏金額、展示模式，改了馬上生效。
//! - **Google 試算表連線**（[`show`]）：填 Sheet ID、選金鑰檔，按儲存才寫進本機的 `config.toml`。
//!   表單的資料與檢查在 [`form`]。
//! - **花費設定**：財務自由進度的預算，版面和總覽頁的蓋板共用，程式在 `pages::overview`
//!   （由 `app/shell.rs` 呼叫 `overview::budget_settings`）。
//! - **關於**（[`about`]）：版本號。
//!
//! 找不到設定檔時自動出現；平常從側欄的「設定」打開。

mod form;

use std::path::PathBuf;

use amo_sheets::config::{config_dir, default_config_path};
use eframe::egui::{self, Theme, ThemePreference};

pub use form::Form;

use crate::ui::format::Privacy;
use crate::ui::theme::space;
use crate::ui::widgets::UiExt;

/// app 的版本號，例如 `"0.1.0"`。
///
/// `env!` 在**編譯時**讀 cargo 提供的環境變數，把根目錄 `Cargo.toml` 的 `version` 直接寫進執行檔；
/// 讀不到是編譯錯誤，不會等到執行時才出事。發新版時改 `Cargo.toml` 的 version，這裡就跟著變。
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// 設定畫面這一幀的結果：按了儲存（而且成功）或取消。什麼都沒按就是 `None`。
pub enum Outcome {
    Saved,
    Cancelled,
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

/// 試算表連線表單。按「儲存並重新整理」會先檢查，失敗就把原因顯示在表單下方。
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
            match form.save() {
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

/// 關於：app 名稱與版本號。
pub fn about(ui: &mut egui::Ui) {
    ui.section_header("關於", "");
    ui.add_space(space::SM);
    ui.horizontal(|ui| {
        ui.label("資產管理總覽");
        ui.note(format!("版本 {VERSION}"));
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_is_semver() {
        let parts: Vec<&str> = VERSION.split('.').collect();
        assert_eq!(parts.len(), 3, "{VERSION}");
        assert!(parts.iter().all(|p| p.parse::<u32>().is_ok()), "{VERSION}");
    }
}
