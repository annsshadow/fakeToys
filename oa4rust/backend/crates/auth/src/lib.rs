// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

use axum::response::{IntoResponse, Response};
use axum::{
    Json, Router,
    extract::{Extension, Path},
    http::HeaderMap,
    routing::{delete, get, post},
};
use chrono::{DateTime, Duration, Utc};
use cookie::{Cookie, Expiration, SameSite, time::Duration as CookieDuration};
use deadpool_postgres::Pool;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use shared::{
    db::dialect,
    error::AppError,
    middleware::{SESSION_COOKIE_NAME, extract_authentication},
    response::{ActionResult, row_opt_json},
};
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};
use uuid::Uuid;

fn make_session_cookie(token: &str, config: &shared::config::AuthConfig) -> String {
    let max_age = CookieDuration::seconds(config.session_ttl_seconds as i64);
    Cookie::build((SESSION_COOKIE_NAME, token))
        .http_only(true)
        .secure(config.cookie_secure)
        .same_site(SameSite::Lax)
        .path("/")
        .max_age(max_age)
        .expires(Expiration::DateTime(
            cookie::time::OffsetDateTime::now_utc() + max_age,
        ))
        .to_string()
}

fn make_clear_cookie(config: &shared::config::AuthConfig) -> String {
    Cookie::build((SESSION_COOKIE_NAME, ""))
        .http_only(true)
        .secure(config.cookie_secure)
        .same_site(SameSite::Lax)
        .path("/")
        .max_age(CookieDuration::ZERO)
        .expires(Expiration::DateTime(
            cookie::time::OffsetDateTime::UNIX_EPOCH,
        ))
        .to_string()
}

fn with_session_cookie<T: IntoResponse>(resp: T, cookie_value: &str) -> Response {
    let mut response = resp.into_response();
    response.headers_mut().append(
        axum::http::header::SET_COOKIE,
        cookie_value.parse().unwrap(),
    );
    response.headers_mut().insert(
        axum::http::header::CACHE_CONTROL,
        axum::http::HeaderValue::from_static("no-store"),
    );
    response
}

pub(crate) fn session_response<T: Serialize>(
    data: T,
    session_token: &str,
    session_manager: &shared::session::SessionManager,
) -> Response {
    with_session_cookie(
        Json(ActionResult::success(data)),
        &make_session_cookie(session_token, &session_manager.auth_config),
    )
}

/// 匿名（无任何凭据）whoami 负载，字段匹配本系统既定 API 响应契约形状。
fn anonymous_whoami_map() -> serde_json::Map<String, Value> {
    let mut map = serde_json::Map::new();
    map.insert(
        "tokenType".to_string(),
        Value::String("anonymous".to_string()),
    );
    map.insert("roleList".to_string(), Value::Array(vec![]));
    map.insert("passwordExpired".to_string(), Value::Bool(false));
    map.insert("identityList".to_string(), Value::Array(vec![]));
    map.insert("id".to_string(), Value::String(String::new()));
    map.insert("name".to_string(), Value::String(String::new()));
    map.insert("employee".to_string(), Value::String(String::new()));
    map.insert("unique".to_string(), Value::String(String::new()));
    map.insert(
        "distinguishedName".to_string(),
        Value::String(String::new()),
    );
    map.insert(
        "orderNumber".to_string(),
        Value::Number(serde_json::Number::from(0)),
    );
    map.insert("controllerList".to_string(), Value::Array(vec![]));
    map.insert(
        "changePasswordTime".to_string(),
        Value::String(String::new()),
    );
    map.insert("lastLoginTime".to_string(), Value::String(String::new()));
    map.insert("lastLoginAddress".to_string(), Value::String(String::new()));
    map.insert("lastLoginClient".to_string(), Value::String(String::new()));
    map.insert("mail".to_string(), Value::String(String::new()));
    map.insert("mobile".to_string(), Value::String(String::new()));
    map.insert("failureTime".to_string(), Value::String(String::new()));
    map.insert(
        "failureCount".to_string(),
        Value::Number(serde_json::Number::from(0)),
    );
    map.insert("topUnitList".to_string(), Value::Array(vec![]));
    map.insert("status".to_string(), Value::String("0".to_string()));
    map.insert("statusDes".to_string(), Value::String(String::new()));
    map.insert("createTime".to_string(), Value::String(String::new()));
    map.insert("updateTime".to_string(), Value::String(String::new()));
    map.insert("sequence".to_string(), Value::String(String::new()));
    map
}

pub mod andfx;
pub mod bind;
pub mod captcha;
pub mod check_token;
mod ldap_auth;
pub mod model;
pub mod mpweixin;
pub mod oauth;
pub mod oidc;
pub mod password;
pub mod person;
pub mod qiyeweixin;
pub mod safe_logout;
pub mod sms;
pub mod sso;
pub mod switch_user;
pub mod two_factor;
pub mod welink;
pub mod zhengwudingding;

// 兼容重导出：会话与限流类型已移入 shared，供外部 crate 使用 auth:: 前缀继续引用
pub use shared::rate_limit::RateLimiter;
pub use shared::session::{Session, SessionManager};

#[cfg(test)]
#[allow(clippy::module_inception)]
mod tests;
#[cfg(test)]
mod tests_generated;

// --- 请求/响应 DTO ---

