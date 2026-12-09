//! Service account 認證：讀金鑰 → 簽 JWT → 換 access token。
//!
//! 流程（Google 官方文件「Using OAuth 2.0 for Server to Server Applications」）：
//! 1. 組一份 JWT claims：「我是 xxx@….iam.gserviceaccount.com，要 spreadsheets.readonly，一小時內有效」
//! 2. 用金鑰裡的 RSA 私鑰以 RS256 簽名
//! 3. POST 到 Google 的 token 端點，換回 access token（有效一小時）
//!
//! 🔒 私鑰和 token 都包在「`Debug` 會遮掉內容」的型別裡，`{:?}` 印不出來。

use std::fmt;
use std::fs;
use std::path::Path;

use jsonwebtoken::{Algorithm, EncodingKey, Header};
use reqwest::blocking::Client;
use serde::{Deserialize, Serialize};

use crate::error::SheetsError;

/// Google 的 token 端點。寫死而不是用金鑰檔裡的 `token_uri`：
/// 就算金鑰檔被竄改，簽好的 JWT 也只會送到 Google。
const TOKEN_URL: &str = "https://oauth2.googleapis.com/token";
/// 唯讀
const SCOPE: &str = "https://www.googleapis.com/auth/spreadsheets.readonly";
/// JWT 有效期（Google 上限就是一小時）
const LIFETIME_SECS: u64 = 3600;

/// 金鑰 JSON 裡我們需要的欄位（其餘欄位 serde 會略過）。
#[derive(Deserialize)]
pub struct ServiceAccountKey {
    #[serde(rename = "type")]
    kind: String,
    client_email: String,
    private_key: String,
}

impl fmt::Debug for ServiceAccountKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ServiceAccountKey")
            .field("client_email", &self.client_email)
            .field("private_key", &"[REDACTED]")
            .finish()
    }
}

/// 讀取並檢查金鑰檔。
pub fn load_key(path: &Path) -> Result<ServiceAccountKey, SheetsError> {
    let text = fs::read_to_string(path).map_err(|source| SheetsError::Io {
        path: path.to_path_buf(),
        source,
    })?;
    parse_key(&text)
}

/// 只檢查金鑰檔能不能用（讀得到、是 service account 金鑰），不回傳內容。給設定畫面存檔前用。
pub fn check_key_file(path: &Path) -> Result<(), SheetsError> {
    load_key(path).map(|_key| ())
}

fn parse_key(text: &str) -> Result<ServiceAccountKey, SheetsError> {
    // serde_json 的錯誤訊息可能引用到檔案內容（例如 `invalid type: string "-----BEGIN…"`），
    // 所以不直接轉傳它，只回報行號與欄號。
    let key: ServiceAccountKey = serde_json::from_str(text).map_err(|e| {
        SheetsError::InvalidKey(format!(
            "不是 service account 金鑰 JSON（第 {} 行第 {} 欄附近）",
            e.line(),
            e.column()
        ))
    })?;
    if key.kind != "service_account" {
        return Err(SheetsError::InvalidKey(format!(
            "type 應為 service_account，實際是 {}",
            key.kind
        )));
    }
    Ok(key)
}

/// JWT 的內容。`'a`：欄位借用 `ServiceAccountKey` 裡的字串，簽完就丟，不需要複製。
#[derive(Debug, PartialEq, Serialize)]
struct Claims<'a> {
    iss: &'a str,
    scope: &'a str,
    aud: &'a str,
    iat: u64,
    exp: u64,
}

fn claims(key: &ServiceAccountKey, now: u64) -> Claims<'_> {
    Claims {
        iss: &key.client_email,
        scope: SCOPE,
        aud: TOKEN_URL,
        iat: now,
        exp: now + LIFETIME_SECS,
    }
}

/// 簽好的 JWT（Google 文件稱為 assertion）。`now` 是 Unix 秒數，由呼叫端傳入方便測試。
fn sign_assertion(key: &ServiceAccountKey, now: u64) -> Result<String, SheetsError> {
    let encoding_key = EncodingKey::from_rsa_pem(key.private_key.as_bytes())?;
    let token = jsonwebtoken::encode(
        &Header::new(Algorithm::RS256),
        &claims(key, now),
        &encoding_key,
    )?;
    Ok(token)
}

/// Google 發的 access token。
pub struct AccessToken(String);

impl AccessToken {
    /// 放進 `Authorization: Bearer …` 標頭用。不實作 `Display`／`Debug`，避免不小心印進 log。
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for AccessToken {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("AccessToken([REDACTED])")
    }
}

