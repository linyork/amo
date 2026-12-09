// release 版在 Windows 上不要多開一個黑色 console 視窗
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod cache;
mod derived;
mod fetch;
mod fonts;
mod format;
mod layout;
mod tab;
mod theme;
mod views;

#[cfg(test)]
mod fixtures;
#[cfg(test)]
mod preview;

use std::path::PathBuf;

use amo_core::cashflow::DEFAULT_RESERVE_MONTHS;
use chrono::{Local, NaiveDate};
use eframe::egui;

use crate::derived::Loaded;
use crate::fetch::FetchState;
use crate::format::Privacy;
use crate::layout::Breakpoint;
use crate::tab::Tab;
// 把 trait 引進來，`ui.card(…)`、`ui.nav_item(…)` 這些方法才看得到
use crate::views::widgets::UiExt;

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("資產管理總覽")
            // eframe 用 app_id 決定記憶檔的資料夾：Windows 是 %APPDATA%mo\data，
            // 和 config.toml 放在同一個 amo 資料夾底下
            .with_app_id("amo")
            // 再窄的話表格和卡片都擠不下了
            .with_min_inner_size([480.0, 480.0])
            .with_inner_size([1200.0, 800.0]),
        ..Default::default()
    };

    eframe::run_native(
        "資產管理總覽",
        options,
        Box::new(|cc| Ok(Box::new(AmoApp::new(cc)))),
    )
}

/// 本機的今天。core 不讀系統時間，由這裡傳進去（PLAN §5）。
fn today() -> NaiveDate {
    Local::now().date_naive()
}

/// 資料是什麼時候抓的（本機時間），例如 `2026-12-09 14:30`。
fn local_time(loaded: &Loaded) -> String {
    loaded
        .fetched_at
        .with_timezone(&Local)
        .format("%Y-%m-%d %H:%M")
        .to_string()
}

/// 整個 app 的狀態。
struct AmoApp {
    tab: Tab,
    /// 總覽頁的 UI 狀態（走勢圖期間）
    overview: views::overview::State,
    /// 投資頁的 UI 狀態（持倉表排序）
    invest: views::invest::State,
    /// 收支頁的 UI 狀態（分類下鑽）
    cashflow: views::cashflow::State,
    /// 準備金月數：投資頁（再平衡）和收支頁共用同一個值
    reserve_months: u32,
    /// 右上角的「隱藏金額」「展示模式」開關
    privacy: Privacy,
    /// 設定畫面：`Some` = 開著（裡面是表單內容），`None` = 關著。
    /// 「開著」和「表單內容」放在一起，就不會有「關著卻留著半填的表單」這種狀態。
    settings: Option<views::settings::Form>,
    /// 畫面上的資料：可能來自快取，也可能是剛抓到的。`None` = 還沒有任何資料。
    data: Option<Loaded>,
    /// 抓最新資料的狀態，和 `data` 分開：有舊資料時也可以同時在抓。
    fetch: FetchState,
    cache_path: Option<PathBuf>,
    /// 不影響使用的提醒（快取讀寫失敗）
    notice: Option<String>,
}

impl AmoApp {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        fonts::install_cjk_font(&cc.egui_ctx);
        theme::install(&cc.egui_ctx);

        // 1. 先讀快取，有的話馬上就有畫面
        let cache_path = cache::default_path();
        let (data, notice) = match cache_path.as_deref().map(cache::load) {
            Some(Ok(Some(cached))) => (
                Some(Loaded::new(cached.fetched_at, cached.data, true, today())),
                None,
            ),
            Some(Err(error)) => (None, Some(format!("快取讀取失敗，已略過：{error:#}"))),
            // 沒有快取目錄，或第一次啟動還沒有快取
            None | Some(Ok(None)) => (None, None),
        };

        // 2. 背景去抓最新的。路徑要 clone：一份搬進背景 thread，一份留著給「重新整理」用
        let fetch = fetch::start(&cc.egui_ctx, cache_path.clone());
        // 3. 沒有設定檔（第一次使用）→ 直接打開設定畫面
        let settings = fetch.needs_config().then(views::settings::Form::load);

        AmoApp {
            tab: Tab::default(),
            overview: views::overview::State::default(),
            invest: views::invest::State::default(),
            cashflow: views::cashflow::State::default(),
            reserve_months: DEFAULT_RESERVE_MONTHS,
            privacy: Privacy::default(),
            settings,
            data,
            fetch,
            cache_path,
            notice,
        }
    }

    fn refresh(&mut self, ctx: &egui::Context) {
        if !self.fetch.is_loading() {
            self.fetch = fetch::start(ctx, self.cache_path.clone());
        }
    }

    /// 設定畫面按了「儲存」：用新設定重新抓。
    /// 如果舊的請求還在路上，直接換掉 FetchState：舊的 Receiver 被丟掉，
    /// 背景 thread 之後 send 會失敗，結果自然被忽略（fetch.rs 的 `let _ = tx.send`）。
    fn refetch(&mut self, ctx: &egui::Context) {
        self.fetch = fetch::start(ctx, self.cache_path.clone());
        if self.fetch.needs_config() {
            self.settings = Some(views::settings::Form::load());
        }
    }
}

