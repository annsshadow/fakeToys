// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

use axum::{
    Json,
    extract::{Extension, Path},
};
use deadpool_postgres::Pool;
use serde::Deserialize;
use serde_json::{Value, json};
use shared::error::AppError;
use shared::response::ActionResult;
use std::collections::HashMap;
use std::fmt;
use std::sync::Arc;
use tokio::sync::RwLock;
use uuid::Uuid;

use auth::password::hash_password;

/// 安全审计（round4-b76）：`/reset/mockputtopost` 别名路由收"会话存在档"门禁。
/// 无会话（Option<Extension<Session>> = None）→ 401。
///
/// 背景：`reset_password` handler 被两条路由共用——PUT `/reset`（在
/// `AUTH_EXEMPT_PATHS`，自服务重置流程须认证前置可用，匿名流走这条，**不能动**）
/// 与 POST `/reset/mockputtopost`（mock-PUT-to-POST 别名，不在豁免
/// 表内 ⇒ 中间件本就要求会话可达）。若在共享 handler 内加门会打断可用的匿名
/// 重置流，故仅在别名路由上加 wrapper 收门（纵深防御），PUT 规范路径不受影响。
pub(crate) fn require_session(
    session: Option<Extension<shared::session::Session>>,
) -> Result<shared::session::Session, AppError> {
    session.map(|Extension(s)| s).ok_or(AppError::Unauthorized)
}

// --- 重置验证码存储 ---

/// 验证码有效期（5 分钟）
pub const CODE_TTL_MINUTES: i64 = 5;
/// 验证码尝试上限
pub const MAX_ATTEMPTS: u32 = 5;
/// 验证码位数
const CODE_LENGTH: u32 = 6;

#[derive(Debug, Clone)]
pub struct ResetCodeEntry {
    pub code: String,
    pub expires_at: chrono::DateTime<chrono::Utc>,
    pub remaining_attempts: u32,
}

#[derive(Clone, Default)]
pub struct ResetCodeStore {
    inner: Arc<RwLock<HashMap<String, ResetCodeEntry>>>,
}

/// 验证码校验失败原因
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResetCodeError {
    NotFound,
    Expired,
    WrongCode,
    TooManyAttempts,
}

impl fmt::Display for ResetCodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ResetCodeError::NotFound => write!(f, "验证码不存在"),
            ResetCodeError::Expired => write!(f, "验证码已过期"),
            ResetCodeError::WrongCode => write!(f, "验证码不正确"),
            ResetCodeError::TooManyAttempts => write!(f, "验证码尝试次数过多"),
        }
    }
}

impl ResetCodeStore {
    pub fn new() -> Self {
        Self::default()
    }

    /// 生成并保存一条验证码（覆盖该凭据的旧码），返回 6 位数字验证码。
    ///
    /// key 使用人员的唯一标识（unique_id），5 分钟有效，尝试上限 5 次。
    pub async fn issue(&self, key: &str) -> String {
        let code = new_code();
        let entry = ResetCodeEntry {
            code: code.clone(),
            expires_at: chrono::Utc::now() + chrono::Duration::minutes(CODE_TTL_MINUTES),
            remaining_attempts: MAX_ATTEMPTS,
        };
        self.inner.write().await.insert(key.to_string(), entry);
        code
    }

    /// 校验并消费验证码：校验通过立即失效（一次性）；失败按错误类型计数。
    pub async fn verify_and_consume(&self, key: &str, code: &str) -> Result<(), ResetCodeError> {
        let now = chrono::Utc::now();
        let mut map = self.inner.write().await;

        let mut entry = map.remove(key).ok_or(ResetCodeError::NotFound)?;

        if entry.expires_at <= now {
            return Err(ResetCodeError::Expired);
        }

        if entry.remaining_attempts == 0 {
            return Err(ResetCodeError::TooManyAttempts);
        }

        if entry.code != code {
            entry.remaining_attempts -= 1;
            let remaining = entry.remaining_attempts;
            if remaining > 0 {
                map.insert(key.to_string(), entry);
            }
            return if remaining == 0 {
                Err(ResetCodeError::TooManyAttempts)
            } else {
                Err(ResetCodeError::WrongCode)
            };
        }

        // 校验通过：条目已在 remove 时出栈，立即失效
        Ok(())
    }