#[derive(Deserialize)]
struct TokenResponse {
    access_token: String,
}

#[derive(Deserialize)]
struct TokenErrorResponse {
    error: String,
    error_description: Option<String>,
}

/// 簽 JWT 並向 Google 換 access token。
pub fn fetch_access_token(
    http: &Client,
    key: &ServiceAccountKey,
    now: u64,
) -> Result<AccessToken, SheetsError> {
    let assertion = sign_assertion(key, now)?;
    let response = http
        .post(TOKEN_URL)
        .form(&[
            ("grant_type", "urn:ietf:params:oauth:grant-type:jwt-bearer"),
            ("assertion", assertion.as_str()),
        ])
        .send()?;

    let status = response.status();
    let body = response.text()?;
    if !status.is_success() {
        return Err(SheetsError::Auth(token_error_message(&body)));
    }
    let token: TokenResponse = serde_json::from_str(&body)
        .map_err(|_| SheetsError::Auth("token 回應格式不對".to_owned()))?;
    Ok(AccessToken(token.access_token))
}

/// Google 的錯誤回應長這樣：`{"error":"invalid_grant","error_description":"Invalid JWT Signature."}`
fn token_error_message(body: &str) -> String {
    match serde_json::from_str::<TokenErrorResponse>(body) {
        Ok(TokenErrorResponse {
            error,
            error_description: Some(description),
        }) => format!("{error}：{description}"),
        Ok(TokenErrorResponse { error, .. }) => error,
        Err(_) => "無法解析的錯誤回應".to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 假金鑰：欄位齊全，但私鑰不是真的 PEM。
    const FAKE_KEY: &str = r#"{
        "type": "service_account",
        "project_id": "test-project",
        "client_email": "amo-reader@test-project.iam.gserviceaccount.com",
        "private_key": "fake-key-material",
        "token_uri": "https://example.com/should-not-be-used"
    }"#;

    #[test]
    fn parses_key_and_ignores_extra_fields() {
        let key = parse_key(FAKE_KEY).expect("應能解析");
        assert_eq!(
            key.client_email,
            "amo-reader@test-project.iam.gserviceaccount.com"
        );
    }

    #[test]
    fn debug_never_prints_private_key() {
        let key = parse_key(FAKE_KEY).expect("應能解析");
        let printed = format!("{key:?}");
        assert!(printed.contains("[REDACTED]"));
        assert!(!printed.contains("fake-key-material"), "{printed}");

        let token = AccessToken("ya29.secret-token".to_owned());
        assert!(!format!("{token:?}").contains("secret"));
    }

    #[test]
    fn wrong_key_type_is_rejected() {
        let err = parse_key(r#"{"type":"authorized_user","client_email":"a","private_key":"b"}"#)
            .expect_err("不是 service account");
        assert!(err.to_string().contains("authorized_user"));
    }

    #[test]
    fn invalid_json_error_does_not_echo_content() {
        // 型別不對時 serde_json 原本的訊息會引用值；我們的訊息只有行列號
        let err =
            parse_key(r#"{"type":"service_account","client_email":1,"private_key":"SECRET-PART"}"#)
                .expect_err("client_email 不是字串");
        let message = err.to_string();
        assert!(message.contains("第 1 行"), "{message}");
        assert!(!message.contains("SECRET"), "{message}");
    }

    #[test]
    fn claims_follow_google_spec() {
        let key = parse_key(FAKE_KEY).expect("應能解析");
        assert_eq!(
            claims(&key, 1_800_000_000),
            Claims {
                iss: "amo-reader@test-project.iam.gserviceaccount.com",
                scope: "https://www.googleapis.com/auth/spreadsheets.readonly",
                // 用寫死的 Google 端點，不是金鑰檔裡的 token_uri
                aud: "https://oauth2.googleapis.com/token",
                iat: 1_800_000_000,
                exp: 1_800_003_600,
            }
        );
    }

    #[test]
    fn signing_with_non_pem_key_fails() {
        let key = parse_key(FAKE_KEY).expect("應能解析");
        let err = sign_assertion(&key, 0).expect_err("不是 PEM");
        assert!(matches!(err, SheetsError::Jwt(_)));
    }

    #[test]
    fn token_error_messages() {
        assert_eq!(
            token_error_message(
                r#"{"error":"invalid_grant","error_description":"Invalid JWT Signature."}"#
            ),
            "invalid_grant：Invalid JWT Signature."
        );
        assert_eq!(
            token_error_message(r#"{"error":"invalid_client"}"#),
            "invalid_client"
        );
        assert_eq!(token_error_message("<html>"), "無法解析的錯誤回應");
    }
}
