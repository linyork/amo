# amo — 資產管理總覽

用 Rust（eframe／egui）寫的桌面程式，**唯讀**讀取 Google 試算表「資產管理」，顯示總覽、投資、收支三個頁面。支援 Windows、macOS。

- 規格與分階段計畫：[PLAN.md](PLAN.md)
- 第一次設定 Google 連線：[docs/service-account-setup.md](docs/service-account-setup.md)

> 🔒 Sheet ID、service account 金鑰只放在本機的設定檔（`config.toml`），不進 git、不寫在程式碼裡。

### 本機檔案

app 只讀試算表、不寫入；使用者在 app 裡輸入的東西存在本機，都在 repo 外面、不會進 git。

| 檔案 | 位置 | 內容 |
|---|---|---|
| `config.toml` | 設定資料夾（Windows：`%APPDATA%mo\config\`） | Sheet ID、金鑰檔路徑 |
| `freedom.toml` | 和 `config.toml` 同一個資料夾，分開的檔案 | 財務自由進度：`[freedom]` 是預期年報酬、要撐幾年、每月花費來源（一改就存）；`[budget]` 是花費預算（每月固定花費、年度大額開銷，在總覽頁的「設定」蓋板或設定頁的「花費設定」編輯）。可以手動備份或修改；早期版本的 `budget.toml` 會自動接手 |
| 快取 JSON | 快取資料夾 | 上次抓到的資料，下次啟動先顯示 |

## 專案結構

### 整體分層

```
amo/
├─ crates/
│  ├─ core/     amo-core    純計算：資料模型＋所有計算規則，沒有任何 I/O    ≈ Laravel 的 Model＋Service
│  ├─ sheets/   amo-sheets  讀 Google Sheets API，解析成 core 的資料        ≈ Repository／API client
│  └─ app/      amo         桌面程式：狀態管理與畫面                       ≈ Controller＋View
├─ assets/fonts/            嵌進執行檔的中文字型（Noto Sans TC）
├─ assets/icon/             app 圖標與產生它的腳本（make_icon.py）
├─ docs/                    使用說明（service account 設定）
├─ .github/                 CI
├─ Cargo.toml               workspace 設定、共用 lint、release 最佳化
├─ rust-toolchain.toml      固定 Rust 版本
└─ PLAN.md                  規格與分階段計畫
```

依賴方向：`app → sheets → core`，反過來不行。core 的 `Cargo.toml` 沒有網路或 UI 套件，所以「core 不碰 I/O」是編譯器保證的，不只是約定。

`-p` 參數後面接的是 **crate 名稱**（`amo`、`amo-core`、`amo-sheets`），不是資料夾名稱。

Rust 不像 Laravel 用 `Controllers/`、`Models/` 這種**技術分類**開資料夾，而是：
- **crate** 分層（上面三個），依賴方向由 `Cargo.toml` 強制
- crate 裡面用**模組**依功能分，大的模組再拆子模組
- 模組寫法用 `foo.rs`＋`foo/` 資料夾：`foo.rs` 宣告子模組（`mod bar;`）並說明分工，子模組放在 `foo/bar.rs`

### core（amo-core）

```
crates/core/
├─ src/
│  ├─ lib.rs              模組宣告
│  ├─ model.rs            資料模型：Portfolio、Holding、Allocation、Transaction…
│  ├─ month.rs            YearMonth：「2026 年 11 月」這種月份值
│  ├─ trend.rs            總資產走勢：每日序列、期間變化、回撤
│  ├─ allocation.rs       投資：配置差距、再平衡、持倉列
│  ├─ health.rs           資料健康檢查（快照、消費太久沒更新）
│  ├─ freedom.rs          財務自由進度：安全提領上限（依報酬、年數）、目標、實際提領率、能撐幾年；卡片設定（Settings）的範圍檢查
│  ├─ budget.rs           花費預算：每月固定花費、年度大額開銷的小計與年總開銷
│  ├─ cashflow.rs         收支：宣告子模組並重新匯出（pub use）
│  ├─ cashflow/
│  │  ├─ monthly.rs       每月合計（缺的月份補 0）
│  │  ├─ summary.rs       生活開銷摘要：近 12／3 月平均
│  │  ├─ reserve.rs       可撐月數、準備金
│  │  └─ categories.rs    支出分類：近 12 月 vs 前 12 月
│  └─ test_util.rs        單元測試共用的小工具（只在測試時編譯）
└─ tests/                 整合測試
   ├─ common/mod.rs       整合測試共用的小工具
   ├─ spending_to_rebalance.rs   消費紀錄 → 摘要 → 準備金 → 再平衡，一路串起來
   └─ asset_history.rs    快照 → 每日序列 → 期間變化 → 回撤 → 健康檢查