#[derive(Debug, Deserialize)]
pub struct LoginRequest {
    pub credential: String,
    pub password: String,
    /// 验证码（可选）：仅当前端下发时校验，兼容 camelCase 键。
    #[serde(default, alias = "captchaId")]
    pub captcha_id: Option<String>,
    #[serde(default, alias = "captchaAnswer")]
    pub captcha_answer: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct LoginResponse {
    pub role_list: Vec<String>,
    pub password_expired: bool,
    pub identity_list: Vec<String>,
    pub person: PersonInfo,
}

#[derive(Debug, Serialize, Clone)]
pub struct PersonInfo {
    pub id: String,
    pub unique: String,
    pub name: String,
    pub mobile: Option<String>,
    pub email: Option<String>,
    pub icon: Option<String>,
    pub job: Option<String>,
    pub department: Option<String>,
    pub unit: Option<String>,
    pub position: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct TwoFactorLoginResponse {
    pub person: PersonInfo,
}

// --- 认证处理器 ---

/// 用户登录接口（契约路径 POST /authentication，兼容自造路径）
///
/// 接收用户名/工号（credential）和密码，验证通过后签发 2 小时有效会话令牌。
/// 支持 bcrypt（前缀 {bcrypt}）与 MD5/DES 兼容校验。限流由 shared 中间件统一处理。
/// 登录失败的唯一出口：用户不存在 / 口令错误 / 账户锁定 / 空凭据都用它，
/// 保证状态码与响应体逐字段相同（t659 的枚举修复）。
fn invalid_credentials_response() -> Response {
    Json(ActionResult::<LoginResponse>::error("invalid credentials")).into_response()
}

/// 「用户不存在」分支用的固定 bcrypt 哈希：与该分支的真实口令校验同 cost，
/// 消除「401 快速返回 vs 200 + 60-100ms bcrypt」的账号枚举面（t659）。
///
/// 懒生成一次后复用：首次未命中会多付一次 bcrypt，之后与正常校验同开销。
fn dummy_password_hash() -> &'static str {
    static DUMMY: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    DUMMY.get_or_init(|| {
        match bcrypt::hash("invalid-credentials-dummy", password::BCRYPT_COST) {
            Ok(hash) => format!("{}{}", password::BCRYPT_PREFIX, hash),
            // 生成失败时回落一个合法形状的哈希串：verify 仍会走 bcrypt 解析路径。
            Err(_) => format!("{}$2b$10${}", password::BCRYPT_PREFIX, "x".repeat(53)),
        }
    })
}

#[allow(non_snake_case)]
pub async fn login(
    pool: Extension<Pool>,
    session_manager: Extension<SessionManager>,
    axum::extract::Json(req): axum::extract::Json<LoginRequest>,
) -> Result<Response, AppError> {
    if req.credential.is_empty() || req.password.is_empty() {
        return Ok(invalid_credentials_response());
    }

    // 验证码：仅当前端同时下发 id 与答案时才校验（兼容无验证码登录场景）。
    if let (Some(cid), Some(ans)) = (req.captcha_id.as_deref(), req.captcha_answer.as_deref()) {
        if !cid.is_empty() && !ans.is_empty() && !captcha_verify(cid, ans).await.unwrap_or(false) {
            return Ok(
                Json(ActionResult::<LoginResponse>::error("captcha invalid")).into_response(),
            );
        }
    }

    let client = shared::db::acquire(&pool).await?;

    // 与本仓库既有惯例一致（见 attendance_assemble_control / file_assemble_control）：
    // 直接传入 PG 风格 SQL，由 format_sql 整串重写为当前方言。
    // 不可用 format!("... {}", d.param(n)) 手工拼接——那会生成 MySQL 的 `?`
    // 却又绕过 format_sql 的重写，最终把 `?` 发给 PostgreSQL 导致语法错误。
    let row = client
        .query_opt(
            &dialect().format_sql(
                "SELECT id, unique_id, name, mobile, email, icon, job, department, unit, position, \
                 password_hash, locked, change_password_time::text, password_expired_time::text \
                 FROM auth_person \
                 WHERE unique_id = $1 AND deleted_at IS NULL",
            ),
            &[&req.credential],
        )
        .await
        // 真 DB 错误必须 500，不能伪装成 401（旧实现把两类失败混在一起）。
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let Some(row) = row else {
        // 用户不存在：绝不提前 401 返回。旧实现在这里直接 Unauthorized，既不跑 bcrypt，
        // 又与口令错误的 200 通用信封不同 ⇒ 「401 vs 200 + 耗时」可枚举账号。
        // 现在跑一次同 cost 的 dummy 校验，再回与口令错误**完全相同**的通用信封。
        let _ = password::verify_password_async(
            req.password.clone(),
            dummy_password_hash().to_string(),
            String::new(),
            false,
            None,
        )
        .await;
        return Ok(invalid_credentials_response());
    };

    let person_id: String = row.get("id");
    let person_unique: String = row.get("unique_id");
    let person_name: String = row.get("name");
    let person_mobile: Option<String> = row.get("mobile");
    let person_email: Option<String> = row.get("email");
    let person_icon: Option<String> = row.get("icon");
    let person_job: Option<String> = row.get("job");
    let person_department: Option<String> = row.get("department");
    let person_unit: Option<String> = row.get("unit");
    let person_position: Option<String> = row.get("position");
    let password_hash: String = row.get("password_hash");
    // locked 可空 BOOLEAN：非 Option 解码遇 NULL 会 panic；NULL 按未锁定
    // （与列 DEFAULT false 同义）。
    let locked: bool = row.get::<_, Option<bool>>("locked").unwrap_or(false);
    let change_password_time: Option<String> = row.get("change_password_time");
    let _password_expired_time: Option<String> = row.get("password_expired_time");

    // 检查账户是否被锁定
    if locked {
        // 返回通用错误消息，防止账户锁定状态枚举
        return Ok(invalid_credentials_response());
    }

    // LDAP 认证优先（若启用）：成功后跳过数据库密码校验
    let ldap_result = match ldap_auth::try_ldap_authenticate(&req.credential, &req.password).await {
        Ok(r) => r,
        Err(e) => return Err(e), // LDAP 连接错误：不静默回退
    };
    // 遗留 MD5/DES/3DES 兼容开关（2026-10 安全审计后默认关闭，一次性迁移期由
    // AUTH_LEGACY_COMPAT=true 显式开启；登录/SSO 热路径只读一次 env）。
    let legacy_compat = password::legacy_compat_from_env();
    let valid = match ldap_result {
        Some(ldap_auth::LdapAuthOutcome::Success) => true, // LDAP 认证成功
        Some(ldap_auth::LdapAuthOutcome::Failed) => {
            // LDAP 凭据无效，回退到数据库密码校验
            // bcrypt 是 60-100ms 级 CPU 活，走 spawn_blocking（2026-10-24）
            password::verify_password_async(
                req.password.clone(),
                password_hash.clone(),
                String::new(),
                legacy_compat,
                None,
            )
            .await
        }
        None => {
            // LDAP 未启用（Disabled 或 from_env 返回 None），走数据库密码校验
            password::verify_password_async(
                req.password.clone(),
                password_hash.clone(),
                String::new(),
                legacy_compat,
                None,
            )
            .await
        }
        // Error 和 Disabled 已通过 Err/None 路径处理，此处为防御性分支
        Some(_) => {
            password::verify_password_async(
                req.password.clone(),
                password_hash.clone(),
                String::new(),
                legacy_compat,
                None,
            )
            .await
        }
    };
    if !valid {
        return Ok(invalid_credentials_response());
    }

    // 密码哈希 rehash：检测旧算法（MD5/DES），自动升级为 bcrypt
    if password::needs_rehash(&password_hash) {
        let new_hash = password::rehash_password(&req.password);
        // t951：rehash 只是渐进式加固，失败不影响本次登录（旧哈希仍可验证），
        // 但必须留痕，避免升级永远静默失败。
        if let Err(err) = client
            .execute(
                "UPDATE auth_person SET password_hash = $1, updated_at = NOW() WHERE id = $2",
                &[&new_hash, &person_id],
            )
            .await
        {
            tracing::warn!(error = %err, person_id = %person_id, "密码哈希 rehash 写库失败（登录继续）");
        }
    }

    // 检查密码是否过期（简化实现：如果 change_password_time 为 NULL 则密码过期）
    let password_expired = change_password_time.is_none();

    // 查询用户角色列表
    let role_list: Vec<String> = {
        let role_rows = client
            .query(
                "SELECT r.name FROM auth_role r \
                 JOIN auth_person_role pr ON r.id = pr.role_id \
                 WHERE pr.person_id = $1 AND r.deleted_at IS NULL",
                &[&person_id],
            )
            .await
            .unwrap_or_default();
        role_rows
            .iter()
            .map(|r| r.get::<_, String>("name"))
            .collect()
    };

    // 查询用户身份列表
    let identity_list: Vec<String> = {
        let identity_rows = client
            .query(
                "SELECT i.name FROM auth_identity i \
                 JOIN auth_person_identity pi ON i.id = pi.identity_id \
                 WHERE pi.person_id = $1 AND i.deleted_at IS NULL",
                &[&person_id],
            )
            .await
            .unwrap_or_default();
        identity_rows
            .iter()
            .map(|r| r.get::<_, String>("name"))
            .collect()
    };

    let token = Uuid::new_v4().to_string();
    let session = session_manager
        .create_session(person_unique.clone(), token.clone())
        .await?;

    let response = ActionResult::success(LoginResponse {
        role_list,
        password_expired,
        identity_list,
        person: PersonInfo {
            id: person_id,
            unique: person_unique,
            name: person_name,
            mobile: person_mobile,
            email: person_email,
            icon: person_icon,
            job: person_job,
            department: person_department,
            unit: person_unit,
            position: person_position,
        },
    });

    Ok(with_session_cookie(
        Json(response),
        &make_session_cookie(&session.token, &session_manager.auth_config),
    ))
}

// --- 刷新 / 登出 / 当前用户 ---

/// 刷新会话令牌：浏览器契约，只接受 HttpOnly 会话 Cookie 并旋转，
/// 不接收 body token，也不接受 Bearer（CLI 独立刷新契约留待后续）。
#[allow(non_snake_case)]
pub async fn refresh(
    _pool: Extension<Pool>,
    session_manager: Extension<SessionManager>,
    headers: HeaderMap,
) -> Result<Response, AppError> {
    let authentication = extract_authentication(&headers).ok_or(AppError::Unauthorized)?;
    let old_token = match authentication {
        shared::middleware::Authentication::Cookie(token) => token,
        // 存在 Cookie 时 extract_authentication 只会返回 Cookie，因此 Bearer 分支意味着
        // 请求只携带 Bearer——refresh 是浏览器契约，拒绝。
        _ => return Err(AppError::Unauthorized),
    };
    if old_token.is_empty() {
        return Err(AppError::Unauthorized);
    }
    let session = session_manager
        .validate_session(&old_token)
        .await
        .ok_or(AppError::Unauthorized)?;

    let new_token = Uuid::new_v4().to_string();
    session_manager
        .create_session(session.person_unique, new_token.clone())
        .await?;
    session_manager.remove_session(&old_token).await;

    Ok(with_session_cookie(
        Json(ActionResult::success(Value::Object(serde_json::Map::new()))),
        &make_session_cookie(&new_token, &session_manager.auth_config),
    ))
}

/// 用户登出接口（契约路径 DELETE /authentication，兼容自造路径）
/// 幂等且不接收 body token。
#[allow(non_snake_case)]
pub async fn logout(
    session_manager: Extension<SessionManager>,
    headers: HeaderMap,
) -> Result<Response, AppError> {
    if let Some(authentication) = extract_authentication(&headers) {
        if !authentication.token().is_empty() {
            session_manager.remove_session(authentication.token()).await;
        }
    }
    Ok(with_session_cookie(
        Json(ActionResult::success(Value::Object(
            serde_json::Map::from_iter([(
                "message".to_string(),
                Value::String("logged out".to_string()),
            )]),
        ))),
        &make_clear_cookie(&session_manager.auth_config),
    ))
}

/// 查询当前认证用户信息（契约路径 GET /authentication，兼容自造路径）
///
/// 从会话解析当前用户身份，按 unique_id 查询数据库（不再取首条记录）。
/// 凭据语义（对齐计划 R3，不回退 Bearer）：
/// - 完全无凭据 → 匿名 200（既定契约行为，前端首访/探测）。
/// - 凭据存在但无效（空/过期/篡改，或 Cookie 存在故不回退 Bearer）→ 401。
#[allow(non_snake_case)]
#[rustfmt::skip]
pub async fn whoami(
    pool: Extension<Pool>,
    session_manager: Extension<SessionManager>,
    headers: HeaderMap,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session_token = match extract_authentication(&headers) {
        None => {
            return Ok(Json(ActionResult::legacy_success(
                Value::Object(anonymous_whoami_map()),
                0,
                -1,
            )))
        }
        Some(authentication) => {
            let token = authentication.token().to_string();
            if token.is_empty() {
                return Err(AppError::Unauthorized);
            }
            token
        }
    };

    let session = match session_manager.validate_session(&session_token).await {
        Some(s) => s,
        None => return Err(AppError::Unauthorized),
    };

    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            &dialect().format_sql(
                "SELECT id, unique_id, name, mobile, email FROM auth_person \
                 WHERE unique_id = $1 AND locked = false AND deleted_at IS NULL",
            ),
            &[&session.person_unique],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => {
            // 字段集对齐 GET /authentication（whoami）实测响应
            // （plan002 U2 行为对齐，基准见 docs/audits/2026-08-24-001-behavior-compare-first-run.md）。
            let id: String = row.get("id");
            let unique_id: String = row.get("unique_id");
            let name: String = row.get("name");
            let mobile: Option<String> = row.get("mobile");
            let email: Option<String> = row.get("email");
            // 管理区授权依赖 whoami 返回真实角色名：查询该用户未删除、未禁用的角色。
            // 查询失败时 fail-closed 为空列表，不把任何人误判为管理员。
            let role_list: Vec<String> = {
                let role_rows = client
                    .query(
                        "SELECT r.name FROM auth_role r \
                         JOIN auth_person_role pr ON r.id = pr.role_id \
                         WHERE pr.person_id = $1 AND r.deleted_at IS NULL AND r.disable = false",
                        &[&id],
                    )
                    .await
                    .unwrap_or_default();
                role_rows
                    .iter()
                    .map(|r| r.get::<_, String>("name"))
                    .collect()
            };
            let distinguished_name = format!("{}@{}@P", name, unique_id);
            let mut map = serde_json::Map::new();
            map.insert("tokenType".to_string(), Value::String("user".to_string()));
            map.insert(
                "roleList".to_string(),
                Value::Array(role_list.into_iter().map(Value::String).collect()),
            );
            map.insert("passwordExpired".to_string(), Value::Bool(false));
            map.insert("identityList".to_string(), Value::Array(vec![]));
            map.insert("id".to_string(), Value::String(id));
            map.insert("name".to_string(), Value::String(name.clone()));
            map.insert("employee".to_string(), Value::String(String::new()));
            map.insert("unique".to_string(), Value::String(unique_id.clone()));
            map.insert(
                "distinguishedName".to_string(),
                Value::String(distinguished_name),
            );
            map.insert(
                "orderNumber".to_string(),
                Value::Number(serde_json::Number::from(0)),
            );
            map.insert("controllerList".to_string(), Value::Array(vec![]));
            map.insert(
                "changePasswordTime".to_string(),
                Value::String(String::new()),
            );
            map.insert("lastLoginTime".to_string(), Value::String(String::new()));
            map.insert("lastLoginAddress".to_string(), Value::String(String::new()));
            map.insert("lastLoginClient".to_string(), Value::String(String::new()));
            map.insert("mail".to_string(), Value::String(String::new()));
            map.insert("email".to_string(), Value::String(email.unwrap_or_default()));
            map.insert(
                "mobile".to_string(),
                Value::String(mobile.unwrap_or_default()),
            );
            map.insert("failureTime".to_string(), Value::String(String::new()));
            map.insert(
                "failureCount".to_string(),
                Value::Number(serde_json::Number::from(0)),
            );
            map.insert("topUnitList".to_string(), Value::Array(vec![]));
            map.insert("status".to_string(), Value::String("0".to_string()));
            map.insert("statusDes".to_string(), Value::String(String::new()));
            map.insert("createTime".to_string(), Value::String(String::new()));
            map.insert("updateTime".to_string(), Value::String(String::new()));
            map.insert("sequence".to_string(), Value::String(String::new()));
            // 非分页端点信封实测：size=-1、count=0
            Ok(Json(ActionResult::legacy_success(
                Value::Object(map),
                0,
                -1,
            )))
        }
        None => Ok(Json(ActionResult::error("user not found"))),
    }
}