impl eframe::App for AmoApp {
    /// 每一幀在 `ui()` 之前呼叫：處理背景傳回來的結果。
    fn logic(&mut self, _ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if let Some(result) = self.fetch.poll() {
            match result {
                Ok(fetched) => {
                    self.notice = fetched.cache_error.map(|e| format!("快取寫入失敗：{e}"));
                    // 舊的 Loaded 在這裡被新的取代，舊資料的記憶體自動釋放
                    self.data = Some(Loaded::new(
                        fetched.fetched_at,
                        fetched.data,
                        false,
                        today(),
                    ));
                }
                Err(error) => {
                    let mut message = fetch::describe(&error);
                    // 抓失敗時畫面上的資料不會消失，說清楚那是哪一次的資料
                    if let Some(loaded) = &self.data {
                        message.push_str(&format!("。畫面上是 {} 讀到的資料", local_time(loaded)));
                    }
                    self.fetch = FetchState::Failed(message);
                }
            }
        }
        if let Some(loaded) = &mut self.data {
            loaded.refresh_today(today());
        }
    }

    /// 每一幀都會被呼叫：在這裡「重新描述整個畫面」（immediate mode）。
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.draw(ui);
    }
}

impl AmoApp {
    /// 畫整個畫面。和 `App::ui` 分開：預覽截圖（preview.rs）沒有 `eframe::Frame`，直接呼叫這個。
    fn draw(&mut self, ui: &mut egui::Ui) {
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
                        let width = full.min(layout::CONTENT_MAX_WIDTH + 2.0 * f32::from(side));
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
            ui.card(|ui| views::settings::display(ui, &mut self.privacy));
            ui.add_space(theme::space::MD);
            let outcome = ui.card(|ui| views::settings::show(ui, form));
            // form 的借用到上一行就結束了，這裡才能改 self.settings
            match outcome {
                Some(views::settings::Outcome::Saved) => {
                    self.settings = None;
                    self.refetch(ui.ctx());
                }
                Some(views::settings::Outcome::Cancelled) => self.settings = None,
                None => {}
            }
            return;
        }

        ui.page_title(self.tab.label());
        if let Some(loaded) = &self.data {
            views::header::show(ui, loaded, investment);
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
                Tab::Overview => views::overview::show(ui, loaded, &mut self.overview, investment),
                Tab::Invest => views::invest::show(
                    ui,
                    loaded,
                    &mut self.invest,
                    &mut self.reserve_months,
                    investment,
                    bp,
                ),
                Tab::Cashflow => views::cashflow::show(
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
            let loading = self.fetch.is_loading();
            ui.horizontal(|ui| {
                if ui
                    .add_enabled(!loading, egui::Button::new("重新整理"))
                    .clicked()
                {
                    self.refresh(ui.ctx());
                }
                if loading {
                    ui.spinner();
                }
            });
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
                let loading = self.fetch.is_loading();
                if ui
                    .add_enabled(!loading, egui::Button::new("重新整理"))
                    .clicked()
                {
                    self.refresh(ui.ctx());
                }
                if loading {
                    ui.spinner();
                }
            });
        });
    }

    /// 這個頁面是不是目前顯示的（設定畫面開著時，頁面都不算）。
    fn is_on(&self, tab: Tab) -> bool {
        self.settings.is_none() && self.tab == tab
    }

    /// 切換頁面。從設定畫面點頁面 = 不存檔離開。
    fn open_tab(&mut self, tab: Tab) {
        self.tab = tab;
        self.settings = None;
    }

    /// 打開設定畫面；已經開著就不重新讀檔（不然正在打的字會被蓋掉）。
    fn open_settings(&mut self) {
        if self.settings.is_none() {
            self.settings = Some(views::settings::Form::load());
        }
    }

    /// 要顯示在內容區上方的警示：抓取失敗、快取問題、資料健康檢查。
    fn messages(&self) -> Vec<String> {
        let failure = match &self.fetch {
            FetchState::Failed(message) | FetchState::NeedsConfig(message) => Some(message.clone()),
            _ => None,
        };
        let health = self
            .data
            .iter()
            .flat_map(|loaded| &loaded.derived.health)
            // issue 是 core 的 Issue；實作了 Display，所以能直接放進 format!
            .map(|issue| format!("資料提醒：{issue}"));
        failure
            .into_iter()
            .chain(self.notice.clone())
            .chain(health)
            .collect()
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
