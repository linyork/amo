// release 版在 Windows 上不要多開一個黑色 console 視窗
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod fonts;
mod tab;

use eframe::egui;
use tab::Tab;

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

/// 整個 app 的狀態。P3 會換成 `AppState { data, ui }`。
#[derive(Default)]
struct AmoApp {
    tab: Tab,
}

impl AmoApp {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        fonts::install_cjk_font(&cc.egui_ctx);
        Self::default()
    }
}

impl eframe::App for AmoApp {
    /// 每一幀都會被呼叫：在這裡「重新描述整個畫面」（immediate mode）。
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        egui::Panel::top("tabs").show(ui, |ui| {
            ui.horizontal(|ui| {
                for tab in Tab::ALL {
                    ui.selectable_value(&mut self.tab, tab, tab.label());
                }
            });
        });

        egui::CentralPanel::default().show(ui, |ui| match self.tab {
            Tab::Overview => ui.heading("總覽（P4）"),
            Tab::Invest => ui.heading("投資（P5）"),
            Tab::Cashflow => ui.heading("收支（P6）"),
        });
    }
}
