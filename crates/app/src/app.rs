//! `AmoApp`：整個 app 的狀態，以及改變狀態的動作。≈ Laravel 的 Controller。
//!
//! - 這個檔案：狀態有哪些、啟動時怎麼初始化、每一幀先處理背景結果（[`eframe::App::logic`]）、
//!   使用者動作（切頁、打開設定、重新整理）怎麼改狀態。
//! - [`shell`]：外框畫面（側欄／上方列、內容區、警示），依狀態把畫面「組」起來。
//!
//! `shell` 是這個模組的**子模組**，所以看得到 `AmoApp` 的私有欄位；
//! 其他模組（`pages`、`data`）看不到，只能透過 `show(…)` 的參數拿到它們需要的那一部分。

mod shell;

use std::path::PathBuf;

use amo_core::cashflow::DEFAULT_RESERVE_MONTHS;
use chrono::{Local, NaiveDate};
use eframe::egui;

use crate::data::fetch::{self, FetchState};
use crate::data::{Loaded, cache};
use crate::pages::{cashflow, invest, overview, settings};
use crate::tab::Tab;
use crate::ui::{self, format::Privacy};

/// 整個 app 的狀態。
pub struct AmoApp {
    tab: Tab,
    /// 總覽頁的 UI 狀態（走勢圖期間）
    overview: overview::State,
    /// 投資頁的 UI 狀態（持倉表排序）
    invest: invest::State,
    /// 收支頁的 UI 狀態（分類下鑽）
    cashflow: cashflow::State,
    /// 準備金月數：投資頁（再平衡）和收支頁共用同一個值
    reserve_months: u32,
    /// 「隱藏金額」「展示模式」開關（在設定畫面切換）
    privacy: Privacy,
    /// 設定畫面：`Some` = 開著（裡面是表單內容），`None` = 關著。
    /// 「開著」和「表單內容」放在一起，就不會有「關著卻留著半填的表單」這種狀態。
    settings: Option<settings::Form>,
    /// 畫面上的資料：可能來自快取，也可能是剛抓到的。`None` = 還沒有任何資料。
    data: Option<Loaded>,
    /// 抓最新資料的狀態，和 `data` 分開：有舊資料時也可以同時在抓。
    fetch: FetchState,
    /// 本機快取檔的路徑；找不到使用者資料夾時是 `None`（就不存快取）
    cache_path: Option<PathBuf>,
    /// 不影響使用的提醒（快取讀寫失敗）
    notice: Option<String>,
}

impl AmoApp {
    /// 正式啟動：裝字型與外觀 → 讀快取（馬上有畫面）→ 背景抓最新資料。
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        ui::install(&cc.egui_ctx);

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
        let settings = fetch.needs_config().then(settings::Form::load);

        AmoApp {
            settings,
            data,
            fetch,
            cache_path,
            notice,
            // 4. 財務自由進度的報酬、年數、花費來源和預算（本機的 freedom.toml）
            overview: overview::State::load_saved(),
            ..Self::empty()
        }
    }

    /// 直接給資料：不讀設定檔、不讀快取、不連網路。給預覽截圖（`tests/preview.rs`）用。
    pub fn with_data(data: Loaded) -> Self {
        AmoApp {
            data: Some(data),
            ..Self::empty()
        }
    }

    /// 所有欄位的起始值。`new`、`with_data` 用 `..Self::empty()` 補上自己沒指定的欄位。
    fn empty() -> Self {
        AmoApp {
            tab: Tab::default(),
            overview: overview::State::default(),
            invest: invest::State::default(),
            cashflow: cashflow::State::default(),
            reserve_months: DEFAULT_RESERVE_MONTHS,
            privacy: Privacy::default(),
            settings: None,
            data: None,
            fetch: FetchState::Idle,
            cache_path: None,
            notice: None,
        }
    }

    /// 打開空白的設定畫面（不讀本機設定檔）。給預覽截圖用。
    pub fn open_blank_settings(&mut self) {
        self.settings = Some(settings::Form::default());
    }

    /// 打開財務自由進度的花費設定蓋板（不讀本機預算檔，從起始內容開始）。給預覽截圖用。
    pub fn open_budget_editor(&mut self) {
        self.overview.freedom.open_editor();
    }

    /// 切換「隱藏金額」。給預覽截圖用；app 裡是設定畫面的開關直接改 `privacy`。
    pub fn set_hide_amounts(&mut self, on: bool) {
        self.privacy.hide_amounts = on;
    }

    /// 「重新整理」按鈕：已經在抓就不重複抓。
    fn refresh(&mut self, ctx: &egui::Context) {
        if !self.fetch.is_loading() {
            self.fetch = fetch::start(ctx, self.cache_path.clone());
        }
    }

    /// 設定畫面按了「儲存」：用新設定重新抓。
    ///
    /// 如果舊的請求還在路上，直接換掉 `FetchState`：舊的 `Receiver` 被丟掉，
    /// 背景 thread 之後 `send` 會失敗，結果自然被忽略。
    fn refetch(&mut self, ctx: &egui::Context) {
        self.fetch = fetch::start(ctx, self.cache_path.clone());
        if self.fetch.needs_config() {
            self.settings = Some(settings::Form::load());
        }
    }

    /// 這個頁面是不是目前顯示的（設定畫面開著時，頁面都不算）。
    fn is_on(&self, tab: Tab) -> bool {
        self.settings.is_none() && self.tab == tab
    }

    /// 切換頁面。從設定畫面點頁面 = 不存檔離開。
    pub fn open_tab(&mut self, tab: Tab) {
        self.tab = tab;
        self.close_settings();
    }

    /// 關掉設定畫面，連同「花費設定」還沒儲存的草稿一起丟掉。
    fn close_settings(&mut self) {
        self.settings = None;
        self.overview.freedom.discard_settings_draft();
    }

    /// 打開設定畫面；已經開著就不重新讀檔（不然正在打的字會被蓋掉）。
    fn open_settings(&mut self) {
        if self.settings.is_none() {
            self.settings = Some(settings::Form::load());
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

impl eframe::App for AmoApp {
    /// 每一幀在 `ui()` 之前呼叫：收背景抓取的結果、跨過午夜就重算衍生值。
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

    /// 每一幀都會被呼叫：重新描述整個畫面（immediate mode）。實際內容在 `shell` 子模組。
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.draw(ui);
    }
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
