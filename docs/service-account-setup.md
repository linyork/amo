# Google service account 設定步驟

app 用 **service account**（服務帳戶，一種給程式用的 Google 帳號）以**唯讀**方式讀「資產管理」試算表。
整個設定只要做一次；換電腦（例如 Mac）時，只需要重做第 5、6 步。

> 🔒 **資安原則**：金鑰 JSON 和 Sheet ID 只放在你的電腦上。
> 不要貼到聊天視窗、不要放進 repo、不要截圖分享。

---

## 1. 建立 GCP 專案

1. 打開 <https://console.cloud.google.com/>，用擁有「資產管理」試算表的 Google 帳號登入。
2. 點頂端的專案選單 →「新增專案」→ 名稱填 `amo` →「建立」。
3. 確認頂端的專案選單已經切到 `amo`。

> 免費就夠用：只讀試算表不會產生費用，也不需要綁信用卡。

## 2. 啟用 Google Sheets API

1. 左側選單 →「API 和服務」→「程式庫」。
2. 搜尋 `Google Sheets API` → 點進去 →「啟用」。

## 3. 建立 service account

1. 左側選單 →「IAM 與管理」→「服務帳戶」→「建立服務帳戶」。
2. 名稱填 `amo-reader`（ID 會自動產生）→「建立並繼續」。
3. 「授予這個服務帳戶專案存取權」：**什麼都不用選**，直接「繼續」→「完成」。
   它不需要任何 GCP 權限；能讀哪份試算表，是由第 5 步的「共用」決定的。

## 4. 下載金鑰 JSON

1. 在服務帳戶清單點 `amo-reader` →「金鑰」分頁 →「新增金鑰」→「建立新的金鑰」→ 選 **JSON** →「建立」。
2. 瀏覽器會下載一個 `.json` 檔。**這個檔案就是密碼**，只會下載這一次。

> 如果出現「金鑰建立已被機構政策停用」：代表這個 Google 帳號屬於某個組織（公司或學校），
> 管理員擋掉了金鑰。請改用個人 Gmail 帳號建立專案，或先停下來跟我討論其他做法。

把下載的檔案搬到設定資料夾（repo 外面）並改名：

```powershell
New-Item -ItemType Directory -Force "$env:APPDATA\amo\config"
```

```powershell
Move-Item "$env:USERPROFILE\Downloads\<下載的檔名>.json" "$env:APPDATA\amo\config\service-account.json"
```

確認 Downloads 裡已經沒有這個檔案了（不要留副本）。

## 5. 把試算表分享給 service account

1. 回到 GCP 的服務帳戶清單，複製 `amo-reader` 的**電子郵件**，長得像
   `amo-reader@<專案ID>.iam.gserviceaccount.com`。
2. 打開「資產管理」試算表 → 右上角「共用」。
3. 貼上那個 email → 權限選 **檢視者** → 取消勾選「通知使用者」→「共用」。
4. 順便檢查同一個視窗下方的「一般存取權」：應該是 **限制**，不是「知道連結的任何人」。

## 6. 建立 `config.toml`

在設定資料夾建立 `config.toml`：

```powershell
notepad "$env:APPDATA\amo\config\config.toml"
```

內容（兩個值換成你自己的；Sheet ID 是試算表網址裡 `/d/` 和 `/edit` 之間那一段）：

```toml
spreadsheet_id = "貼上你的 Sheet ID"
service_account_key = 'C:\Users\User\AppData\Roaming\amo\config\service-account.json'
```

- 路徑用**單引號**：TOML 的單引號字串不處理跳脫字元，Windows 的 `\` 才不會出問題。
- 存檔編碼選 UTF-8。

最後設定資料夾裡應該有兩個檔案：

```
%APPDATA%\amo\config\
├─ config.toml
└─ service-account.json
```

## 7. 完成後

跟我說「設定好了」就好，**不用貼任何內容**。

P2b 寫完後會有一個測試指令，它只會印出筆數和日期範圍，例如
「持倉 7 檔、快照 2023-12-27～2026-12-07」，不會印出 ID、金鑰或金額。

---

## 萬一金鑰外洩

1. GCP →「服務帳戶」→ `amo-reader` →「金鑰」→ 刪除那把金鑰（立即失效）。
2. 重做第 4 步產生新金鑰。
3. 這個帳戶只有試算表的「檢視者」權限，外洩的最壞情況是資料被讀取，不會被修改。
