# 資產管理總覽 — Rust 桌面版規劃書

## 0. 背景與目標

把現有的「資產管理總覽」（一個讀 Google Sheet「資產管理」的網頁 dashboard）改寫成 **Rust + egui 的桌面 app**，同一套程式碼產出 **Windows** 和 **macOS** 版本。

- **主要目的是透過和 AI 協作理解 Rust 的開發流程**（程式碼由 AI 實作，我負責方向與驗收）。功能對齊現有 dashboard 即可，不追求一次做完。
- **唯讀**：app 只讀 Sheet，不寫入。記帳、匯入、快照都由另一個系統（iris，Google Apps Script）負責。
- 單人自用，不需要多使用者、不上架。

## 1. 技術選型

| 項目 | 選擇 | 備註 |
|---|---|---|
| GUI | `eframe` / `egui` | immediate mode |
| 圖表 | `egui_plot` | 折線、長條、面積；圓環圖自己用 `Painter` 畫 |
| 表格 | `egui_extras`（`TableBuilder`） | 欄寬、斑馬紋、撐滿寬度 |
| 畫面預覽 | `egui_kittest`（只在測試用） | 用假資料把各頁畫成 PNG，不需要真的資料或金鑰 |
| HTTP | `reqwest`（blocking） | 不引入 async／tokio；讀取放在背景 thread（見 §6） |
| Google 認證 | 自己簽 JWT（`jsonwebtoken`，RS256）換 access token | service account；scope：`spreadsheets.readonly`。不用 `yup-oauth2`（只有 async 版） |
| JSON | `serde` / `serde_json` | |
| 日期 | `chrono` | |
| 錯誤處理 | `thiserror`（core/sheets）、`anyhow`（app） | |
| 設定與快取路徑 | `directories` | 各 OS 的標準 config/cache 目錄 |
| 金額型別 | `f64` | 唯讀＋顯示時四捨五入，`f64` 夠用；不做會計運算 |

## 2. Repo 結構（cargo workspace）

```
.
├─ Cargo.toml              # workspace
├─ CLAUDE.md
├─ PLAN.md
├─ assets/fonts/           # 中文字型（Noto Sans TC，OFL 授權）
├─ crates/
│  ├─ core/                # 純邏輯：資料模型＋所有計算，不碰網路、不碰 UI
│  ├─ sheets/              # Google Sheets API 讀取 → core 的 struct
│  └─ app/                 # eframe 桌面程式
└─ .github/workflows/       # ci.yml（每次 push 檢查）、release.yml（推 tag 發行）
```

依賴方向：`app → sheets → core`，`app → core`。**core 不依賴任何 I/O**，方便寫單元測試。

## 3. 資料來源

試算表「資產管理」。Sheet ID 放設定檔，**不寫死在程式、不進 git**。

用 Sheets API `spreadsheets.values.batchGet` 一次讀三個範圍，參數：
- `valueRenderOption=UNFORMATTED_VALUE`：直接拿數字，不用解析 `7,327,399` 或 `24.0%`
- `dateTimeRenderOption=FORMATTED_STRING`

### 3.1 「圖表」分頁（A:J）—— 總覽數字、配置、持倉

版面是「區塊式」，不是一般的表格，要按位置解析：

- **標籤／數值對**：從第 1 列往下，直到 A 欄出現「代號」為止。每列有三組 `(A,B)`、`(C,D)`、`(E,F)`，標籤非空才收。
  會用到的標籤：`總資產`、`總價值`（股票市值）、`總收益`、`收益率`、`現金合計`、`實體資產`、`應收款項`。其餘照收，之後可用。
- **配置表**：找 G 欄等於 `定義` 的那一列，往下逐列讀 `G=類別, H=價值, I=當前占比, J=期望占比`，直到 G 欄空白。
  目前類別有：現金流、攻擊、避險、防禦、現金。
- **持倉**：A 欄等於 `代號` 的那一列是表頭，往下讀到 A 欄空白：
  `代號, 名稱, 股數, 總成本, 單位成本, 當前市價, 當前價值, 幅度, 淨幅度`