    /// 测试辅助：写入一条已过期条目
    #[cfg(test)]
    pub async fn insert_expired(&self, key: &str, code: &str) {
        let entry = ResetCodeEntry {
            code: code.to_string(),
            expires_at: chrono::Utc::now() - chrono::Duration::minutes(1),
            remaining_attempts: MAX_ATTEMPTS,
        };
        self.inner.write().await.insert(key.to_string(), entry);
    }
}

/// 2^32 中能被 1_000_000 整除的最大区间；拒绝尾部不完整区间可消除取模偏斜。
const CODE_WORD_LIMIT: u32 = 4_294_967_000;

/// 将单个 32 位随机字均匀映射到 6 位数字验证码；落在拒绝区返回 None。
fn code_from_u32(seed: u32) -> Option<String> {
    if seed >= CODE_WORD_LIMIT {
        return None;
    }
    Some(format!(
        "{:0width$}",
        seed % 1_000_000,
        width = CODE_LENGTH as usize
    ))
}

/// 依据 UUID v4 随机字节生成 6 位数字验证码（拒绝采样，避免取模分布偏斜）。
fn new_code() -> String {
    loop {
        let bytes = Uuid::new_v4().into_bytes();
        for chunk in bytes.chunks_exact(4) {
            let seed = u32::from_be_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
            if let Some(code) = code_from_u32(seed) {
                return code;
            }
        }
    }
}

// --- 请求 DTO ---

#[derive(Debug, Deserialize)]
pub struct ResetPasswordRequest {
    pub credential: String,
    pub code: String,
    pub password: String,
}

// --- 处理器（ResetAction 契约路径） ---