// --- 短信验证码（code）---

#[derive(Debug, Clone)]
struct CodeEntry {
    code: String,
    expires_at: DateTime<Utc>,
    attempts: u32,
}

const CODE_TTL_MINUTES: i64 = 5;
const CODE_ATTEMPTS: u32 = 5;

/// 短信验证码存储：credential → 一次性验证码（发送后校验用）
pub struct CodeStore {
    entries: Mutex<HashMap<String, CodeEntry>>,
}

impl Default for CodeStore {
    fn default() -> Self {
        Self::new()
    }
}

impl CodeStore {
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

    /// 为 credential 生成 6 位数字验证码并存储，返回明文（发送渠道使用）
    pub fn issue(&self, key: &str) -> String {
        self.cleanup();
        let code = format!("{:06}", rand_code());
        if let Ok(mut map) = self.entries.lock() {
            map.insert(
                key.to_string(),
                CodeEntry {
                    code: code.clone(),
                    expires_at: Utc::now() + Duration::minutes(CODE_TTL_MINUTES),
                    attempts: 0,
                },
            );
        }
        code
    }

    /// 校验验证码：通过删除（一次性），错误达上限删除
    pub fn verify(&self, key: &str, code: &str) -> bool {
        self.cleanup();
        let Ok(mut map) = self.entries.lock() else {
            return false;
        };
        let Some(entry) = map.get_mut(key) else {
            return false;
        };
        if entry.expires_at <= Utc::now() {
            map.remove(key);
            return false;
        }
        if entry.code == code.trim() {
            map.remove(key);
            return true;
        }
        entry.attempts += 1;
        if entry.attempts >= CODE_ATTEMPTS {
            map.remove(key);
        }
        false
    }
}