> 解析時找不到 `代號` 或 `定義` 這些錨點要回傳明確錯誤，不要默默給空資料。

### 3.2 「每日快照」分頁

欄位：`日期, 類型, 鍵, 單價, 市值, 狀態`。資料量約 1.8 萬列。

- 總資產走勢只取 `類型=合計` 且 `鍵=總資產` 的列。
- 同一天出現多列時，取最後一列。

### 3.3 「消費」分頁

欄位：`日期, 時間, 收支, 金額, 幣別, 分類, 子分類, 帳戶, 備註, 分析類型, 計入支出, source_uid, 修改時間, 批次`

`分析類型` 決定怎麼歸類：
- `生活支出`、`未分類` → 生活支出（加）
- `退款` → 生活支出（減）
- `一次性支出` → 一次性支出
- `薪資收入` → 收入
- 其他（例如 `內部轉帳`）→ 忽略

## 4. 功能規格（對齊現有 dashboard）

### 全域
- 三個頁面：**總覽／投資／收支**，用左側欄切換（窄視窗時改成上方一列，見下方「外觀與 RWD」）
- **隱藏金額**開關：所有金額顯示成 `***`
- **展示模式**開關：投資相關金額 ×0.1（收支頁維持真實金額，只有「可動用現金」跟著縮小）
- **深色模式**開關：預設跟隨系統；手動切換後會記住
- 以上三個開關都在設定頁的「顯示」區塊，改了立即生效。隱藏金額、展示模式每次開 app 都是關的
- 頂部一句摘要：總資產、近 1 月變化率、偏離期望最多的類別與差距、現金可撐幾個月
- **台股配色：漲紅、跌綠**。紅綠只用在漲跌，分類圖表不要用紅綠。
- 數字格式：千分位；圖表軸用「萬」為單位

### 外觀與 RWD
- 方針：簡潔、舒適，不做華麗動畫。暖色調中性色，亮色／暗色兩套配色；區塊放在圓角卡片裡，表格有外框
- 間距、圓角、字級集中在 `theme.rs` 的常數（design tokens），常用元件做成 `UiExt` 擴充方法
- 依「視窗寬度 − 側欄寬度」分三級：Compact（< 720）、Medium（720～1100）、Wide（≥ 1100）
  - Compact：側欄收成上方一列；支出分類改成圓環在上、表格在下；配置表藏「當前 → 期望」
  - Wide：內容最寬 1200，置中
- 數字卡片依寬度自動平均分排（例如 5 張排成 3＋2，不排成 4＋1）；同一排高度一致
- 持倉表依表格本身的寬度決定顯示幾欄（8／7／6／5 欄），代號、名稱、市值、幅度、淨幅度一定顯示
- 視窗最小 480×480

### 總覽
1. **KPI 卡片**：總資產（大卡，附近 1 月變化）、股票市值（附未實現損益與收益率）、現金（附占配置比）、應收款、實體資產（附「避險」占配置比）
2. **總資產走勢**：折線＋面積，期間切換 1 月／3 月／1 年／全部（預設 1 年），顯示該期間變化金額與變化率。滑鼠移上去要顯示日期與數值。
3. **回撤**：目前距高點（% 與金額）、歷史高點與日期、最大回撤與日期，再加一張回撤面積圖

### 投資
1. **配置：當前 vs 期望**：每類一條橫條，標出期望位置；差距 ≥ 5 個百分點要警示色
2. **再平衡試算**：依準備金月數（見收支頁）計算各類的現值、目標值、調整金額
3. **持倉明細表**：代號、名稱、股數、成本、市值（附小橫條）、占股票比、幅度、淨幅度；點欄位標題可以排序，預設依市值由大到小

