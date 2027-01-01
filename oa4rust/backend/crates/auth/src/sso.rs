// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

use axum::{
    Json,
    extract::{Extension, Path},
    response::{IntoResponse, Response},
};
use chrono::{Duration, Utc};
use deadpool_postgres::Pool;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use shared::error::AppError;
use shared::response::ActionResult;
use shared::session::SessionManager;

use crate::password::{legacy_compat_from_env, sso_decrypt_payload, sso_encrypt_payload};

// ──────────────────────────────────────────────────────────────────────────────
// sso — 单点登录（3DES EDE2 加密 token）
//
// SSO token 格式：base64url(3DES_EDE2_encrypt(credential#timestamp_millis))
// 有效期：5 分钟（防止重放攻击）
//
// 端点：
//   GET  /authentication/sso/client/{client}/token/{token}  — 解密 token 并登录
//   POST /authentication/sso                                 — 从请求体解密 token
//   POST /authentication/sso/encrypt                         — 加密辅助
// ──────────────────────────────────────────────────────────────────────────────

const SSO_TOKEN_TTL_MINUTES: i64 = 5;
const SSO_TOKEN_SKEW_MS: i64 = 60_000;

#[derive(Debug, Deserialize)]
pub struct SsoLoginRequest {
    pub client: String,
    pub token: String,
}

#[derive(Debug, Deserialize)]
pub struct SsoEncryptRequest {
    pub client: String,
    pub key: String,
    pub credential: String,
}

#[derive(Debug, Serialize)]
pub struct SsoLoginResponse {
    pub person: SsoPersonInfo,
}

#[derive(Debug, Serialize)]
pub struct SsoPersonInfo {
    pub unique: String,
    pub name: String,
}

/// POST /authentication/sso
pub async fn sso_post_login(
    pool: Extension<Pool>,
    session_manager: Extension<SessionManager>,
    Json(req): Json<SsoLoginRequest>,
) -> Result<Response, AppError> {
    if req.client.is_empty() || req.token.is_empty() {
        return Ok(Json(ActionResult::<SsoLoginResponse>::error(
            "client and token are required",
        ))
        .into_response());
    }
    let key = lookup_sso_key(&pool, &req.client).await?;
    let decrypted = decrypt_sso_token(&req.token, &key)?;
    let (credential, timestamp_str) = parse_sso_payload(&decrypted)?;
    validate_sso_timestamp(&timestamp_str)?;
    create_sso_session(&pool, &session_manager, &credential).await
}

/// GET /authentication/sso/client/{client}/token/{token}
///
/// SSO 浏览器重定向登录：从 URL path 参数提取 client 和 token，
/// 解密后与 POST 端点流程完全一致。
pub async fn sso_get_login(
    pool: Extension<Pool>,
    session_manager: Extension<SessionManager>,
    Path((client, token)): Path<(String, String)>,
) -> Result<Response, AppError> {
    if client.is_empty() || token.is_empty() {
        return Ok(Json(ActionResult::<SsoLoginResponse>::error(
            "client and token are required",
        ))
        .into_response());
    }
    let key = lookup_sso_key(&pool, &client).await?;
    let decrypted = decrypt_sso_token(&token, &key)?;
    let (credential, timestamp_str) = parse_sso_payload(&decrypted)?;
    validate_sso_timestamp(&timestamp_str)?;
    create_sso_session(&pool, &session_manager, &credential).await
}

/// POST /authentication/sso/encrypt
pub async fn sso_encrypt(
    pool: Extension<Pool>,
    Json(req): Json<SsoEncryptRequest>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    if req.client.is_empty() || req.key.is_empty() || req.credential.is_empty() {
        return Ok(Json(ActionResult::error(
            "client, key, and credential are required",
        )));
    }
    let registered_key = lookup_sso_key(&pool, &req.client).await?;
    if !sso_key_matches(&registered_key, &req.key) {
        return Err(AppError::BadRequest("client key mismatch".to_string()));
    }
    let now = Utc::now();
    let payload = format!("{}#{}", req.credential, now.timestamp_millis());
    // 新 token 一律走 AES-GCM-256（取代 3DES-ECB）；旧 3DES 仅在解密兼容开关开启时回退。
    let token = sso_encrypt_payload(&payload, &registered_key)
        .map_err(|_| AppError::BadRequest("encryption failed".to_string()))?;
    Ok(Json(ActionResult::success(serde_json::json!({
        "client": req.client,
        "token": token,
        "timestamp": now.timestamp_millis(),
    }))))
}

// ──────────────────────────────────────────────────────────────────────────────
// Internal helpers
// ──────────────────────────────────────────────────────────────────────────────

