# amo — 資產管理總覽

用 Rust（eframe／egui）寫的桌面程式，**唯讀**讀取 Google 試算表「資產管理」，顯示總覽、投資、收支三個頁面。支援 Windows、macOS。

- 規格與分階段計畫：[PLAN.md](PLAN.md)
- 第一次設定 Google 連線：[docs/service-account-setup.md](docs/service-account-setup.md)

> 🔒 Sheet ID、service account 金鑰只放在本機的設定檔（`config.toml`），不進 git、不寫在程式碼裡。

## 專案結構

```
crates/
├─ core/     amo-core    純計算：資料模型＋所有計算規則，沒有任何 I/O    ≈ Laravel 的 Model＋Service
├─ sheets/   amo-sheets  讀 Google Sheets API，解析成 core 的資料        ≈ Repository／API client
└─ app/      amo         桌面程式：狀態管理與畫面                       ≈ Controller＋View
```

app 裡面再分成：

```
crates/app/
├─ src/
│  ├─ main.rs    執行檔入口，只呼叫 amo::run()
│  ├─ lib.rs     模組宣告、公開 API
│  ├─ app.rs     AmoApp：狀態與狀態轉換（app/shell.rs：側欄、內容區、警示）
│  ├─ tab.rs     三個分頁
│  ├─ data/      背景抓取、本機快取、資料進來時先算好的衍生值
│  ├─ ui/        外觀、RWD 版面、數字格式、共用元件
│  └─ pages/     各頁畫面（大的頁面再分子模組，例如 invest/holdings.rs）
└─ tests/        預覽截圖（整合測試，只用公開 API）
```

每個檔案開頭的 `//!` 說明它負責什麼。`cargo doc --open --no-deps --document-private-items -p amo` 可以把這些註解看成一份網頁文件（app 的模組都是私有的，所以要加 `--document-private-items`）。

依賴方向：`app → sheets → core`。`-p` 參數後面接的是 **crate 名稱**（`amo`、`amo-core`、`amo-sheets`），不是資料夾名稱。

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

1. 修改根目錄 `Cargo.toml` 的 `[workspace.package] version`，例如 `0.2.0`
2. commit
3. 打 tag 並推上去：

```powershell
git tag v0.2.0
```

```powershell
git push origin v0.2.0
```

推上 `v*` tag 後，`.github/workflows/release.yml` 會自動檢查 tag 和版本號一致、建置 Windows 與 macOS 版本，並建立 GitHub Release。細節見 [PLAN.md](PLAN.md) §8。