fn rand_code() -> u32 {
    (uuid::Uuid::new_v4().as_u128() % 1_000_000) as u32
}

pub(crate) fn code_store() -> &'static CodeStore {
    static STORE: OnceLock<CodeStore> = OnceLock::new();
    STORE.get_or_init(CodeStore::new)
}

// --- 临时 Token 存储（双因素登录阶段绑定）---

#[derive(Clone)]
struct TempTokenEntry {
    credential: String,
    expires_at: DateTime<Utc>,
}

const TEMP_TOKEN_TTL_MINUTES: i64 = 5;

pub struct TempTokenStore {
    entries: Mutex<HashMap<String, TempTokenEntry>>,
}

impl Default for TempTokenStore {
    fn default() -> Self {
        Self::new()
    }
}

impl TempTokenStore {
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

    pub fn issue(&self, credential: &str) -> String {
        self.cleanup();
        let token = Uuid::new_v4().to_string();
        if let Ok(mut map) = self.entries.lock() {
            map.insert(
                token.clone(),
                TempTokenEntry {
                    credential: credential.to_string(),
                    expires_at: Utc::now() + Duration::minutes(TEMP_TOKEN_TTL_MINUTES),
                },
            );
        }
        token
    }

    pub fn verify(&self, token: &str) -> Option<String> {
        self.cleanup();
        let Ok(mut map) = self.entries.lock() else {
            return None;
        };
        let entry = map.remove(token)?;
        if entry.expires_at <= Utc::now() {
            return None;
        }
        Some(entry.credential)
    }
}

