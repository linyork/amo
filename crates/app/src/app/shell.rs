//! 外框畫面：側欄（寬）或上方列（窄）、內容區置中、警示卡片，再把內容交給目前的頁面。
//!
//! ```text
//! ┌────────┬──────────────────────────────┐
//! │ 側欄    │  頁面標題＋摘要                │
//! │ 總覽    │  警示（有的話）                │
//! │ 投資    │  頁面本身（pages::*::show）     │
//! │ 收支    │                              │
//! │ 設定    │                              │
//! │ 重新整理 │                              │
//! └────────┴──────────────────────────────┘
//! ```
//!
//! 這裡是 `impl AmoApp` 的第二個區塊：同一個型別的方法可以分散在多個檔案，
//! 只要都在同一個 crate 裡。

use eframe::egui;

use super::{AmoApp, local_time};
use crate::pages::{cashflow, header, invest, overview, settings};
use crate::tab::Tab;
use crate::ui::layout::{Breakpoint, CONTENT_MAX_WIDTH};
use crate::ui::theme;
// 把 trait 引進來，`ui.card(…)`、`ui.nav_item(…)` 這些方法才看得到
use crate::ui::widgets::{UiExt, refresh_button};

impl AmoApp {
    /// 畫整個畫面。和 `App::ui` 分開：預覽截圖（`tests/preview.rs`）沒有 `eframe::Frame`，直接呼叫這個。
    pub fn draw(&mut self, ui: &mut egui::Ui) {
        let p = theme::palette(ui);
        // 每一幀依視窗寬度決定版面等級；Breakpoint 是 Copy，之後直接傳值
        let bp = Breakpoint::for_window(ui.ctx().content_rect().width(), theme::SIDEBAR_WIDTH);

        if bp.is_compact() {
            // 窄視窗：側欄收成上方一列
            egui::Panel::top("topbar")
                .resizable(false)
                .frame(
                    egui::Frame::new()
                        .fill(p.sidebar)
                        .inner_margin(egui::Margin::symmetric(12, 8)),
                )
                .show(ui, |ui| self.topbar(ui));
        } else {
            // 左側欄：導覽在上，重新整理與資料時間在下
            egui::Panel::left("sidebar")
                .exact_size(theme::SIDEBAR_WIDTH)
                .resizable(false)
                .frame(
                    egui::Frame::new()
                        .fill(p.sidebar)
                        .inner_margin(egui::Margin::same(12)),
                )
                .show(ui, |ui| self.sidebar(ui));
        }

        // 警示訊息每一幀重新收集（最多幾則，複製成 String 成本可忽略），
        // 之後畫頁面時就不用同時借用 self 的好幾個欄位
        let messages = self.messages();

        // 內容區：背景色、內距、可捲動
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(p.bg))
            .show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .auto_shrink(false)
                    .show(ui, |ui| {
                        // 內容最寬 CONTENT_MAX_WIDTH，再寬就左右留白置中
                        let side: i8 = if bp.is_compact() { 16 } else { 32 };
                        let full = ui.available_width();
                        let width = full.min(CONTENT_MAX_WIDTH + 2.0 * f32::from(side));
                        let rect = egui::Rect::from_min_size(
                            ui.cursor().min + egui::vec2((full - width) / 2.0, 0.0),
                            egui::vec2(width, ui.available_height()),
                        );
                        ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
                            egui::Frame::new()
                                .inner_margin(egui::Margin {
                                    left: side,
                                    right: side,
                                    top: if bp.is_compact() { 16 } else { 24 },
                                    bottom: 32,
                                })
                                .show(ui, |ui| self.content(ui, &messages, bp));
                        });
                    });
            });
    }

    /// 內容區：頁面標題、摘要、警示，然後是頁面本身（或設定畫面）。
    fn content(&mut self, ui: &mut egui::Ui, messages: &[String], bp: Breakpoint) {
        // 每一幀依開關決定金額怎麼顯示；Privacy 和 Money 都是 Copy，直接傳值
        let privacy = self.privacy;
        let investment = privacy.investment();

        // 設定畫面開著時，取代頁面內容
        if let Some(form) = &mut self.settings {
            ui.page_title("設定");
            ui.add_space(theme::space::MD);
            banner(ui, messages);
            // 顯示開關：改了馬上生效，不用按儲存。
            // 這裡同時借用 self.settings（form）和 self.privacy：是不同的欄位，編譯器允許
            ui.card(|ui| settings::display(ui, &mut self.privacy));
            ui.add_space(theme::space::MD);
            let outcome = ui.card(|ui| settings::show(ui, form));
            ui.add_space(theme::space::MD);
            // 花費設定：和總覽頁財務自由進度的蓋板同一套版面（裡面三張卡片），
            // 外面再用一張卡片把標題、三張卡片、按鈕整個框起來，和上面的設定區塊並列
            let assets = self
                .data
                .as_ref()
                .map(|loaded| loaded.data.portfolio.summary.total_assets);
            ui.card(|ui| overview::budget_settings(ui, &mut self.overview, assets, investment));
            ui.add_space(theme::space::MD);
            ui.card(settings::about);
            // form 的借用到上一行就結束了，這裡才能改 self.settings
            match outcome {
                Some(settings::Outcome::Saved) => {
                    self.close_settings();
                    self.refetch(ui.ctx());
                }
                Some(settings::Outcome::Cancelled) => self.close_settings(),
                None => {}
            }
            return;
        }

        ui.page_title(self.tab.label());
        if let Some(loaded) = &self.data {
            header::show(ui, loaded, investment);
        }
        ui.add_space(theme::space::MD);
        banner(ui, messages);

        match &self.data {
            None if self.fetch.is_loading() => {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label("第一次讀取中…");
                });
            }
            None => {
                ui.label("還沒有資料。");
            }
            Some(loaded) => match self.tab {
                Tab::Overview => overview::show(ui, loaded, &mut self.overview, investment),
                Tab::Invest => invest::show(
                    ui,
                    loaded,
                    &mut self.invest,
                    &mut self.reserve_months,
                    investment,
                    bp,
                ),
                Tab::Cashflow => cashflow::show(
                    ui,
                    loaded,
                    &mut self.cashflow,
                    &mut self.reserve_months,
                    privacy,
                    bp,
                ),
            },
        }
    }

    /// 側邊欄。上方：app 名稱、三個頁面、設定。下方（由下往上排）：資料時間、重新整理。
    fn sidebar(&mut self, ui: &mut egui::Ui) {
        ui.add_space(theme::space::SM);
        ui.horizontal(|ui| {
            ui.add_space(12.0);
            ui.label(
                egui::RichText::new("資產管理總覽")
                    .size(theme::text::SECTION)
                    .strong(),
            );
        });
        ui.add_space(theme::space::LG);

        ui.spacing_mut().item_spacing.y = 2.0;
        for tab in Tab::ALL {
            if ui.nav_item(tab.label(), self.is_on(tab)).clicked() {
                self.open_tab(tab);
            }
        }
        if ui.nav_item("設定", self.settings.is_some()).clicked() {
            self.open_settings();
        }

        // bottom_up：先加的在最下面
        ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
            ui.spacing_mut().item_spacing.y = theme::space::SM;
            ui.add_space(theme::space::XS);
            if let Some(loaded) = &self.data {
                let source = if loaded.from_cache {
                    "（快取）"
                } else {
                    ""
                };
                ui.note(format!("資料時間 {}{source}", local_time(loaded)));
            }
            if refresh_button(ui, self.fetch.is_loading()).clicked() {
                self.refresh(ui.ctx());
            }
        });
    }

    /// 窄視窗的上方列：左邊頁面和設定，右邊重新整理。資料時間放不下，就不顯示。
    fn topbar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            for tab in Tab::ALL {
                if ui.selectable_label(self.is_on(tab), tab.label()).clicked() {
                    self.open_tab(tab);
                }
            }
            if ui
                .selectable_label(self.settings.is_some(), "設定")
                .clicked()
            {
                self.open_settings();
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if refresh_button(ui, self.fetch.is_loading()).clicked() {
                    self.refresh(ui.ctx());
                }
            });
        });
    }
}

/// 警示訊息：一張橘黃色邊框的卡片。沒有訊息就什麼都不畫。
fn banner(ui: &mut egui::Ui, messages: &[String]) {
    if messages.is_empty() {
        return;
    }
    let p = theme::palette(ui);
    theme::card_frame(p)
        .stroke(egui::Stroke::new(1.0, p.warn))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            for message in messages {
                // 錯誤用警示色（橘黃），不用紅色：紅色留給「漲」
                ui.colored_label(p.warn, message);
            }
        });
    ui.add_space(theme::space::MD);
}
