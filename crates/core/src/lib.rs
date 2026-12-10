//! 純邏輯：資料模型與所有計算。
//!
//! 這個 crate **不可以有任何 I/O**（網路、檔案、UI）。
//! `Cargo.toml` 裡沒有列 reqwest、egui 之類的依賴，所以就算想用也 import 不到；
//! chrono 也關掉了 `clock` feature，所以連「讀系統時間」都做不到，`today` 只能由呼叫端傳進來。

pub mod allocation;
pub mod budget;
pub mod cashflow;
pub mod freedom;
pub mod health;
pub mod model;
pub mod month;
pub mod trend;

#[cfg(test)]
mod test_util;
