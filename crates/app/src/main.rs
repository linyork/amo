// release 版在 Windows 上不要多開一個黑色 console 視窗
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod cache;
mod derived;
mod fetch;
mod fonts;
mod format;
mod tab;
mod theme;
mod views;

use std::path::PathBuf;

use amo_core::cashflow::DEFAULT_RESERVE_MONTHS;
use chrono::{Local, NaiveDate};
use eframe::egui;

use crate::derived::Loaded;
use crate::fetch::FetchState;
use crate::format::Privacy;
use crate::tab::Tab;

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("資產管理總覽")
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
        egui::Panel::top("tabs").show(ui, |ui| {
            ui.horizontal(|ui| {
                for tab in Tab::ALL {
                    ui.selectable_value(&mut self.tab, tab, tab.label());
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    self.status_bar(ui);
                });
            });
        });

        // 每一幀依開關決定金額怎麼顯示；Privacy 和 Money 都是 Copy，直接傳值
        let privacy = self.privacy;
        let investment = privacy.investment();

        if let Some(loaded) = &self.data {
            egui::Panel::top("headline").show(ui, |ui| views::header::show(ui, loaded, investment));
        }

        let warn = ui.visuals().warn_fg_color;
        let messages: Vec<&str> = [self.failure(), self.notice.as_deref()]
            .into_iter()
            .flatten()
            .collect();
        // 沒有資料時是空切片：`&[Issue]` 實作了 Default（空切片），所以可以 unwrap_or_default
        let health = self
            .data
            .as_ref()
            .map(|loaded| loaded.derived.health.as_slice())
            .unwrap_or_default();
        if !messages.is_empty() || !health.is_empty() {
            egui::Panel::bottom("messages").show(ui, |ui| {
                for message in messages {
                    // 錯誤用警示色（橘黃），不用紅色：紅色留給「漲」
                    ui.colored_label(warn, message);
                }
                for issue in health {
                    // issue 是 core 的 Issue；實作了 Display，所以能直接放進 format!
                    ui.colored_label(warn, format!("資料提醒：{issue}"));
                }
            });
        }

        // 設定畫面開著時，佔用整個中間區域
        if let Some(form) = &mut self.settings {
            let outcome = egui::CentralPanel::default()
                .show(ui, |ui| views::settings::show(ui, form))
                .inner;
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

        egui::CentralPanel::default().show(ui, |ui| match &self.data {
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
                ),
                Tab::Cashflow => views::cashflow::show(
                    ui,
                    loaded,
                    &mut self.cashflow,
                    &mut self.reserve_months,
                    privacy,
                ),
            },
        });
    }
}

impl AmoApp {
    /// 右上角：隱私開關、資料時間、讀取中、重新整理（right_to_left 排版，所以先加的在最右邊）。
    fn status_bar(&mut self, ui: &mut egui::Ui) {
        // toggle_value：按一下切換 bool，開著的時候按鈕呈「按下」狀態
        ui.toggle_value(&mut self.privacy.demo, "展示模式")
            .on_hover_text("投資相關金額 ×0.1；收支頁維持真實金額");
        ui.toggle_value(&mut self.privacy.hide_amounts, "隱藏金額");
        if ui.button("設定").clicked() && self.settings.is_none() {
            self.settings = Some(views::settings::Form::load());
        }
        ui.separator();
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
        if let Some(loaded) = &self.data {
            let time = local_time(loaded);
            let source = if loaded.from_cache {
                "（快取）"
            } else {
                ""
            };
            ui.weak(format!("資料時間 {time}{source}"));
        }
    }

    fn failure(&self) -> Option<&str> {
        match &self.fetch {
            FetchState::Failed(message) | FetchState::NeedsConfig(message) => Some(message),
            _ => None,
        }
    }
}
