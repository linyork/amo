//! 呼叫 Sheets API：認證 → batchGet → 解析。
//!
//! 全部是 blocking 呼叫，會卡住目前的 thread 直到網路回應；
//! P3 會把它放到背景 thread，畫面才不會凍住。

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use reqwest::blocking::Client;
use serde::Deserialize;

use crate::auth::{self, AccessToken};
use crate::config::Config;
use crate::error::SheetsError;
use crate::parse::{RANGES, SheetData, parse_batch_get};

const SHEETS_API: &str = "https://sheets.googleapis.com/v4/spreadsheets";
const TIMEOUT: Duration = Duration::from_secs(30);

/// 從 Google 讀取最新資料。這是 sheets crate 給 app 用的主要入口。
pub fn fetch_portfolio(config: &Config) -> Result<SheetData, SheetsError> {
    let key = auth::load_key(&config.service_account_key)?;
    let http = Client::builder().timeout(TIMEOUT).build()?;
    let token = auth::fetch_access_token(&http, &key, unix_now())?;
    let body = batch_get(&http, &token, &config.spreadsheet_id)?;
    parse_batch_get(&body)
}

/// 目前的 Unix 秒數。系統時鐘早於 1970 年（幾乎不可能）就當 0，Google 會以 JWT 過期拒絕。
fn unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_secs())
}

/// `GET /v4/spreadsheets/{id}/values:batchGet?ranges=…&ranges=…&valueRenderOption=…`
fn batch_get(
    http: &Client,
    token: &AccessToken,
    spreadsheet_id: &str,
) -> Result<String, SheetsError> {
    let url = format!("{SHEETS_API}/{spreadsheet_id}/values:batchGet");
    let mut query: Vec<(&str, &str)> = RANGES.iter().map(|range| ("ranges", *range)).collect();
    query.push(("valueRenderOption", "UNFORMATTED_VALUE"));
    query.push(("dateTimeRenderOption", "FORMATTED_STRING"));

    let response = http
        .get(url)
        .bearer_auth(token.as_str())
        .query(&query)
        .send()?;
    let status = response.status();
    let body = response.text()?;
    if !status.is_success() {
        return Err(SheetsError::Api {
            status: status.as_u16(),
            message: api_error_message(&body),
        });
    }
    Ok(body)
}

#[derive(Deserialize)]
struct ApiErrorResponse {
    error: ApiError,
}

#[derive(Deserialize)]
struct ApiError {
    message: String,
}

/// Google API 的錯誤長這樣：`{"error":{"code":403,"message":"The caller does not have permission","status":"PERMISSION_DENIED"}}`
/// 常見的 403 多半是「試算表沒有分享給 service account」，順便提示。
fn api_error_message(body: &str) -> String {
    match serde_json::from_str::<ApiErrorResponse>(body) {
        Ok(ApiErrorResponse { error }) if error.message.contains("permission") => format!(
            "{}（試算表是否已用「檢視者」權限分享給 service account 的 email？）",
            error.message
        ),
        Ok(ApiErrorResponse { error }) => error.message,
        Err(_) => "無法解析的錯誤回應".to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn permission_error_gets_a_hint() {
        let message = api_error_message(
            r#"{"error":{"code":403,"message":"The caller does not have permission","status":"PERMISSION_DENIED"}}"#,
        );
        assert!(message.starts_with("The caller does not have permission"));
        assert!(message.contains("檢視者"));
    }

    #[test]
    fn other_api_errors_pass_through() {
        let message = api_error_message(
            r#"{"error":{"code":404,"message":"Requested entity was not found.","status":"NOT_FOUND"}}"#,
        );
        assert_eq!(message, "Requested entity was not found.");
    }

    #[test]
    fn non_json_error_body() {
        assert_eq!(api_error_message("<html>502</html>"), "無法解析的錯誤回應");
    }
}
