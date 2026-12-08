// release 版在 Windows 上不要多開一個黑色 console 視窗
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod cache;
mod derived;
mod fetch;
mod fonts;
mod tab;

use std::path::PathBuf;

use chrono::{Local, NaiveDate};
use eframe::egui;

use crate::derived::Loaded;
use crate::fetch::FetchState;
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

/// 整個 app 的狀態。
struct AmoApp {
    tab: Tab,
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

        AmoApp {
            tab: Tab::default(),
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
                Err(error) => self.fetch = FetchState::Failed(fetch::describe(&error)),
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

        let warn = ui.visuals().warn_fg_color;
        let messages: Vec<&str> = [self.failure(), self.notice.as_deref()]
            .into_iter()
            .flatten()
            .collect();
        if !messages.is_empty() {
            egui::Panel::bottom("messages").show(ui, |ui| {
                for message in messages {
                    // 錯誤用警示色（橘黃），不用紅色：紅色留給「漲」
                    ui.colored_label(warn, message);
                }
            });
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
                Tab::Overview => overview(ui, loaded),
                Tab::Invest => invest(ui, loaded),
                Tab::Cashflow => cashflow(ui, loaded),
            },
        });
    }
}

impl AmoApp {
    /// 右上角：資料時間、讀取中、重新整理（right_to_left 排版，所以先加的在最右邊）。
    fn status_bar(&mut self, ui: &mut egui::Ui) {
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
            let time = loaded
                .fetched_at
                .with_timezone(&Local)
                .format("%Y-%m-%d %H:%M");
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
            FetchState::Failed(message) => Some(message),
            _ => None,
        }
    }
}

// ── 各分頁的暫時內容：確認資料有接上，正式版面在 P4～P6 ─────────────

fn overview(ui: &mut egui::Ui, loaded: &Loaded) {
    ui.heading("總覽（P4）");
    let p = &loaded.data.portfolio;
    let d = &loaded.derived;
    ui.label(format!("總資產：{:.0}", p.summary.total_assets));
    if let (Some(first), Some(last)) = (d.daily.first(), d.daily.last()) {
        ui.label(format!(
            "每日快照：{} 天（{}～{}）",
            d.daily.len(),
            first.date,
            last.date
        ));
    }
    if let Some(dd) = &d.drawdown_summary {
        ui.label(format!("目前距高點：{:.2}%", dd.current * 100.0));
    }
}

fn invest(ui: &mut egui::Ui, loaded: &Loaded) {
    ui.heading("投資（P5）");
    let p = &loaded.data.portfolio;
    let categories: Vec<&str> = p.allocations.iter().map(|a| a.category.as_str()).collect();
    let codes: Vec<&str> = p.holdings.iter().map(|h| h.code.as_str()).collect();
    ui.label(format!(
        "配置 {} 類：{}",
        categories.len(),
        categories.join("、")
    ));
    ui.label(format!("持倉 {} 檔：{}", codes.len(), codes.join("、")));
}

fn cashflow(ui: &mut egui::Ui, loaded: &Loaded) {
    ui.heading("收支（P6）");
    let d = &loaded.derived;
    match d.spending.avg_12 {
        Some(avg) => ui.label(format!("近 12 月平均生活支出：{avg:.0}")),
        None => ui.label("近 12 月平均生活支出：—"),
    };
    ui.label(format!("本月到目前：{:.0}", d.spending.month_to_date));
    if let Some(date) = d.latest_expense {
        ui.label(format!("資料截至：{date}"));
    }
    if let Some(runway) = d.runway {
        ui.label(format!("現金可撐：{runway:.1} 個月"));
    }
    let skipped = loaded.data.skipped_foreign_expenses;
    if skipped > 0 {
        ui.weak(format!("（略過 {skipped} 筆非台幣支出）"));
    }
}
