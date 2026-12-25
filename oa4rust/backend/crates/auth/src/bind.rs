// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

use axum::response::{IntoResponse, Response};
use axum::{
    Json, Router,
    extract::{Extension, Path},
    http::HeaderMap,
    routing::get,
};
use chrono::{DateTime, Duration, Utc};
use serde_json::{Value, json};
use shared::error::AppError;
use shared::middleware::extract_token_from_headers;
use shared::response::ActionResult;
use shared::session::SessionManager;
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};
use uuid::Uuid;

// ──────────────────────────────────────────────────────────────────────────────
// bind — 扫码登录（绑定）
//
// 流程：GET /authentication/bind 生成二维码内容（meta）→ 已登录用户
// 扫码确认（POST /authentication/bind/meta/{meta}，需携带会话令牌）→
// 客户端轮询 GET /authentication/bind/meta/{meta}，确认后通过 HttpOnly Cookie 建立会话。
//
// 安全：仅在已确认扫码授权后签发会话（meta 一次性，5 分钟过期）。
// 此路径豁免认证中间件（见 shared AUTH_EXEMPT_PATHS），确认端点
// 自行校验请求中的会话令牌。
// ──────────────────────────────────────────────────────────────────────────────

const TTL_MINUTES: i64 = 5;

#[derive(Debug, Clone)]
struct BindEntry {
    confirmed: bool,
    person_unique: Option<String>,
    expires_at: DateTime<Utc>,
}

/// 扫码绑定存储（可独立构造用于测试；运行时使用全局单例）
pub struct BindStore {
    entries: Mutex<HashMap<String, BindEntry>>,
}

impl Default for BindStore {
    fn default() -> Self {
        Self::new()
    }
}

impl BindStore {
    pub fn new() -> Self {
        Self {
            entries: Mutex::new(HashMap::new()),
        }
    }

    fn cleanup(&self) {
        let now = Utc::now();
        if let Ok(mut map) = self.entries.lock() {
            map.retain(|_, e| e.expires_at > now);
        }
    }

    /// 生成一次性 meta
    pub fn create(&self) -> String {
        self.cleanup();
        let meta = Uuid::new_v4().to_string();
        if let Ok(mut map) = self.entries.lock() {
            map.insert(
                meta.clone(),
                BindEntry {
                    confirmed: false,
                    person_unique: None,
                    expires_at: Utc::now() + Duration::minutes(TTL_MINUTES),
                },
            );
        }
        meta
    }

    /// 已登录用户确认扫码绑定；meta 不存在或已确认/过期返回 false
    pub fn confirm(&self, meta: &str, person_unique: &str) -> bool {
        self.cleanup();
        let Ok(mut map) = self.entries.lock() else {
            return false;
        };
        match map.get_mut(meta) {
            Some(e) if !e.confirmed && e.expires_at > Utc::now() => {
                e.confirmed = true;
                e.person_unique = Some(person_unique.to_string());
                true
            }
            _ => false,
        }
    }

    /// 轮询：确认且未过期时返回绑定用户，并删除（一次性）
    pub fn poll(&self, meta: &str) -> Option<String> {
        self.cleanup();
        let Ok(mut map) = self.entries.lock() else {
            return None;
        };
        match map.get(meta) {
            Some(e) if e.confirmed => {
                let person = e.person_unique.clone();
                map.remove(meta);
                person
            }
            _ => None,
        }
    }
}

fn bind_store() -> &'static BindStore {
    static STORE: OnceLock<BindStore> = OnceLock::new();
    STORE.get_or_init(BindStore::new)
}

