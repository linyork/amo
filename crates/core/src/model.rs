//! 資料模型：sheets crate 解析試算表後產出這些 struct，其他計算都只吃它們。
//!
//! 金額一律 `f64`（PLAN §1：唯讀＋顯示時四捨五入，不做會計運算）。
//! 比率（收益率、占比、幅度）一律存「小數」：24.3% 存成 `0.243`。
//!
//! `Serialize`／`Deserialize` 是給 app 的本機快取用的。serde 只描述「資料長什麼樣」，
//! 真正把 JSON 寫進檔案的是 app，所以 core 依然沒有 I/O。

use std::collections::BTreeMap;

use chrono::NaiveDate;
use serde::{Deserialize, Serialize};

/// 從「資產管理」試算表讀進來的全部資料。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Portfolio {
    /// 「圖表」分頁上方的標籤／數值對
    pub summary: Summary,
    /// 「圖表」分頁的配置表（現金流、攻擊、避險、防禦、現金）
    pub allocations: Vec<Allocation>,
    /// 「圖表」分頁的持倉（0056、006208…）
    pub holdings: Vec<Holding>,
    /// 「每日快照」中 `類型=合計, 鍵=總資產` 的列，保持試算表原本的順序
    pub asset_history: Vec<AssetPoint>,
    /// 「消費」分頁，已依 `分析類型` 分好類；`內部轉帳` 這類會被忽略的列不會出現在這裡
    pub transactions: Vec<Transaction>,
}

/// 「圖表」分頁的標籤／數值對。
///
/// 會用到的標籤做成具名欄位：解析時缺了任何一個就是錯誤，
/// 計算端拿到 `Summary` 時就不用再處理「找不到 總資產」的情況。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Summary {
    /// 總資產
    pub total_assets: f64,
    /// 總價值（股票市值）
    pub stock_value: f64,
    /// 總收益（未實現損益）
    pub total_gain: f64,
    /// 收益率（小數）
    pub gain_rate: f64,
    /// 現金合計
    pub cash_total: f64,
    /// 實體資產
    pub physical_assets: f64,
    /// 應收款項
    pub receivables: f64,
    /// 其餘標籤照收（例如 `累計股利`、`國泰證券戶`），之後可用
    pub extra: BTreeMap<String, f64>,
}

/// 配置表的一列。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Allocation {
    /// 類別：現金流、攻擊、避險、防禦、現金
    pub category: String,
    /// 價值
    pub value: f64,
    /// 當前占比（小數）
    pub current_ratio: f64,
    /// 期望占比（小數）
    pub target_ratio: f64,
}

/// 持倉的一列。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Holding {
    /// 代號，例如 `0056`、`00679B`。是字串不是數字：`0056` 開頭的 0 不能掉。
    pub code: String,
    /// 名稱，例如 `元大高股息`
    pub name: String,
    /// 股數
    pub shares: f64,
    /// 總成本
    pub total_cost: f64,
    /// 單位成本
    pub unit_cost: f64,
    /// 當前市價
    pub price: f64,
    /// 當前價值
    pub value: f64,
    /// 幅度（小數）
    pub change_rate: f64,
    /// 淨幅度（小數，含股利）
    pub net_change_rate: f64,
}

/// 某一天的總資產。
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct AssetPoint {
    pub date: NaiveDate,
    pub total: f64,
}

/// 消費分頁的一筆紀錄。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Transaction {
    pub date: NaiveDate,
    /// 金額，永遠是正數；加或減由 `kind` 決定
    pub amount: f64,
    pub kind: TxKind,
    /// 分類，例如 `食`、`行`
    pub category: String,
    /// 子分類，例如 `早餐`、`捷運`；可能是空字串
    pub subcategory: String,
}

/// 依 `分析類型` 決定的歸類（PLAN §3.3）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TxKind {
    /// `生活支出`、`未分類` → 生活支出（加）
    Living,
    /// `退款` → 生活支出（減）
    Refund,
    /// `一次性支出`
    OneOff,
    /// `薪資收入`
    Salary,
}
