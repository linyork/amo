//! 純邏輯：資料模型與所有計算。
//!
//! 這個 crate **不可以有任何 I/O**（網路、檔案、UI）。
//! `Cargo.toml` 裡沒有列 reqwest、egui 之類的依賴，所以就算想用也 import 不到。