pub(crate) fn temp_token_store() -> &'static TempTokenStore {
    static STORE: OnceLock<TempTokenStore> = OnceLock::new();
    STORE.get_or_init(TempTokenStore::new)
}

/// GET /authentication/code/credential/{credential} —— 向凭据发送登录验证码
#[allow(non_snake_case)]
pub async fn code_send(
    pool: Extension<Pool>,
    Path(credential): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    if credential.is_empty() {
        return Err(AppError::BadRequest(
            "credential cannot be empty".to_string(),
        ));
    }
    // 检查凭证是否存在（防止对任意凭据发送验证码）
    let client = shared::db::acquire(&pool).await?;
    let person = client
        .query_opt(
            "SELECT mobile FROM auth_person WHERE unique_id = $1 AND deleted_at IS NULL",
            &[&credential],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let Some(person) = person else {
        // 返回通用成功消息，防止凭据枚举
        return Ok(Json(ActionResult::success(Value::Object(
            serde_json::Map::from_iter([(
                "message".to_string(),
                Value::String("code sent".to_string()),
            )]),
        ))));
    };
    let mobile: Option<String> = person.get("mobile");
    let mobile = mobile.unwrap_or_default();
    // 无手机号时仍返回通用成功，避免凭据枚举；有手机号时才下发短信。
    if mobile.trim().is_empty() {
        return Ok(Json(ActionResult::success(Value::Object(
            serde_json::Map::from_iter([(
                "message".to_string(),
                Value::String("code sent".to_string()),
            )]),
        ))));
    }
    let plain = code_store().issue(&credential);
    crate::sms::send_login_code(mobile.trim(), &plain).await?;
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([(
            "message".to_string(),
            Value::String("code sent".to_string()),
        )]),
    ))))
}

