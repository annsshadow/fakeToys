// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

use axum::{Json, extract::Extension};
use deadpool_postgres::Pool;
use serde::{Deserialize, Serialize};
use shared::db::dialect;
use shared::error::AppError;
use shared::response::ActionResult;

use crate::{code_store, ldap_auth, password, temp_token_store};
use tracing::warn;

// ──────────────────────────────────────────────────────────────────────────────
// two_factor — 双因素登录第一阶段（短信验证码发送）
//
// 流程：POST /authentication/two_factor
//   1. 验证第一因子：credential + password
//   2. 发送短信验证码
//   3. 签发临时 token（绑定到 credential，防止凭证交换攻击）
//   4. 返回 {value: true, password_expired: bool, temp_token: "..."}
//
// 安全：第一因子失败时返回相同错误消息，不暴露是否验证码正确（防枚举）
// ──────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Deserialize)]
pub struct TwoFactorLoginRequest {
    pub credential: String,
    pub password: String,
}

#[derive(Debug, Serialize)]
pub struct TwoFactorPhase1Response {
    pub value: bool,
    pub password_expired: bool,
    pub temp_token: String,
}

/// POST /authentication/two_factor —— 双因素登录第一阶段
///
/// 验证 credential + password，发送短信验证码，签发临时 token（阶段绑定）
pub async fn two_factor_login(
    pool: Extension<Pool>,
    Json(req): Json<TwoFactorLoginRequest>,
) -> Result<Json<ActionResult<TwoFactorPhase1Response>>, AppError> {
    if req.credential.is_empty() || req.password.is_empty() {
        return Ok(Json(ActionResult::error("invalid credentials")));
    }

    let client = shared::db::acquire(&pool).await?;

    // 同 login：传入 PG 风格 SQL 交由 format_sql 整串重写，
    // 不可手工拼接 d.param(n)（会生成绕过重写的 MySQL `?` 占位符）。
    let row = client
        .query_one(
            &dialect().format_sql(
                "SELECT id, unique_id, name, mobile, email, icon, job, department, unit, position, \
                 password_hash, locked, change_password_time::text, password_expired_time::text \
                 FROM auth_person \
                 WHERE unique_id = $1 AND deleted_at IS NULL",
            ),
            &[&req.credential],
        )
        .await
        .map_err(|_| AppError::Unauthorized)?;

    let person_unique: String = row.get("unique_id");
    // locked 可空 BOOLEAN：非 Option 解码遇 NULL 会 panic；NULL 按未锁定。
    let locked: bool = row.get::<_, Option<bool>>("locked").unwrap_or(false);
    let password_hash: String = row.get("password_hash");
    let change_password_time: Option<String> = row.get("change_password_time");

    if locked {
        // 返回通用错误消息，防止账户锁定状态枚举
        return Ok(Json(ActionResult::error("invalid credentials")));
    }

    // 遗留格式兼容开关只读一次 env（2026-10 安全审计：默认关闭）。
    let legacy_compat = crate::password::legacy_compat_from_env();
    let valid = match ldap_auth::try_ldap_authenticate(&req.credential, &req.password).await {
        Ok(Some(ldap_auth::LdapAuthOutcome::Success)) => true,
        Ok(Some(ldap_auth::LdapAuthOutcome::Failed)) => {
            warn!(
                "LDAP auth failed for two_factor user {}, falling back to DB",
                req.credential
            );
            password::verify_password(&req.password, &password_hash, "", legacy_compat, None)
        }
        Ok(None) | Ok(Some(ldap_auth::LdapAuthOutcome::Disabled)) => {
            password::verify_password(&req.password, &password_hash, "", legacy_compat, None)
        }
        Err(_) => {
            return Ok(Json(ActionResult::error("invalid credentials")));
        }
        Ok(Some(ldap_auth::LdapAuthOutcome::Error)) => {
            return Ok(Json(ActionResult::error("invalid credentials")));
        }
    };
    if !valid {
        return Ok(Json(ActionResult::error("invalid credentials")));
    }

    let password_expired = change_password_time.is_none();

    let _plain = code_store().issue(&person_unique);

    let temp_token = temp_token_store().issue(&person_unique);

    Ok(Json(ActionResult::success(TwoFactorPhase1Response {
        value: true,
        password_expired,
        temp_token,
    })))
}
