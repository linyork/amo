//! 執行檔入口。所有程式都在 lib（`src/lib.rs`），這裡只負責啟動。

// release 版在 Windows 上不要多開一個黑色 console 視窗
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() -> eframe::Result {
    amo::run()
}