/// POST /authentication/code —— 双因素登录第二阶段
///
/// 验证 credential + codeAnswer + temp_token，签发完整会话
#[allow(non_snake_case)]
pub async fn code(
    pool: Extension<Pool>,
    session_manager: Extension<SessionManager>,
    Json(payload): Json<Value>,
) -> Result<Response, AppError> {
    let credential = payload
        .get("credential")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let code_answer = payload
        .get("codeAnswer")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let temp_token = payload
        .get("tempToken")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();

    if credential.is_empty() || code_answer.is_empty() || temp_token.is_empty() {
        return Ok(Json(ActionResult::<TwoFactorLoginResponse>::error(
            "invalid request",
        ))
        .into_response());
    }

    let bound_credential = temp_token_store().verify(&temp_token);
    let bound_credential = match bound_credential {
        Some(cred) => cred,
        None => {
            return Ok(Json(ActionResult::<TwoFactorLoginResponse>::error(
                "invalid or expired session",
            ))
            .into_response());
        }
    };

    if bound_credential != credential {
        return Ok(Json(ActionResult::<TwoFactorLoginResponse>::error(
            "credential mismatch",
        ))
        .into_response());
    }

    let code_valid = code_store().verify(&credential, &code_answer);
    if !code_valid {
        return Ok(Json(ActionResult::<TwoFactorLoginResponse>::error(
            "invalid code",
        ))
        .into_response());
    }

    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_one(
            "SELECT id, unique_id, name, mobile, email, icon, job, department, unit, position \
             FROM auth_person \
             WHERE unique_id = $1 AND locked = false AND deleted_at IS NULL",
            &[&credential],
        )
        .await
        .map_err(|_| AppError::Unauthorized)?;

    let person_id: String = row.get("id");
    let person_unique: String = row.get("unique_id");
    let person_name: String = row.get("name");
    let person_mobile: Option<String> = row.get("mobile");
    let person_email: Option<String> = row.get("email");
    let person_icon: Option<String> = row.get("icon");
    let person_job: Option<String> = row.get("job");
    let person_department: Option<String> = row.get("department");
    let person_unit: Option<String> = row.get("unit");
    let person_position: Option<String> = row.get("position");

    let token = Uuid::new_v4().to_string();
    let session = session_manager
        .create_session(person_unique.clone(), token.clone())
        .await?;

    Ok(with_session_cookie(
        Json(ActionResult::success(TwoFactorLoginResponse {
            person: PersonInfo {
                id: person_id,
                unique: person_unique,
                name: person_name,
                mobile: person_mobile,
                email: person_email,
                icon: person_icon,
                job: person_job,
                department: person_department,
                unit: person_unit,
                position: person_position,
            },
        })),
        &make_session_cookie(&session.token, &session_manager.auth_config),
    ))
}

// --- 组织架构查询（保持既有契约路径）---

/// 获取组织架构树（部门/单位列表）
#[allow(non_snake_case)]
pub async fn unit_list(pool: Extension<Pool>) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT id, name, parent_id, level FROM auth_unit \
             WHERE deleted_at IS NULL ORDER BY level",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            let mut map = serde_json::Map::new();
            map.insert("id".to_string(), Value::String(row.get("id")));
            map.insert("name".to_string(), Value::String(row.get("name")));
            if let Some(val) = row_opt_json::<String>(row, "parent_id") {
                map.insert("parentId".to_string(), val);
            }
            map.insert(
                "level".to_string(),
                Value::Number(serde_json::Number::from(row.get::<_, i32>("level"))),
            );
            Value::Object(map)
        })
        .collect();

    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        count,
        0,
    )))
}

/// 获取角色列表
#[allow(non_snake_case)]
pub async fn role_list(pool: Extension<Pool>) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT id, name, description FROM auth_role WHERE deleted_at IS NULL LIMIT 50",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            let mut map = serde_json::Map::new();
            map.insert("id".to_string(), Value::String(row.get("id")));
            map.insert("name".to_string(), Value::String(row.get("name")));
            if let Some(val) = row_opt_json::<String>(row, "description") {
                map.insert("description".to_string(), val);
            }
            Value::Object(map)
        })
        .collect();

    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        count,
        0,
    )))
}

/// 获取用户组列表
#[allow(non_snake_case)]
pub async fn group_list(pool: Extension<Pool>) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT id, name FROM auth_group WHERE disable = false AND deleted_at IS NULL",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                ("name".to_string(), Value::String(row.get("name"))),
            ]))
        })
        .collect();

    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        count,
        0,
    )))
}

// --- 验证码 + 短信集成函数 ---

/// 生成验证码（使用 auth::captcha 模块），返回 (captcha_id, data_uri)
#[allow(non_snake_case)]
pub async fn captcha_generate() -> Result<(String, String), AppError> {
    let Json(result) = crate::captcha::captcha_default().await?;
    let data = result.data.ok_or(AppError::Internal)?;
    let id = data
        .get("captchaId")
        .and_then(|v| v.as_str())
        .ok_or(AppError::Internal)?
        .to_string();
    let image = data
        .get("image")
        .and_then(|v| v.as_str())
        .ok_or(AppError::Internal)?
        .to_string();
    Ok((id, image))
}