```

### sheets（amo-sheets）

```
crates/sheets/
├─ src/
│  ├─ lib.rs              模組宣告、對外匯出
│  ├─ config.rs           本機設定檔 config.toml 的讀寫與檢查
│  ├─ auth.rs             service account：讀金鑰 → 簽 JWT → 換 access token
│  ├─ client.rs           呼叫 batchGet（唯一連網路的地方）
│  ├─ error.rs            這個 crate 的所有錯誤
│  ├─ cell.rs             一格儲存格，以及分頁的唯讀檢視 Grid
│  ├─ parse.rs            batchGet 的 JSON → core 的資料（不碰網路）
│  └─ parse/
│     ├─ chart.rs         「圖表」分頁：總覽數字、配置表、持倉
│     ├─ snapshot.rs      「每日快照」分頁：總資產走勢
│     └─ expense.rs       「消費」分頁：消費紀錄
├─ tests/
│  ├─ parse_batch_get.rs  用假的 API 回應測整段解析
│  └─ fixtures/           假的 batchGet JSON（數字都是編的）
└─ examples/fetch.rs      實際連一次 Google，確認設定正確（cargo run -p amo-sheets --example fetch）
```

### app（amo）

```
crates/app/
├─ src/
│  ├─ main.rs             執行檔入口，只呼叫 amo::run()
│  ├─ lib.rs              模組宣告、公開 API、run()（開視窗）
│  ├─ app.rs              AmoApp：狀態、啟動流程、狀態轉換               ≈ Controller
│  ├─ app/shell.rs        外框畫面：側欄／上方列、內容區置中、警示
│  ├─ tab.rs              三個分頁（總覽、投資、收支）
│  ├─ data.rs             資料層                                         ≈ Repository＋快取
│  ├─ data/
│  │  ├─ fetch.rs         在背景 thread 抓資料，不卡住畫面
│  │  ├─ cache.rs         本機快取：下次啟動先顯示上次的資料
│  │  ├─ freedom.rs       財務自由進度的設定與預算存成本機的 freedom.toml
│  │  └─ loaded.rs        畫面用的資料（Loaded）＋進來時先算好的衍生值（Derived）
│  ├─ ui.rs               跨頁共用的 UI 基礎                              ≈ Blade components＋CSS
│  ├─ ui/
│  │  ├─ theme.rs         顏色（亮／暗）、間距、字級、漲紅跌綠
│  │  ├─ fonts.rs         嵌入中文字型
│  │  ├─ layout.rs        RWD：依視窗寬度決定版面
│  │  ├─ format.rs        金額、百分比格式；隱藏金額、展示模式
│  │  ├─ widgets.rs       卡片、表格、開關等共用元件（UiExt）
│  │  └─ chart.rs         走勢圖共用的座標軸與提示
│  ├─ pages.rs            各頁畫面                                        ≈ View
│  └─ pages/
│     ├─ header.rs        頁面標題下方的摘要
│     ├─ reserve.rs       準備金月數選擇器（投資、收支共用）
│     ├─ overview.rs      總覽頁
│     ├─ overview/
│     │  ├─ freedom.rs       財務自由進度卡片（報酬、年數滑桿，每月花費輸入）
│     │  └─ budget.rs        花費設定（每月、年度項目，即時算目標與達成率）：蓋板和設定頁共用同一套版面
│     ├─ invest.rs        投資頁
│     ├─ invest/
│     │  ├─ allocations.rs   配置：當前 vs 期望
│     │  ├─ rebalance.rs     再平衡試算
│     │  └─ holdings.rs      持倉明細（排序、依寬度增減欄位）
│     ├─ cashflow.rs      收支頁（摘要、準備金）
│     ├─ cashflow/
│     │  ├─ monthly.rs       每月堆疊長條圖
│     │  ├─ categories.rs    支出分類（表格、排版）
│     │  └─ categories/
│     │     ├─ state.rs      下鑽狀態與子分類快取
│     │     └─ donut.rs      圓環圖的切塊、幾何與繪製
│     ├─ settings.rs      設定頁（顯示選項、連線表單的畫面）
│     └─ settings/form.rs 表單的資料與檢查（網址 → Sheet ID 等）
└─ tests/
   ├─ preview.rs          預覽截圖：用假資料把每一頁畫成 PNG
   └─ common/
      ├─ mod.rs
      └─ fixtures.rs      假資料（固定公式產生，每次畫面都一樣）
