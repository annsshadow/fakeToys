// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

use axum::{
    Json,
    extract::{Extension, Path},
};
use deadpool_postgres::Pool;
use serde::Deserialize;
use serde_json::Value;
use shared::error::AppError;
use shared::response::ActionResult;

use crate::reset::{ResetCodeStore, is_password_acceptable};

/// 注册开关解析（t178）：只有显式 1/true/yes/on 才开放，未设置默认关闭。
/// GET /person/regist/mode 与 POST /person/regist 共用同一口径。
pub fn parse_registration_switch(value: Option<&str>) -> bool {
    value
        .map(|v| matches!(v.to_ascii_lowercase().as_str(), "1" | "true" | "yes" | "on"))
        .unwrap_or(false)
}

/// 当前注册开关（读 PERSON_REGISTER 环境变量）。
pub fn registration_enabled() -> bool {
    parse_registration_switch(std::env::var("PERSON_REGISTER").ok().as_deref())
}

// ──────────────────────────────────────────────────────────────────────────────
// regist — 用户注册
//
// 端点：
//   POST /person/regist              — 注册新用户
//   GET  /person/regist/check/name/{name}       — 检查用户名唯一性
//   GET  /person/regist/check/mobile/{mobile}   — 检查手机号唯一性
//   GET  /person/regist/check/email/{email}     — 检查邮箱唯一性
//   POST /person/regist/code            — 发送注册验证码
//
// 权限：Public（无需认证）
// ──────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Deserialize)]
pub struct RegisterRequest {
    pub credential: String,
    pub password: String,
    pub name: String,
    pub mobile: Option<String>,
    pub email: Option<String>,
    pub code: String,
}

/// POST /person/regist — 注册新用户
pub async fn register(
    pool: Extension<Pool>,
    reset_store: Extension<ResetCodeStore>,
    Json(req): Json<RegisterRequest>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    register_with_switch(pool, reset_store, req, registration_enabled()).await
}