/// 校验验证码（使用 captcha_store crate）
#[allow(non_snake_case)]
pub async fn captcha_verify(captcha_id: &str, answer: &str) -> Result<bool, AppError> {
    use captcha_store::VerifyResult;
    match captcha_store::captcha_store().verify(captcha_id, answer) {
        VerifyResult::Ok => Ok(true),
        VerifyResult::TooManyAttempts => Err(AppError::BadRequest("too many attempts".to_string())),
        VerifyResult::Expired => Err(AppError::BadRequest("captcha expired".to_string())),
        _ => Err(AppError::BadRequest("invalid captcha".to_string())),
    }
}

// --- 路由注册 ---

/// 构建认证模块路由
///
/// 契约路径（AuthenticationAction 对齐）：
///   POST   /authentication            登录
///   DELETE /authentication            登出
///   GET    /authentication            当前用户
///   POST   /authentication/refresh    刷新令牌
/// 保留自造路径 /login、/logout、/who 作兼容（前端尚未切到契约路径）。
/// 验证码、扫码绑定、OAuth 端点由对应模块子 router 提供。
pub fn router(pool: Pool, rate_limiter: RateLimiter, session_manager: SessionManager) -> Router {
    Router::new()
        .route("/authentication", post(login))
        .route("/authentication", delete(logout))
        .route("/authentication", get(whoami))
        .route("/authentication/login", post(login))
        .route("/authentication/logout", post(logout))
        .route("/authentication/who", get(whoami))
        .route("/authentication/refresh", post(refresh))
        .route("/authentication/code", post(code))
        .route(
            "/authentication/code/credential/{credential}",
            get(code_send),
        )
        .route("/authentication/oauth/list", get(oauth::oauth_list))
        .route(
            "/authentication/oauth/qywx/config",
            get(oauth::oauth_qywx_config),
        )
        .route(
            "/authentication/oauth/dingding/config",
            get(oauth::oauth_dingding_config),
        )
        .route(
            "/authentication/oauth/name/{name}",
            get(oauth::oauth_name_config),
        )
        .route(
            "/authentication/oauth/login/qywx/code/{code}",
            get(oauth::oauth_login_qywx),
        )
        .route(
            "/authentication/oauth/login/dingding/code/{code}",
            get(oauth::oauth_login_dingding),
        )
        .route(
            "/authentication/oauth/login/name/{name}/code/{code}/redirecturi/{redirectUri}",
            get(oauth::oauth_login_name),
        )
        .route(
            "/authentication/oauth/bind/name/{name}/code/{code}/redirecturi/{redirectUri}",
            get(oauth::oauth_bind_name),
        )
        .merge(oidc::oidc_router())
        .merge(captcha::captcha_router())
        .merge(sms::sms_router())
        .merge(bind::bind_router())
        .merge(welink::router())
        .merge(mpweixin::router())
        .merge(qiyeweixin::router())
        .merge(zhengwudingding::router())
        .route(
            "/authentication/two_factor",
            post(two_factor::two_factor_login),
        )
        .route(
            "/authentication/safe/logout",
            post(safe_logout::safe_logout),
        )
        .route(
            "/authentication/check/token",
            post(check_token::check_token),
        )
        .route("/authentication/sso", post(sso::sso_post_login))
        .route("/authentication/sso/encrypt", post(sso::sso_encrypt))
        .route(
            "/authentication/sso/client/{client}/token/{token}",
            get(sso::sso_get_login),
        )
        .route("/authentication/switchuser", post(switch_user::switch_user))
        .route("/authentication/unit/list", get(unit_list))
        .route("/authentication/role/list", get(role_list))
        .route("/authentication/group/list", get(group_list))
        .route(
            "/andfx/moa/sso/token/{token}/enter/{enterId}",
            get(andfx::andfx_moa_sso),
        )
        .layer(Extension(pool))
        .layer(Extension(rate_limiter))
        .layer(Extension(session_manager))
}

#[cfg(test)]
pub fn test_router(_pool: deadpool_postgres::Pool) -> axum::Router {
    use shared::testing::test_pool;
    let pool = test_pool();
    let rate_limiter = shared::rate_limit::RateLimiter::new();
    let session_manager = shared::session::SessionManager::with_pool(pool.clone());
    router(pool, rate_limiter, session_manager)
}

#[cfg(test)]
mod t659_enumeration_tests {
    use super::*;

    /// dummy 哈希必须是合法 bcrypt 形态，且校验真的跑 bcrypt（耗时下限，避免秒过的假哈希）。
    #[test]
    fn dummy_password_hash_really_runs_bcrypt() {
        let hash = dummy_password_hash();
        assert!(
            hash.starts_with(password::BCRYPT_PREFIX),
            "必须带 bcrypt 前缀：{hash}"
        );
        let raw = hash.trim_start_matches(password::BCRYPT_PREFIX);
        assert!(raw.starts_with("$2"), "必须是 bcrypt 形态：{raw}");
        let started = std::time::Instant::now();
        let ok = bcrypt::verify("wrong-password", raw).unwrap_or(false);
        assert!(!ok, "dummy 哈希不得匹配任意口令");
        assert!(
            started.elapsed().as_millis() >= 5,
            "dummy 校验必须真的跑 bcrypt（不能秒过）"
        );
    }