```

app 拆成 **lib＋bin**：程式都在 lib，`main.rs` 只負責啟動。這樣 `tests/` 的整合測試才能 `use amo::…`（整合測試只看得到 lib）。

每個檔案開頭的 `//!` 說明它負責什麼。`cargo doc --open --no-deps --document-private-items -p amo` 可以把這些註解看成一份網頁文件（app 的模組都是私有的，所以要加 `--document-private-items`）。

### 測試放在哪裡

Rust 有兩種測試，放的位置不同：

| | 單元測試 | 整合測試 |
|---|---|---|
| 位置 | 和程式碼同一個檔案，最下面的 `#[cfg(test)] mod tests { … }` | crate 的 `tests/` 資料夾，每個 `.rs` 是一支獨立的測試程式 |
| 看得到 | 這個模組的私有函式（`use super::*;`） | 只有 crate 公開（`pub`）的 API，和外部使用者一樣 |
| 用來測 | 單一函式的規則與邊界情況 | 多個模組串起來的完整流程 |
| 類比 | Jest 的 `foo.test.ts`、PHPUnit 的 Unit test | Laravel 的 Feature test |

為什麼單元測試和程式碼寫在同一個檔案？因為它要測私有函式（例如 `extract_id`、`slice_angles`）。Rust 的私有只開放給同一個模組，放在外面就看不到。`#[cfg(test)]` 讓這段只在 `cargo test` 時編譯，發行版裡沒有。

| crate | 單元測試 | 整合測試（`tests/`） | 測試資料 |
|---|---|---|---|
| core | 77 個，分散在各計算模組；共用工具在 `src/test_util.rs` | 10 個：`spending_to_rebalance`、`asset_history` | 程式裡直接寫的假數字 |
| sheets | 38 個：設定檔檢查、認證、儲存格轉型、三個分頁的解析 | 3 個：`parse_batch_get` | `tests/fixtures/batch_get.json` |
| app | 108 個：格式、RWD、排序、圓環幾何、快取、表單檢查等**不需要畫面**的邏輯 | 1 個：`preview`（預設略過，要 GPU） | `tests/common/fixtures.rs` |

幾個約定：
- **畫面程式碼裡的計算抽成純函式**再測（例如配置條的位置 `bar_geometry`、圓環的 `hit_test`），不需要真的開視窗。
- 畫面本身靠預覽截圖（見下方「畫面預覽截圖」）與實際操作驗證。
- `tests/common/` 放整合測試共用的程式碼。用資料夾而不是 `common.rs`：cargo 會把 `tests/` 底下每個 `.rs` 當成一支測試程式，子資料夾裡的則不會。
- 🔒 測試資料一律是編的，不放真實的 Sheet ID 或金額。

---

## 開發常用指令

### 先懂一個規則：`--` 分隔線

```powershell
cargo test -p amo-core -- --list
#          ^^^^^^^^^^^    ^^^^^^
#          給 cargo 的     給「測試程式」的
```

`--` 前面的參數是給 cargo 本身的（要編譯哪個 crate、要不要最佳化）；
`--` 後面的參數會原封不動交給被執行的程式（測試程式或 app）。

---

### 執行程式

```powershell
cargo run -p amo
```

編譯並開啟桌面程式。第一次比較久，之後只重新編譯有改的部分。

| 參數 | 用途 |
|---|---|
| `-p amo` | 指定要執行哪個 crate。workspace 裡只有 `amo` 是執行檔，但寫出來比較清楚 |
| `--release` | 用最佳化模式編譯：執行比較快，但編譯要好幾分鐘（開了 LTO）。平常開發不需要 |

> 開發版（不加 `--release`）是 console 程式：從終端機執行時 log 會印在終端機上，直接點兩下 exe 則會多開一個黑色視窗。發行版是純視窗程式，不會有這個黑色視窗。

### 檢查能不能編譯：`cargo check`

```powershell
cargo check --workspace
```

只做型別檢查、借用檢查，**不產生執行檔**，所以比 `cargo build` 快很多。改完程式碼想知道「編不編得過」時用它。

