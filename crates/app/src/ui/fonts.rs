//! 中文字型：把 Noto Sans TC 嵌進執行檔並註冊給 egui。egui 內建字型沒有中文字。

use std::sync::Arc;

use eframe::egui::{self, FontData, FontDefinitions, FontFamily};

/// 編譯期把字型檔整個嵌進執行檔。
/// 型別是 `&'static [u8]`：資料就在 .exe 裡，所以活得跟整個程式一樣久。
const NOTO_SANS_TC: &[u8] = include_bytes!("../../../../assets/fonts/NotoSansTC-Regular.otf");

const FONT_NAME: &str = "NotoSansTC";

/// 把 Noto Sans TC 註冊到 Proportional 與 Monospace 的最前面，
/// 不然中文全部顯示成方塊。
pub fn install_cjk_font(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();

    fonts.font_data.insert(
        FONT_NAME.to_owned(),
        Arc::new(FontData::from_static(NOTO_SANS_TC)),
    );

    for family in [FontFamily::Proportional, FontFamily::Monospace] {
        fonts
            .families
            .entry(family)
            .or_default()
            .insert(0, FONT_NAME.to_owned());
    }

    ctx.set_fonts(fonts);
}