/// GET /reset/check/credential/{credential}
///
/// 校验凭据（unique_id）是否存在且可用。
#[allow(non_snake_case)]
pub async fn check_credential(
    pool: Extension<Pool>,
    Path(credential): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_one(
            "SELECT EXISTS(SELECT 1 FROM auth_person \
             WHERE unique_id = $1 AND locked = false AND deleted_at IS NULL)",
            &[&credential],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let registered: bool = row.get("exists");
    Ok(Json(ActionResult::success(json!({ "value": registered }))))
}

/// GET /reset/check/password/{password}
///
/// 校验新密码是否符合安全规则（原型规则：长度 6 至 64）。
///
/// 十类功能1 安全重设计：口令改由 POST body 传递（原 o2 GET /{password} 形态
/// 会把明文密码泄入访问日志/代理日志）。密码仅本地校验，不存储、不记日志。
#[allow(non_snake_case)]
pub async fn check_password(
    axum::Json(body): axum::Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let password = body
        .get("password")
        .and_then(|v| v.as_str())
        .unwrap_or_default()
        .to_string();
    let passed = is_password_acceptable(&password);
    Ok(Json(ActionResult::success(json!({ "value": passed }))))
}

/// 新密码规则：长度 6 至 64，且至少包含一个字母和一个数字
pub fn is_password_acceptable(password: &str) -> bool {
    let len = password.chars().count();
    if !(6..=64).contains(&len) {
        return false;
    }
    let has_letter = password.chars().any(|c| c.is_alphabetic());
    let has_digit = password.chars().any(|c| c.is_numeric());
    has_letter && has_digit
}

/// GET /reset/code/credential/{credential}
///
/// 校验凭据后生成一次性重置验证码（5 分钟有效、尝试上限 5 次）。
/// 原型阶段未接入短信/邮件渠道，验证码在响应中返回以便联调。
#[allow(non_snake_case)]
pub async fn send_code(
    pool: Extension<Pool>,
    store: Extension<ResetCodeStore>,
    Path(credential): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let exists = client
        .query_opt(
            "SELECT 1 FROM auth_person WHERE unique_id = $1 AND locked = false AND deleted_at IS NULL",
            &[&credential],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    if exists.is_none() {
        return Ok(Json(ActionResult::error("用户不存在或不可用")));
    }

    store.issue(&credential).await;
    Ok(Json(ActionResult::success(json!({
        "sent": true,
    }))))
}

/// PUT /reset —— 校验验证码并重置当前凭据密码
#[allow(non_snake_case)]
pub async fn reset_password(
    pool: Extension<Pool>,
    store: Extension<ResetCodeStore>,
    axum::extract::Json(req): axum::extract::Json<ResetPasswordRequest>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    apply_reset(pool, store, &req.credential, &req.code, &req.password).await
}

/// POST /reset/password/anonymous —— 匿名重置密码（校验验证码）
#[allow(non_snake_case)]
pub async fn reset_password_anonymous(
    pool: Extension<Pool>,
    store: Extension<ResetCodeStore>,
    axum::extract::Json(req): axum::extract::Json<ResetPasswordRequest>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    apply_reset(pool, store, &req.credential, &req.code, &req.password).await
}

/// POST /reset/mockputtopost —— PUT `/reset` 的 mock 别名（安全审计 round4-b76）
///
/// 该别名不在 `AUTH_EXEMPT_PATHS`（豁免表只列规范路径 `/reset`），中间件要求
/// 会话可达；本 wrapper 在 handler 体内补会话存在档（无会话 401），门置于真实
/// 处理 `reset_password`（→ `apply_reset` → UPDATE auth_person password_hash）
/// 之前。PUT `/reset` 匿名流不受影响（不经过本 wrapper）。
#[allow(non_snake_case)]
pub async fn reset_password_mockputtopost(
    pool: Extension<Pool>,
    store: Extension<ResetCodeStore>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Json(req): axum::extract::Json<ResetPasswordRequest>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    require_session(session)?;
    reset_password(pool, store, axum::extract::Json(req)).await
}

async fn apply_reset(
    pool: Extension<Pool>,
    store: Extension<ResetCodeStore>,
    credential: &str,
    code: &str,
    password: &str,
) -> Result<Json<ActionResult<Value>>, AppError> {
    if !is_password_acceptable(password) {
        return Ok(Json(ActionResult::error(
            "新密码不符合规则（长度需 6 至 64 位）",
        )));
    }

    if let Err(e) = store.verify_and_consume(credential, code).await {
        return Ok(Json(ActionResult::error(e.to_string())));
    }

    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT id FROM auth_person WHERE unique_id = $1 AND locked = false AND deleted_at IS NULL",
            &[&credential],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(r) => {
            let person_id: String = r.get("id");
            let new_hash = hash_password(password);
            client
                .execute(
                    "UPDATE auth_person SET password_hash = $1, updated_at = NOW() WHERE id = $2",
                    &[&new_hash, &person_id],
                )
                .await
                .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

            Ok(Json(ActionResult::success(json!({ "success": true }))))
        }
        None => Ok(Json(ActionResult::error("用户不存在或不可用"))),
    }
}

#[cfg(test)]
mod t548_reset_code_tests {
    use super::*;

    #[test]
    fn rejection_sampling_maps_u32_words_uniformly_to_six_digits() {
        // 2^32 - (2^32 % 1_000_000) = 4_294_967_000：拒绝尾部不完整区间，避免取模偏斜。
        const LIMIT: u32 = 4_294_967_000;
        assert_eq!(code_from_u32(0).as_deref(), Some("000000"));
        assert_eq!(code_from_u32(1).as_deref(), Some("000001"));
        assert_eq!(code_from_u32(LIMIT - 1).as_deref(), Some("966999"));
        assert_eq!(code_from_u32(LIMIT), None);
        assert_eq!(code_from_u32(u32::MAX), None);

        let mut buckets = [0usize; 10];
        let samples = 100_000u32;
        let step = LIMIT / samples;
        for i in 0..samples {
            let code = code_from_u32(i * step).expect("accepted word");
            assert_eq!(code.len(), CODE_LENGTH as usize);
            assert!(code.chars().all(|c| c.is_ascii_digit()));
            let bucket = (code.parse::<u32>().unwrap() / 100_000) as usize;
            buckets[bucket] += 1;
        }
        for count in buckets {
            assert!(
                (9_500..=10_500).contains(&count),
                "six-digit code distribution skewed: {:?}",
                buckets
            );
        }
    }

    #[test]
    fn new_code_returns_six_digits() {
        for _ in 0..64 {
            let code = new_code();
            assert_eq!(code.len(), CODE_LENGTH as usize);
            assert!(code.chars().all(|c| c.is_ascii_digit()));
        }
    }
}