### 收支
1. **生活開銷摘要**：近 12 月平均（附一次性支出合計）、近 3 月平均（附對比 12 月的變化，> +15% 警示）、本月到目前（附資料截至日期）、現金可撐月數
2. **每月堆疊長條圖**：最近 24 個月，生活支出＋一次性支出，加一條近 12 月平均的虛線；最新一個月（未完）淡化顯示
3. **準備金選擇**：0／6／12／18／24 個月（預設 12），顯示準備金與可動用現金（可動用現金為負要警示）
4. **支出分類**：圓環圖＋表格（分類、占比、月均、比前 12 月）；點某個分類可以下鑽看子分類，有「← 全部分類」可返回

## 5. 計算規則（全部放 core，每條都要有單元測試）

- **本月**：以「今天」所在的月份為「本月（未完）」，不是消費資料裡最新的月份（避免月初尚未匯入時，把上個月誤判成未完）。近 3／12 月平均只算本月之前的完整月份。core 不讀系統時間，`today` 由 app 傳入。
- **月份補 0**：從第一筆紀錄的月份到本月，中間沒有紀錄的月份要補一列 0（本月沒資料也補 0）。
- **可撐月數** = 現金合計 ÷ 近 12 月平均生活支出
- **期間變化**：用最新快照，對比 30／91／365 天前（取當天或之前最近的一筆；不夠久就取最早一筆）。「全部」= 對比第一筆。
- **回撤**：每天的總資產 ÷ 到當天為止的歷史最高 − 1
- **配置差距百分點** = (當前占比 − 期望占比) × 100，四捨五入到小數 2 位
- **占股票比** = 單檔當前價值 ÷ 所有持倉當前價值合計
- **準備金** = 月數 × 近 12 月平均生活支出；**可動用現金** = 現金合計 − 準備金
- **再平衡**：總額 = 各類價值加總 − 準備金；現金類的現值要先扣準備金；目標值 = 總額 × 期望占比；調整 = 目標值 − 現值
- **分類比較**：近 12 個完整月 vs 再前 12 個月。前 12 月不足 12 個月或為 0 時，變化率顯示「—」。占比 = 該類近 12 月 ÷ 所有分類近 12 月合計；月均 = 近 12 月 ÷ 12。子分類的占比是占「該分類」的比例。

## 6. App 架構

- **狀態**：畫面上的資料和「抓資料」的狀態分開放，因為有快取時，「顯示舊資料」和「正在抓新資料」會同時成立：
  - `data: Option<Loaded>`：`Loaded` = 原始資料＋`Derived`＋抓取時間＋是否來自快取
  - `fetch: FetchState` = `Idle | Loading(Receiver) | Failed(String)`；抓失敗時保留舊資料，只顯示錯誤
- **非同步讀取**：egui 的 UI 不能卡住。讀取放在背景 thread（`std::thread`＋`mpsc` channel，不用 tokio），成功後在背景順便寫快取；背景送出結果後呼叫 `ctx.request_repaint()` 叫醒 UI，`App::logic()` 每幀 `try_recv()`。
- **啟動流程**：先讀本機快取（JSON）馬上顯示，背景再去拉最新資料，回來後替換並寫回快取。畫面角落顯示「資料時間」和「重新整理」按鈕。
- **計算時機**：資料進來時一次算完所有衍生值，存成 `Derived` struct，不要每幀重算。只有 UI 切換（期間、準備金月數、排序）時才重算對應部分。
- **記住介面狀態**：開啟 eframe 的 `persistence`，深色模式與視窗大小存在本機（Windows：`%APPDATA%mo\data`），不含任何金鑰或資料。
- **中文字型**：`include_bytes!` 嵌入 `assets/fonts/` 的 Noto Sans TC，在 `CreationContext` 註冊到 `Proportional` 和 `Monospace` 字型族的最前面。**第一步就要做**，不然中文全部是方塊。

## 7. 認證與設定

- 用 **Google service account**，並把「資產管理」試算表以**檢視者**權限分享給 service account 的 email。
- 設定檔放在 `directories` 的 config 目錄，例如 `config.toml`：
  ```toml
  spreadsheet_id = "..."
  service_account_key = "/path/to/key.json"
  ```