| 參數 | 用途 |
|---|---|
| `--workspace` | 檢查所有 crate（core、sheets、app），不只目前資料夾的那個 |
| `--tests` | 連測試程式碼一起檢查（預設不檢查 `#[cfg(test)]` 的部分） |
| `--all-targets` | 程式本體、測試、範例全部一起檢查 |

### 建置發行版：`cargo build`

```powershell
cargo build --release -p amo
```

產生 `target\release\amo.exe`。正式發行由 GitHub Actions 處理（見下方「發行新版」），本機很少需要。

### 排版：`cargo fmt`

```powershell
cargo fmt --all
```

自動把所有程式碼排成 Rust 標準格式（縮排、換行、空白）。等同 PHP 的 php-cs-fixer、JS 的 Prettier。

| 參數 | 用途 |
|---|---|
| `--all` | 排版 workspace 裡所有 crate |
| `-- --check` | **不修改檔案**，只檢查格式對不對；不對就回傳失敗。CI 用這個 |

### 程式碼品質檢查：`cargo clippy`

```powershell
cargo clippy --workspace --all-targets -- -D warnings
```

Rust 官方的 linter，會抓出「能編譯，但寫法不好」的地方（例如多餘的 `.clone()`、可以更簡單的寫法），並附上建議。等同 PHPStan、ESLint。

| 參數 | 用途 |
|---|---|
| `--workspace` | 檢查所有 crate |
| `--all-targets` | 連測試程式碼也檢查 |
| `-- -D warnings` | 把所有警告（warning）**當成錯誤**（deny）：有任何警告就失敗。這個專案的規定是 0 警告 |

> 這個專案額外開了 `unwrap_used` 檢查（見根目錄 `Cargo.toml` 的 `[workspace.lints.clippy]`）。

### 測試：`cargo test`

```powershell
cargo test --workspace
```

編譯並執行所有測試。測試分兩種：

- **單元測試**：寫在每個原始碼檔案最下面的 `#[cfg(test)] mod tests`，可以測私有函式
- **整合測試**：放在 crate 的 `tests/` 資料夾（例如 `crates/core/tests/`），只能用公開（`pub`）的 API，從外部把多個模組串起來測

| 參數 | 用途 |
|---|---|
| `--workspace` | 跑所有 crate 的測試 |
| `-p amo-core` | 只跑某一個 crate 的測試 |
| `cargo test 名稱` | 只跑**名稱包含這段文字**的測試，例如 `cargo test -p amo layout` |
| `--test spending_to_rebalance` | 只跑某一個整合測試檔（`tests/spending_to_rebalance.rs`） |
| `--lib` | 只跑單元測試（`src/` 裡的 `#[cfg(test)]`），不跑 `tests/` 的整合測試 |
| `-q` | 安靜模式：不列出每個測試，只印結果 |
| `--locked` | `Cargo.lock` 需要更新時直接失敗，確保用的是鎖定的依賴版本。CI 用這個 |
| `-- --list` | 只列出有哪些測試，不執行 |
| `-- --show-output` | 通過的測試裡 `println!` 的內容也印出來（預設只有失敗的才會印） |
| `-- --ignored` | 只跑標了 `#[ignore]` 的測試（例如下面的畫面截圖） |
| `-- --nocapture` | 測試執行時就即時印出輸出，不等到結束 |

測試失敗時，最後一行會告訴你怎麼只重跑那一支，例如：

```
error: test failed, to rerun pass `-p amo-core --test spending_to_rebalance`
```

### 畫面預覽截圖

```powershell
cargo test -p amo --test preview -- --ignored
```

用**假資料**把每一頁畫成 PNG，存在 `target\preview\`（不進 git）。不需要設定檔或網路，適合改 UI 時快速看結果。

- 會畫：總覽／投資／收支 × 亮色、暗色、整頁、中等寬度（1000）、窄視窗（600），以及大螢幕和設定頁
- 需要顯示卡（GPU），所以標了 `#[ignore]`，平常的 `cargo test` 和 CI 不會跑

---

### 額外工具（需要另外安裝）

以下兩個是社群主流的測試工具，只裝在自己的電腦上，不影響專案：

```powershell
cargo install cargo-nextest --locked
```

```powershell
rustup component add llvm-tools-preview
```

```powershell
cargo install cargo-llvm-cov --locked
```

