//! 預覽截圖：用假資料把每一頁畫成 PNG，放在 `target/preview/`（不進 git）。
//!
//! 需要 GPU（或系統的軟體算圖），所以標成 `#[ignore]`：平常的 `cargo test` 和 CI 不會跑。
//! 要看畫面時手動執行：
//!
//! ```text
//! cargo test -p amo preview -- --ignored
//! ```

use std::path::PathBuf;

use eframe::egui::{Theme, Vec2};
use egui_kittest::Harness;

use crate::fetch::FetchState;
use crate::format::Privacy;
use crate::tab::Tab;
use crate::{AmoApp, fixtures, fonts, theme, views};

/// 預覽用的 app：資料直接給，不讀設定檔、不讀快取、不連網路。
fn app(tab: Tab) -> AmoApp {
    AmoApp {
        tab,
        overview: views::overview::State::default(),
        invest: views::invest::State::default(),
        cashflow: views::cashflow::State::default(),
        reserve_months: amo_core::cashflow::DEFAULT_RESERVE_MONTHS,
        privacy: Privacy::default(),
        settings: None,
        data: Some(fixtures::loaded()),
        fetch: FetchState::Idle,
        cache_path: None,
        notice: None,
    }
}

fn output_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/preview")
}

/// 畫一張：某一頁、某個寬高、亮色或暗色。
fn render(tab: Tab, size: Vec2, theme: Theme, name: &str) {
    render_app(app(tab), size, theme, name);
}

fn render_app(mut app: AmoApp, size: Vec2, theme: Theme, name: &str) {
    let mut harness = Harness::builder()
        .with_size(size)
        .with_theme(theme)
        .with_accessibility_check(false)
        .with_context_setup(|ctx| {
            fonts::install_cjk_font(ctx);
            theme::install(ctx);
        })
        .build_ui(|ui| app.draw(ui));
    // 字型在第一幀之後才生效，圖表也要幾幀才排好版
    harness.run_steps(6);
    let image = harness.render().expect("畫面轉成圖片");

    let dir = output_dir();
    std::fs::create_dir_all(&dir).expect("建立 target/preview");
    let path = dir.join(format!("{name}.png"));
    image.save(&path).expect("寫入 PNG");
    println!("{}", path.display());
}

const WIDE: Vec2 = Vec2::new(1280.0, 860.0);

/// 全部放在同一個測試裡依序畫：多個測試平行建立 GPU 裝置時，Windows 上會當掉。
#[test]
#[ignore = "需要 GPU；手動執行：cargo test -p amo preview -- --ignored"]
fn preview_pages() {
    for (tab, name) in [
        (Tab::Overview, "overview"),
        (Tab::Invest, "invest"),
        (Tab::Cashflow, "cashflow"),
    ] {
        render(tab, WIDE, Theme::Dark, &format!("{name}-dark"));
        render(tab, WIDE, Theme::Light, &format!("{name}-light"));
        // 整頁：高度拉長，看得到捲動到下方的內容
        render(tab, FULL, Theme::Light, &format!("{name}-full"));
        // RWD：中等寬度、窄視窗（都拉長看整頁）
        render(tab, MEDIUM, Theme::Light, &format!("{name}-medium"));
        render(tab, COMPACT, Theme::Light, &format!("{name}-compact"));
    }
    // 大螢幕：內容最寬 1200，置中
    render(Tab::Overview, HUGE, Theme::Light, "overview-huge");

    let mut settings = app(Tab::Overview);
    settings.settings = Some(views::settings::Form::default());
    render_app(settings, WIDE, Theme::Light, "settings-light");

    // 暗色＋開關打開的樣子
    let mut settings = app(Tab::Overview);
    settings.settings = Some(views::settings::Form::default());
    settings.privacy.hide_amounts = true;
    render_app(settings, WIDE, Theme::Dark, "settings-dark");
}

const FULL: Vec2 = Vec2::new(1280.0, 1900.0);
/// 視窗 1000 寬 → 內容區 804，是 Medium
const MEDIUM: Vec2 = Vec2::new(1000.0, 2000.0);
/// 視窗 600 寬 → Compact：側欄收成上方一列
const COMPACT: Vec2 = Vec2::new(600.0, 2400.0);
const HUGE: Vec2 = Vec2::new(1800.0, 900.0);