/// 从 sso_client 表查找 client_name 对应的密钥（格式无关：AES-GCM 派生或 3DES 均用同列）。
async fn lookup_sso_key(pool: &Pool, client: &str) -> Result<String, AppError> {
    let client_row = shared::db::acquire(pool).await?;
    let row = client_row
        .query_opt(
            "SELECT key FROM sso_client WHERE client_name = $1 AND deleted_at IS NULL",
            &[&client],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match row {
        Some(r) => Ok(r.get("key")),
        None => Err(AppError::BadRequest(format!("client not found: {client}"))),
    }
}

/// 常量时间比较注册密钥与调用方密钥，防计时侧信道。
fn sso_key_matches(registered: &str, provided: &str) -> bool {
    if registered.len() != provided.len() {
        return false;
    }
    let mut acc = 0u8;
    for (a, b) in registered.bytes().zip(provided.bytes()) {
        acc |= a ^ b;
    }
    acc == 0
}

fn decrypt_sso_token(token: &str, key: &str) -> Result<Vec<u8>, AppError> {
    sso_decrypt_payload(token, key, legacy_compat_from_env())
        .map_err(|_| AppError::BadRequest("decryption failed".to_string()))
}

fn parse_sso_payload(decrypted: &[u8]) -> Result<(String, String), AppError> {
    let payload = String::from_utf8(decrypted.to_vec())
        .map_err(|_| AppError::BadRequest("invalid token content".to_string()))?;
    let mut parts = payload.rsplitn(2, '#');
    let timestamp_str = parts
        .next()
        .ok_or_else(|| AppError::BadRequest("invalid token format".to_string()))?;
    let credential = parts
        .next()
        .ok_or_else(|| AppError::BadRequest("invalid token format".to_string()))?;
    Ok((credential.to_string(), timestamp_str.to_string()))
}

fn validate_sso_timestamp(timestamp_str: &str) -> Result<(), AppError> {
    let timestamp: i64 = timestamp_str
        .parse()
        .map_err(|_| AppError::BadRequest("invalid timestamp".to_string()))?;
    let now_ms = Utc::now().timestamp_millis();
    let ttl_ms = Duration::minutes(SSO_TOKEN_TTL_MINUTES).num_milliseconds();
    if now_ms - timestamp > ttl_ms {
        return Err(AppError::BadRequest("token expired".to_string()));
    }
    if timestamp > now_ms.saturating_add(SSO_TOKEN_SKEW_MS) {
        return Err(AppError::BadRequest(
            "token timestamp in the future".to_string(),
        ));
    }
    Ok(())
}

async fn create_sso_session(
    pool: &Pool,
    session_manager: &SessionManager,
    credential: &str,
) -> Result<Response, AppError> {
    let client = shared::db::acquire(pool).await?;
    let row = client
        .query_one(
            "SELECT unique_id, name FROM auth_person \
             WHERE unique_id = $1 AND locked = false AND deleted_at IS NULL",
            &[&credential],
        )
        .await
        .map_err(|_| AppError::Unauthorized)?;

    let person_unique: String = row.get("unique_id");
    let person_name: String = row.get("name");

    if person_unique.is_empty() {
        return Ok(Json(ActionResult::<SsoLoginResponse>::error("user not found")).into_response());
    }

    let token = uuid::Uuid::new_v4().to_string();
    let session = session_manager
        .create_session(person_unique.clone(), token)
        .await?;

    Ok(crate::session_response(
        SsoLoginResponse {
            person: SsoPersonInfo {
                unique: person_unique,
                name: person_name,
            },
        },
        &session.token,
        session_manager,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validate_sso_timestamp_recent_passes() {
        let now_ms = Utc::now().timestamp_millis();
        assert!(validate_sso_timestamp(&now_ms.to_string()).is_ok());
    }

    #[test]
    fn validate_sso_timestamp_expired_fails() {
        let expired_ms = Utc::now().timestamp_millis() - Duration::minutes(10).num_milliseconds();
        assert!(validate_sso_timestamp(&expired_ms.to_string()).is_err());
    }

    #[test]
    fn validate_sso_timestamp_invalid_format_fails() {
        assert!(validate_sso_timestamp("not-a-timestamp").is_err());
    }

    #[test]
    fn sso_key_matches_is_constant_time_and_exact() {
        assert!(sso_key_matches("registered-key", "registered-key"));
        assert!(!sso_key_matches("registered-key", "registered-keY"));
        assert!(!sso_key_matches("registered-key", "short"));
    }

    #[test]
    fn validate_sso_timestamp_future_fails() {
        let future_ms = Utc::now().timestamp_millis() + Duration::days(3650).num_milliseconds();
        assert!(
            validate_sso_timestamp(&future_ms.to_string()).is_err(),
            "未来时间戳必须拒绝，否则 SSO token 永不过期"
        );
    }
}