- 金鑰 JSON 放在 repo 外面。`.gitignore` 要擋 `*.json` 金鑰、`config.toml`、快取檔。
- 不用系統 keyring：Windows 憑證管理員單筆大約只能存 2.5KB，service account JSON 很接近這個上限。
- 首次啟動找不到設定時，顯示設定畫面，讓使用者填 Sheet ID、選金鑰檔路徑。

## 8. 跨平台建置

- 開發在 Windows 上進行。
- `.github/workflows/ci.yml`：每次 push 時在 `windows-latest`、`macos-latest` 各跑 `fmt --check`、`clippy --all-targets -D warnings`、`test`（都加 `--locked`）。不需要任何 secret。
- `.github/workflows/release.yml`：推 `v*` tag 時觸發。流程是 version → windows／macos → publish：
  - version：tag 必須等於 `v` + `Cargo.toml` 的版本，不一致就停。
  - windows：`cargo build --release` → `amo-windows-x64.zip`。
  - macos：`cargo bundle --release` → `Amo.app` → 用 `ditto` 壓成 `amo-macos-arm64.zip`。
  - publish：兩個都成功才用 `gh release create` 建立 Release。只有這個 job 有 `contents: write`。
- 發新版的步驟：改 workspace `Cargo.toml` 的 `version` → commit → `git tag v0.x.y` → `git push origin v0.x.y`。
- release profile：`lto = true`、`codegen-units = 1`、`strip = true`。`cargo run` 的 dev profile 不受影響。
- cargo-bundle 的設定在 `crates/app/Cargo.toml` 的 `[package.metadata.bundle]`（0.12 起，macOS 專屬欄位放在 `bundle.osx` 子表格）。
- macOS 用 `cargo-bundle` 包成 `.app`。不做 Apple 簽章／公證，自用時第一次開啟用右鍵「打開」。
- 先只出 Apple Silicon（aarch64）版本；需要的話再加 x86_64 或 universal binary。

## 9. 分階段（每階段都要能跑）

| 階段 | 內容 | 會接觸到的 Rust |
|---|---|---|
| **P0** | workspace 骨架、eframe 空視窗、中文字型、三個分頁籤 | cargo workspace、eframe 基本結構 |
| **P1** | core：資料模型＋§5 所有計算；用手寫的假資料寫單元測試 | struct/enum、iterator、`Option`/`Result`、測試 |
| **P2** | sheets：service account 認證、batchGet、解析三個分頁成 core struct | serde、錯誤型別、HTTP、生命週期 |
| **P3** | app 接資料：背景讀取、`LoadState`、本機快取、重新整理 | thread/channel（或 async）、所有權搬移 |
| **P4** | 總覽頁：KPI＋走勢＋回撤 | egui 版面、egui_plot |
| **P5** | 投資頁：配置條、再平衡、可排序持倉表 | 排序、閉包、自訂繪圖 |
| **P6** | 收支頁：摘要、堆疊長條、準備金、圓環圖下鑽 | `Painter` 畫圓環、互動狀態 |
| **P7** | 隱藏金額／展示模式、設定畫面、GitHub Actions 雙平台發行 | trait／格式化、CI |
| **P8（加分）** | 資料健康檢查：快照超過 3 天沒更新、消費匯入超過 30 天、「圖表」分頁錨點缺失時顯示警示 | |
| **P9a** | 介面改版：側欄、卡片、亮／暗配色、表格外框、設定頁的顯示開關（深色模式會記住）、假資料預覽截圖 | extension trait、trait object（`Box<dyn FnOnce>`）、跨幀狀態 |
| **P9b** | RWD：三級斷點、側欄收合、數字卡片分排、表格依寬度藏欄、大螢幕置中 | derive `Ord` 的 enum、迭代器 `by_ref`、純函式測試 |

## 10. 完成定義

- Windows 和 macOS 都能開啟，中文正常顯示
- 三個分頁的數字和現有 dashboard 一致（拿同一天的資料對照）
- core 的每條計算規則都有測試，`cargo test` 全過
- `cargo clippy -- -D warnings` 沒有警告
- 斷網時用快取資料開啟，並清楚標示資料時間