/// 注册主体（t178）：开关显式传入，测试不必改进程环境变量。
pub(crate) async fn register_with_switch(
    pool: Extension<Pool>,
    reset_store: Extension<ResetCodeStore>,
    req: RegisterRequest,
    registration_open: bool,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // t178：注册开关此前只影响 GET /person/regist/mode，POST 未校验。
    if !registration_open {
        return Ok(Json(ActionResult::error("registration is disabled")));
    }
    // 参数校验
    if req.credential.is_empty() || req.password.is_empty() || req.name.is_empty() {
        return Ok(Json(ActionResult::error(
            "credential, password, and name are required",
        )));
    }

    // 密码强度校验（复用 reset.rs 中的规则：6-64 位，含字母和数字）
    if !is_password_acceptable(&req.password) {
        return Ok(Json(ActionResult::error(
            "password must be 6-64 characters and contain at least one letter and one digit",
        )));
    }

    // 验证码校验
    if let Err(e) = reset_store
        .verify_and_consume(&req.credential, &req.code)
        .await
    {
        return Ok(Json(ActionResult::error(e.to_string())));
    }

    let client = shared::db::acquire(&pool).await?;

    // 应用层预检查：用户名唯一性
    let name_exists = client
        .query_opt(
            "SELECT 1 FROM auth_person WHERE unique_id = $1 AND deleted_at IS NULL",
            &[&req.credential],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    if name_exists.is_some() {
        return Ok(Json(ActionResult::error("username already exists")));
    }

    // t178：unique_id 与 id 是两列独立唯一键。credential 若等于任何既有
    // auth_person.id（含软删行，身份解析不看 deleted_at），日后会话解析必然跨列
    // 歧义（unique_id 优先/歧义拒绝）。注册入口直接拒绝。
    let id_collision = client
        .query_opt(
            "SELECT 1 FROM auth_person WHERE id = $1",
            &[&req.credential],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    if id_collision.is_some() {
        return Ok(Json(ActionResult::error("username already exists")));
    }

    // 应用层预检查：手机号唯一性
    if let Some(ref mobile) = req.mobile {
        let mobile_exists = client
            .query_opt(
                "SELECT 1 FROM auth_person WHERE mobile = $1 AND deleted_at IS NULL",
                &[mobile],
            )
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
        if mobile_exists.is_some() {
            return Ok(Json(ActionResult::error("mobile already exists")));
        }
    }

    // 应用层预检查：邮箱唯一性
    if let Some(ref email) = req.email {
        let email_exists = client
            .query_opt(
                "SELECT 1 FROM auth_person WHERE email = $1 AND deleted_at IS NULL",
                &[email],
            )
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
        if email_exists.is_some() {
            return Ok(Json(ActionResult::error("email already exists")));
        }
    }

    // 创建用户
    let id = uuid::Uuid::new_v4().to_string();
    let password_hash = auth::password::hash_password(&req.password);

    client
        .execute(
            "INSERT INTO auth_person (id, unique_id, name, mobile, email, password_hash, locked, created_at) \
             VALUES ($1, $2, $3, $4, $5, $6, false, NOW())",
            &[&id, &req.credential, &req.name, &req.mobile, &req.email, &password_hash],
        )
        .await
        .map_err(|e| {
            let msg = e.to_string();
            if msg.contains("unique") || msg.contains("duplicate") {
                if msg.contains("unique_id") {
                    AppError::BadRequest("username already exists".to_string())
                } else if msg.contains("mobile") {
                    AppError::BadRequest("mobile already exists".to_string())
                } else if msg.contains("email") {
                    AppError::BadRequest("email already exists".to_string())
                } else {
                    AppError::BadRequest("registration failed: duplicate entry".to_string())
                }
            } else {
                AppError::Internal
            }
        })?;

    Ok(Json(ActionResult::success(serde_json::json!({
        "id": id,
        "unique": req.credential,
        "name": req.name,
        "mobile": req.mobile,
        "email": req.email,
    }))))
}

/// GET /person/regist/check/name/{name}
pub async fn check_name(
    pool: Extension<Pool>,
    Path(name): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let unique_exists = client
        .query_opt(
            "SELECT id FROM auth_person WHERE unique_id = $1 AND deleted_at IS NULL",
            &[&name],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    // t178：id 碰撞同样不可用（register 会拒绝）。
    let id_exists = client
        .query_opt("SELECT id FROM auth_person WHERE id = $1", &[&name])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(Json(ActionResult::success(serde_json::json!({
        "available": unique_exists.is_none() && id_exists.is_none(),
    }))))
}

/// GET /person/regist/check/mobile/{mobile}
pub async fn check_mobile(
    pool: Extension<Pool>,
    Path(mobile): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let exists = client
        .query_opt(
            "SELECT id FROM auth_person WHERE mobile = $1 AND deleted_at IS NULL",
            &[&mobile],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(Json(ActionResult::success(serde_json::json!({
        "available": exists.is_none(),
    }))))
}

/// GET /person/regist/check/email/{email}
pub async fn check_email(
    pool: Extension<Pool>,
    Path(email): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let exists = client
        .query_opt(
            "SELECT id FROM auth_person WHERE email = $1 AND deleted_at IS NULL",
            &[&email],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(Json(ActionResult::success(serde_json::json!({
        "available": exists.is_none(),
    }))))
}

/// 短信网关的运维日志行：只含后端名与账号标识，**绝不含验证码**（一次性凭据）。
fn sms_gateway_log(gateway: &str, credential: &str) -> String {
    format!("[SMS:{gateway}] code issued credential={credential}")
}

/// POST /person/regist/code — 发送注册验证码
pub async fn send_regist_code(
    reset_store: Extension<ResetCodeStore>,
    Json(req): Json<serde_json::Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let credential = req
        .get("credential")
        .and_then(|v| v.as_str())
        .ok_or_else(|| AppError::BadRequest("credential is required".to_string()))?;

    let _code = reset_store.issue(credential).await;
    // 发送短信通知（ConsoleSmsGateway 默认，SMS_GATEWAY=mock 切换为 Mock）
    // t610：验证码是一次性凭据，绝不进日志；只记后端名与账号标识。
    let gateway = std::env::var("SMS_GATEWAY").unwrap_or_else(|_| "console".to_string());
    let gateway_name = if gateway == "mock" { "mock" } else { "console" };
    tracing::info!("{}", sms_gateway_log(gateway_name, credential));
    Ok(Json(ActionResult::success(serde_json::json!({
        "message": "code sent",
    }))))
}

#[cfg(test)]
mod t610_log_hygiene_tests {
    use super::*;

    /// 日志行精确相等：任何人把验证码拼回日志，本断言立刻红。
    #[test]
    fn sms_gateway_log_never_carries_the_code() {
        assert_eq!(
            sms_gateway_log("mock", "alice@P"),
            "[SMS:mock] code issued credential=alice@P"
        );
        assert_eq!(
            sms_gateway_log("console", "bob@P"),
            "[SMS:console] code issued credential=bob@P"
        );
    }
}