/// t188 B2：bind 会话签发前把身份规范化为 `auth_person.unique_id`，并拒绝
/// 禁用/软删者。
/// - 未配置连接池（纯内存/单测）：保留原串，与 `person_is_disabled` 的
///   「未配置不是数据库错误」语义一致；
/// - 已配置池但取连接/查询失败、无此人、歧义（id 与 unique_id 指向不同人）、
///   禁用或已删除：返回 None（fail-closed）。
async fn canonical_bind_identity(session_manager: &SessionManager, raw: &str) -> Option<String> {
    let Some(pool) = &session_manager.pool else {
        return Some(raw.to_string());
    };
    let client = pool.get().await.ok()?;
    let sql = format!(
        "SELECT unique_id FROM auth_person WHERE id = {} \
         AND locked IS NOT TRUE AND deleted_at IS NULL",
        shared::identity::resolve_expr("$1")
    );
    let row = client.query_opt(&sql, &[&raw]).await.ok()??;
    row.try_get::<_, String>("unique_id").ok()
}

/// GET /authentication/bind —— 生成扫码登录二维码内容
pub async fn bind() -> Result<Json<ActionResult<Value>>, AppError> {
    let meta = bind_store().create();
    Ok(Json(ActionResult::success(json!({
        "meta": meta,
        "status": "pending",
        "image": format!("https://api.qrserver.com/v1/create-qr-code/?size=200x200&data={}", meta),
        "id": meta,
    }))))
}

/// POST /authentication/bind/meta/{meta} —— 已登录用户确认扫码绑定
pub async fn bind_confirm(
    session_manager: Extension<SessionManager>,
    headers: HeaderMap,
    Path(meta): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let token = extract_token_from_headers(&headers).ok_or(AppError::Unauthorized)?;
    let session = session_manager
        .validate_session(&token)
        .await
        .ok_or(AppError::Unauthorized)?;

    if bind_store().confirm(&meta, &session.person_unique) {
        Ok(Json(ActionResult::success(json!({ "confirmed": true }))))
    } else {
        Ok(Json(ActionResult::error("meta invalid or expired")))
    }
}

/// GET /authentication/bind/meta/{meta} —— 轮询绑定结果
pub async fn bind_poll(
    session_manager: Extension<SessionManager>,
    Path(meta): Path<String>,
) -> Result<Response, AppError> {
    match bind_store().poll(&meta) {
        Some(person_unique) => {
            // t188 B2：只以解析后的 unique_id 建会话，禁用/删除/歧义者拒绝。
            let Some(person_unique) =
                canonical_bind_identity(&session_manager, &person_unique).await
            else {
                return Err(AppError::Unauthorized);
            };
            let token = Uuid::new_v4().to_string();
            session_manager
                .create_session(person_unique.clone(), token.clone())
                .await?;
            Ok(crate::session_response(
                json!({
                    "status": "confirmed",
                    "name": person_unique,
                }),
                &token,
                &session_manager,
            ))
        }
        None => Ok(Json(ActionResult::success(json!({ "status": "pending" }))).into_response()),
    }
}

pub fn bind_router() -> Router {
    Router::new()
        .route("/authentication/bind", get(bind))
        .route(
            "/authentication/bind/meta/{meta}",
            get(bind_poll).post(bind_confirm),
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_bind_confirm_then_poll() {
        let store = BindStore::new();
        let meta = store.create();
        assert_eq!(store.poll(&meta), None);
        assert!(store.confirm(&meta, "person-1"));
        assert_eq!(store.poll(&meta), Some("person-1".to_string()));
        assert_eq!(store.poll(&meta), None);
    }

    #[test]
    fn test_bind_confirm_unknown_meta() {
        let store = BindStore::new();
        assert!(!store.confirm("nope", "person-1"));
    }

    #[test]
    fn test_bind_poll_without_confirm() {
        let store = BindStore::new();
        let meta = store.create();
        assert_eq!(store.poll(&meta), None);
        assert_eq!(store.poll(&meta), None);
    }

    #[tokio::test]
    async fn canonical_bind_identity_without_pool_keeps_raw() {
        // 纯内存模式（无池）：不做解析，保留原串；生产环境由池分支解析。
        let manager = SessionManager::new();
        assert_eq!(
            canonical_bind_identity(&manager, "person-1").await,
            Some("person-1".to_string())
        );
    }
}
