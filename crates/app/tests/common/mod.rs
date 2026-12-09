//! `tests/` 底下各個整合測試共用的東西。
//!
//! 放在 `common/mod.rs`（而不是 `common.rs`）：cargo 會把 `tests/` 底下每個 `.rs` 當成獨立的測試執行檔，
//! 子資料夾裡的檔案則不會，所以共用程式碼要放進資料夾。

pub mod fixtures;