    /// 所有失败分支共用的信封：200（不是 401）+ 通用 error 字段。
    #[tokio::test]
    async fn invalid_credentials_envelope_is_uniform() {
        let response = invalid_credentials_response();
        assert_eq!(
            response.status(),
            axum::http::StatusCode::OK,
            "必须 200，不是 401"
        );
        let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let json: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        assert!(
            json.to_string().contains("invalid credentials"),
            "通用文案必须出现：{json}"
        );
        assert!(
            json.get("data").is_none_or(|v| v.is_null()),
            "不得带 data：{json}"
        );
    }

    /// 带库：不存在用户 vs 错误口令必须不可区分；DB 不可用不得伪装成 401。
    /// 运行：TEST_DATABASE_URL/DATABASE_URL 指向已迁移库，`cargo test -p auth --lib t661 -- --ignored`。
    #[tokio::test]
    #[ignore = "requires a running PostgreSQL server"]
    async fn t661_missing_user_and_wrong_password_are_indistinguishable() {
        use axum::extract::Extension;

        let pool = shared::testing::test_pool();
        let Ok(client) = pool.get().await else {
            eprintln!("skip t661: database unreachable");
            return;
        };
        let hash = format!(
            "{}{}",
            password::BCRYPT_PREFIX,
            bcrypt::hash("right-pass", password::BCRYPT_COST).unwrap()
        );
        client
            .execute(
                "INSERT INTO auth_person (id, unique_id, name, password_hash, locked) \
                 VALUES ($1, $2, $3, $4, false) \
                 ON CONFLICT (id) DO UPDATE SET password_hash = EXCLUDED.password_hash",
                &[&"t661-id", &"t661-user", &"T661 User", &hash],
            )
            .await
            .unwrap();
        drop(client);
        let manager = shared::session::SessionManager::with_pool(pool.clone());

        async fn call(
            pool: &deadpool_postgres::Pool,
            manager: &shared::session::SessionManager,
            credential: &str,
            pwd: &str,
        ) -> (
            axum::http::StatusCode,
            serde_json::Value,
            std::time::Duration,
        ) {
            use axum::extract::Extension;
            let started = std::time::Instant::now();
            let resp = login(
                Extension(pool.clone()),
                Extension(manager.clone()),
                Json(LoginRequest {
                    credential: credential.to_string(),
                    password: pwd.to_string(),
                    captcha_id: None,
                    captcha_answer: None,
                }),
            )
            .await
            .expect("login 不应返回 Err（无行必须是 200 信封）");
            let status = resp.status();
            let bytes = axum::body::to_bytes(resp.into_body(), usize::MAX)
                .await
                .unwrap();
            let json = serde_json::from_slice(&bytes).unwrap_or(serde_json::Value::Null);
            (status, json, started.elapsed())
        }

        let (s1, b1, t1) = call(&pool, &manager, "t661-no-such-user", "whatever").await;
        let (s2, b2, t2) = call(&pool, &manager, "t661-user", "wrong-pass").await;
        assert_eq!(s1, s2, "不存在用户与错误口令的状态码必须相同");
        assert_eq!(s1, axum::http::StatusCode::OK, "必须是 200 通用信封");
        // date 是响应生成时刻的秒级时间戳，两次 bcrypt 请求可能跨秒；
        // 排除该易变字段后逐字段比对，避免时间边界导致枚举测试假红。
        let mut b1_normalized = b1.clone();
        let mut b2_normalized = b2.clone();
        assert!(
            b1_normalized.get("date").is_some() && b2_normalized.get("date").is_some(),
            "错误信封必须带 date 字段：{b1} vs {b2}"
        );
        if let Some(obj) = b1_normalized.as_object_mut() {
            obj.remove("date");
        }
        if let Some(obj) = b2_normalized.as_object_mut() {
            obj.remove("date");
        }
        assert_eq!(
            b1_normalized, b2_normalized,
            "响应体除 date 时间戳外必须逐字段相同：{b1} vs {b2}"
        );
        assert!(
            b1.get("data").is_none_or(|v| v.is_null()),
            "不得带 data：{b1}"
        );
        assert!(
            t1.as_millis() >= 5,
            "不存在用户也必须跑 bcrypt（耗时 {t1:?}）"
        );
        assert!(t2.as_millis() >= 5, "错误口令必须跑 bcrypt（耗时 {t2:?}）");

        // DB 不可用：不得伪装成 401。
        let dead = shared::testing::test_pool();
        dead.close();
        let err = login(
            Extension(dead),
            Extension(manager),
            Json(LoginRequest {
                credential: "t661-user".to_string(),
                password: "right-pass".to_string(),
                captcha_id: None,
                captcha_answer: None,
            }),
        )
        .await
        .expect_err("DB 不可用必须返回错误而不是成功信封");
        assert!(
            !matches!(err, AppError::Unauthorized),
            "DB 错误不得伪装成 401，实得 {err:?}"
        );
    }

    #[test]
    fn t516_code_send_dispatches_verification_code_via_sms_gateway() {
        let source = include_str!("lib.rs");
        let start = source
            .find("pub async fn code_send(")
            .expect("code_send handler");
        let body = &source[start..start + 1600];
        assert!(
            body.contains("send_verification_code")
                || body.contains("sms_send")
                || body.contains("send_login_code"),
            "code_send 必须实际调用短信网关，而不是只把验证码写入内存 CodeStore"
        );
    }
}