#### 比較清楚的測試報表：`cargo nextest`

```powershell
cargo nextest run --workspace
```

另一種測試執行器：每個測試一行、附上耗時，最後有總結，失敗訊息也比較好讀。

| 參數 | 用途 |
|---|---|
| `--workspace` | 跑所有 crate |
| `-p amo-core` | 只跑某個 crate |
| `名稱` | 只跑名稱包含這段文字的測試 |
| `--no-capture` | 即時印出測試的輸出 |

> nextest 不跑文件測試（`///` 註解裡的範例）；需要的話另外跑 `cargo test --doc`。

#### 覆蓋率：`cargo llvm-cov`

```powershell
cargo llvm-cov --workspace --html --open
```

跑完所有測試，產生覆蓋率報表並用瀏覽器打開：每個檔案有幾 % 的程式碼被測試執行到，點進檔案可以看到哪幾行沒被執行（紅色）。

| 參數 | 用途 |
|---|---|
| `--workspace` | 統計所有 crate |
| `--html` | 產生 HTML 報表，存在 `target\llvm-cov\html\` |
| `--open` | 產生完直接用瀏覽器打開 |
| `--ignore-filename-regex "fixtures\|preview"` | 不統計檔名符合的檔案（例如測試用的假資料、截圖工具） |
| `report --summary-only` | 不重跑測試，只在終端機印出上次結果的總表：`cargo llvm-cov report --summary-only` |

> 覆蓋率只代表「這行有被執行過」，不代表有檢查結果對不對。core 是計算核心，覆蓋率最該高；畫面程式碼靠截圖與實際操作驗證。

---

### 其他偶爾會用到的

| 指令 | 用途 |
|---|---|
| `cargo doc --open -p amo-core` | 產生 API 文件（從 `///` 註解）並在瀏覽器打開；`--no-deps` 只產生自己的 crate |
| `cargo tree -p amo` | 列出依賴樹：用了哪些 crate、各是什麼版本、誰引入的 |
| `cargo update` | 在 `Cargo.toml` 允許的範圍內升級依賴，並更新 `Cargo.lock`（之後要重跑測試） |
| `cargo clean` | 刪除整個 `target\` 資料夾（編譯產物、預覽、覆蓋率報表）。下次編譯會從頭來，比較久 |

### app 圖標

圖標由腳本產生，原稿就是程式碼（需要 Python 與 Pillow：`pip install pillow`）：

```powershell
python assets/icon/make_icon.py
```

會重新產生 `assets/icon/` 裡的 `amo.ico` 與各尺寸 PNG。改顏色或線條就改腳本再跑一次。這些檔案用在三個地方：

| 檔案 | 用在 | 怎麼接上的 |
|---|---|---|
| `amo.ico` | Windows 檔案總管裡 `amo.exe` 的圖標 | `crates/app/build.rs` 在編譯時嵌進 exe（`winresource`，需要 Visual Studio Build Tools 附的 `rc.exe`） |
| `amo-256.png` | 視窗左上角、工作列 | `ui::window_icon()` 用 `include_bytes!` 嵌進執行檔，啟動時設定 |
| `amo-32.png` … `amo-512@2x.png` | macOS 的 `Amo.app` | `crates/app/Cargo.toml` 的 `[package.metadata.bundle] icon`，由 cargo-bundle 轉成 `.icns` |

> `build.rs` 是**建置腳本**：cargo 編譯 app 之前先執行它，它本身不會進到執行檔裡。

---

## 提交前的檢查

每次 commit 前（也是 CI 會檢查的項目）：

```powershell
cargo fmt --all -- --check
```

```powershell
cargo clippy --workspace --all-targets -- -D warnings
```

```powershell
cargo test --workspace
```

GitHub Actions（`.github/workflows/ci.yml`）每次 push 會在 Windows 和 macOS 上各跑一次這三項。

## 發行新版

1. 修改根目錄 `Cargo.toml` 的 `[workspace.package] version`，例如 `0.2.0`（設定頁「關於」顯示的版本號、exe 的檔案版本都會跟著變）
2. commit
3. 打 tag 並推上去：

```powershell
git tag v0.2.0
```

```powershell
git push origin v0.2.0
```

推上 `v*` tag 後，`.github/workflows/release.yml` 會自動檢查 tag 和版本號一致、建置 Windows 與 macOS 版本，並建立 GitHub Release。細節見 [PLAN.md](PLAN.md) §8。
