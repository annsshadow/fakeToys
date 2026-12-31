// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

use axum::{Json, extract::Extension, extract::Path, extract::Query, response::Response};
use base64::Engine;
use deadpool_postgres::Pool;
use hmac::{Hmac, KeyInit, Mac};
use serde::Deserialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
// sha2 0.11 与 sha1 0.11 同用 digest 0.11，`Sha1::digest` 由 `sha2::Digest`
// 这一个 trait 覆盖，不再需要匿名导入 sha1::Digest（2026-11-01 hmac/sha2 成对升级）。
use shared::error::AppError;
use shared::response::ActionResult;
use shared::session::SessionManager;
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

// ──────────────────────────────────────────────────────────────────────────────
// oauth — 企业微信 / 钉钉第三方登录
//
// 配置经环境变量注入（AppKey/AppSecret 不落代码）：
//   QYWX_CORP_ID / QYWX_AGENT_ID / QYWX_APP_SECRET       企业微信
//   DINGDING_APP_KEY / DINGDING_APP_SECRET               钉钉
//   OAUTH_REDIRECT_BASE                                  回调域名（默认 http://localhost:3000）
//
// 流程：config 返回授权 URL → 前端完成第三方授权后拿到 code →
// 前端调 login 端点（code 放路径段）→ 后端 code→token 交换（真实 HTTP 调用）→
// 按第三方 userid 绑定或创建本地用户 → 签发会话 token。
//
// 绑定关系采用 unique_id 约定前缀：qywx_{userid} / dingding_{userid}。
// 回调 URL 的 redirect_uri 指向前端页面（{OAUTH_REDIRECT_BASE}/），由前端
// 从回跳地址解析 code 后调用 login 端点；redirecturi/{redirectUri} 变体
// 校验 redirect_uri 与 OAUTH_REDIRECT_BASE 同源（白名单），否则 400。
// ──────────────────────────────────────────────────────────────────────────────

pub const QYWX_NAME: &str = "qywx";
pub const DINGDING_NAME: &str = "dingding";

const QYWX_UNIQUE_PREFIX: &str = "qywx_";
const DINGDING_UNIQUE_PREFIX: &str = "dingding_";

const OAUTH_STATE_TTL_MINUTES: i64 = 10;
const OAUTH_STATE_MAX: usize = 1024;

static OAUTH_STATES: OnceLock<Mutex<HashMap<String, chrono::DateTime<chrono::Utc>>>> =
    OnceLock::new();

fn oauth_states() -> &'static Mutex<HashMap<String, chrono::DateTime<chrono::Utc>>> {
    OAUTH_STATES.get_or_init(|| Mutex::new(HashMap::new()))
}

/// 生成并登记服务端 state（OAuth/OIDC 回调 CSRF 防护）。pub(crate) 供 oidc 复用同一状态库。
/// 带 TTL 与容量上限，防止未回调授权跳转无界增长（内存型 DoS）。
pub(crate) fn generate_state() -> String {
    let now = chrono::Utc::now();
    let s = uuid::Uuid::new_v4().to_string();
    let mut states = oauth_states().lock().unwrap();
    states.retain(|_, expires_at| *expires_at > now);
    if states.len() >= OAUTH_STATE_MAX {
        if let Some(oldest) = states
            .iter()
            .min_by_key(|(_, expires_at)| **expires_at)
            .map(|(k, _)| k.clone())
        {
            states.remove(&oldest);
        }
    }
    states.insert(
        s.clone(),
        now + chrono::Duration::minutes(OAUTH_STATE_TTL_MINUTES),
    );
    s
}

/// 校验并消费 state（一次性且必须在 TTL 内）。pub(crate) 供 oidc 复用。
pub(crate) fn validate_state(s: &str) -> bool {
    oauth_states()
        .lock()
        .unwrap()
        .remove(s)
        .is_some_and(|expires_at| expires_at > chrono::Utc::now())
}

// ──────────────────────────────────────────────────────────────────────────────
// PKCE (Proof Key for Code Exchange)
//
// PKCE 防止授权码拦截攻击。流程：
// 1. 生成 code_verifier（随机字符串）和 code_challenge（SHA256 哈希）
// 2. 授权 URL 携带 code_challenge
// 3. 回调时携带原始 code_verifier，服务端验证一致性
// ──────────────────────────────────────────────────────────────────────────────

fn generate_code_verifier() -> String {
    let binding = uuid::Uuid::new_v4();
    let bytes = binding.as_bytes();
    base64::engine::general_purpose::URL_SAFE.encode(bytes)
}

fn compute_code_challenge(verifier: &str) -> String {
    let hash = Sha256::digest(verifier.as_bytes());
    base64::engine::general_purpose::URL_SAFE.encode(hash)
}

/// PKCE 状态存储：state → (code_verifier, expires_at)
#[derive(Debug, Clone)]
struct PkceEntry {
    code_verifier: String,
    expires_at: chrono::DateTime<chrono::Utc>,
}

fn pkce_store() -> &'static Mutex<HashMap<String, PkceEntry>> {
    static STORE: OnceLock<Mutex<HashMap<String, PkceEntry>>> = OnceLock::new();
    STORE.get_or_init(|| Mutex::new(HashMap::new()))
}

fn store_pkce(state: &str, code_verifier: &str) {
    let mut store = pkce_store().lock().unwrap();
    store.insert(
        state.to_string(),
        PkceEntry {
            code_verifier: code_verifier.to_string(),
            expires_at: chrono::Utc::now() + chrono::Duration::minutes(10),
        },
    );
}

fn validate_and_remove_pkce(state: &str, code_verifier: &str) -> bool {
    let mut store = pkce_store().lock().unwrap();
    if let Some(entry) = store.remove(state) {
        if entry.expires_at <= chrono::Utc::now() {
            return false;
        }
        return entry.code_verifier == code_verifier;
    }
    false
}

// ──────────────────────────────────────────────────────────────────────────────
// 提供商签名验证
//
// 验证第三方提供商的请求签名，防止伪造请求。
// 微信/钉钉在回调时会携带签名参数，需验证其合法性。
// ──────────────────────────────────────────────────────────────────────────────

/// 验证微信签名
/// 算法：将 token、timestamp、nonce 按字典序排序后拼接，计算 SHA1 哈希，与 signature 对比。
/// SHA1 为微信回调协议固定算法不可变更；比较改为常量时间，防计时侧信道。
pub fn verify_wechat_signature(token: &str, signature: &str, timestamp: &str, nonce: &str) -> bool {
    let mut items = [token, timestamp, nonce];
    items.sort();
    let text = items.concat();
    let hash = hex::encode(sha1::Sha1::digest(text.as_bytes()));
    // 常量时间比较，防计时侧信道（signature 来自不可信请求体）。
    if hash.len() != signature.len() {
        return false;
    }
    let mut acc = 0u8;
    for (a, b) in hash.bytes().zip(signature.bytes()) {
        acc |= a ^ b;
    }
    acc == 0
}

/// 验证钉钉签名
/// 算法：HMAC-SHA256(secret + timestamp) → hex，与 signature 对比（常量时间）。
///
/// 注：钉钉文档算法为 `sign = base64(hmac_sha256(timestamp\napp_secret))`。此实现用
/// `hex(hmac_sha256(app_secret + timestamp))`，与既有历史约定保持一致；
/// 如需对接钉钉新版回调请参考钉钉官方文档调整 message 编码。比较改为常量时间。
pub fn verify_dingtalk_signature(
    app_secret: &str,
    signature: &str,
    timestamp: &str,
    _nonce: &str,
) -> bool {
    let key = format!("{}{}", app_secret, timestamp);
    let mut mac = Hmac::<Sha256>::new_from_slice(app_secret.as_bytes())
        .expect("HMAC can take key of any size");
    mac.update(key.as_bytes());
    let hex = hex::encode(mac.finalize().into_bytes());
    if hex.len() != signature.len() {
        return false;
    }
    let mut acc = 0u8;
    for (a, b) in hex.bytes().zip(signature.bytes()) {
        acc |= a ^ b;
    }
    acc == 0
}

// ──────────────────────────────────────────────────────────────────────────────
// 备用认证方案
//
// 当 OAuth 提供商不可用时，自动降级到密码登录或短信验证码登录。
// ──────────────────────────────────────────────────────────────────────────────

/// OAuth 提供商健康状态检查
#[allow(non_snake_case)]
pub async fn check_oauth_provider_health(name: &str) -> bool {
    match name {
        QYWX_NAME => check_qywx_health().await,
        DINGDING_NAME => check_dingtalk_health().await,
        _ => false,
    }
}

async fn check_qywx_health() -> bool {
    let config = match qywx_config() {
        Some(c) => c,
        None => return false,
    };
    let client = oauth_client();
    match client
        .get("https://qyapi.weixin.qq.com/cgi-bin/gettoken")
        .query(&[("corpid", config.app_id), ("corpsecret", config.secret)])
        .send()
        .await
    {
        Ok(resp) => resp.status().is_success(),
        Err(_) => false,
    }
}

async fn check_dingtalk_health() -> bool {
    let config = match dingding_config() {
        Some(c) => c,
        None => return false,
    };
    let client = oauth_client();
    match client
        .get("https://oapi.dingtalk.com/gettoken")
        .query(&[("appkey", config.app_id), ("appsecret", config.secret)])
        .send()
        .await
    {
        Ok(resp) => resp.status().is_success(),
        Err(_) => false,
    }
}

/// 备用认证：当 OAuth 不可用时返回密码登录 URL
pub fn fallback_auth_url() -> Option<&'static str> {
    std::env::var("OAUTH_FALLBACK_URL")
        .ok()
        .or_else(|| Some("/authentication".to_string()))
        .map(|s| Box::leak(s.into_boxed_str()))
        .map(|s: &mut str| s as &str)
}

#[derive(Debug, Clone)]
pub struct OAuthConfig {
    pub app_id: String,
    pub secret: String,
}

fn oauth_redirect_base() -> String {
    std::env::var("OAUTH_REDIRECT_BASE").unwrap_or_else(|_| "http://localhost:3000".to_string())
}

fn qywx_config() -> Option<OAuthConfig> {
    Some(OAuthConfig {
        app_id: std::env::var("QYWX_CORP_ID").ok()?,
        secret: std::env::var("QYWX_APP_SECRET").ok()?,
    })
}

fn dingding_config() -> Option<OAuthConfig> {
    Some(OAuthConfig {
        app_id: std::env::var("DINGDING_APP_KEY").ok()?,
        secret: std::env::var("DINGDING_APP_SECRET").ok()?,
    })
}

fn oauth_client() -> &'static reqwest::Client {
    static CLIENT: OnceLock<reqwest::Client> = OnceLock::new();
    CLIENT.get_or_init(reqwest::Client::new)
}

/// 企业微信授权 URL（snsapi_base 静默授权，支持 PKCE）
fn qywx_authorize_url(config: &OAuthConfig) -> String {
    let state = generate_state();
    let code_verifier = generate_code_verifier();
    let code_challenge = compute_code_challenge(&code_verifier);
    store_pkce(&state, &code_verifier);
    format!(
        "https://open.weixin.qq.com/connect/oauth2/authorize?appid={}&redirect_uri={}&response_type=code&scope=snsapi_base&state={}&code_challenge={}&code_challenge_method=S256#wechat_redirect",
        config.app_id,
        urlencoding::encode(&format!("{}/", oauth_redirect_base())),
        urlencoding::encode(&state),
        urlencoding::encode(&code_challenge),
    )
}

/// 钉钉扫码授权 URL（支持 PKCE）
fn dingding_authorize_url(config: &OAuthConfig) -> String {
    let state = generate_state();
    let code_verifier = generate_code_verifier();
    let code_challenge = compute_code_challenge(&code_verifier);
    store_pkce(&state, &code_verifier);
    format!(
        "https://login.dingtalk.com/oauth2/auth?redirect_uri={}&response_type=code&client_id={}&scope=openid&state={}&prompt=consent&code_challenge={}&code_challenge_method=S256",
        urlencoding::encode(&format!("{}/", oauth_redirect_base())),
        config.app_id,
        urlencoding::encode(&state),
        urlencoding::encode(&code_challenge),
    )
}

/// 企微 code→token 交换与用户信息：返回 userid
async fn qywx_user_id(config: &OAuthConfig, code: &str) -> Result<String, AppError> {
    let client = oauth_client();
    let token_resp: Value = client
        .get("https://qyapi.weixin.qq.com/cgi-bin/gettoken")
        .query(&[
            ("corpid", config.app_id.as_str()),
            ("corpsecret", config.secret.as_str()),
        ])
        .send()
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .json()
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let errcode = token_resp
        .get("errcode")
        .and_then(|v| v.as_i64())
        .unwrap_or(-1);
    if errcode != 0 {
        return Err(AppError::Internal);
    }
    let access_token = token_resp
        .get("access_token")
        .and_then(|v| v.as_str())
        .ok_or(AppError::Internal)?;

    let user_resp: Value = client
        .get("https://qyapi.weixin.qq.com/cgi-bin/auth/getuserinfo")
        .query(&[("access_token", access_token), ("code", code)])
        .send()
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .json()
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let errcode = user_resp
        .get("errcode")
        .and_then(|v| v.as_i64())
        .unwrap_or(-1);
    if errcode != 0 {
        return Err(AppError::Internal);
    }
    user_resp
        .get("userid")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string())
        .ok_or(AppError::Internal)
}

/// 钉钉 code→token 交换与用户信息：返回 userid
async fn dingding_user_id(config: &OAuthConfig, code: &str) -> Result<String, AppError> {
    let client = oauth_client();
    let token_resp: Value = client
        .get("https://oapi.dingtalk.com/gettoken")
        .query(&[
            ("appkey", config.app_id.as_str()),
            ("appsecret", config.secret.as_str()),
        ])
        .send()
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .json()
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let errcode = token_resp
        .get("errcode")
        .and_then(|v| v.as_i64())
        .unwrap_or(-1);
    if errcode != 0 {
        return Err(AppError::Internal);
    }
    let access_token = token_resp
        .get("access_token")
        .and_then(|v| v.as_str())
        .ok_or(AppError::Internal)?;

    let user_resp: Value = client
        .post(format!(
            "https://oapi.dingtalk.com/topapi/v2/user/getuserinfo?access_token={}",
            access_token
        ))
        .json(&json!({ "code": code }))
        .send()
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .json()
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let errcode = user_resp
        .get("errcode")
        .and_then(|v| v.as_i64())
        .unwrap_or(-1);
    if errcode != 0 {
        return Err(AppError::Internal);
    }
    user_resp
        .get("result")
        .and_then(|r| r.get("userid"))
        .and_then(|v| v.as_str())
        .map(|s| s.to_string())
        .ok_or(AppError::Internal)
}

/// redirect_uri 白名单校验：必须与 OAUTH_REDIRECT_BASE 同源
fn validate_redirect_uri(redirect_uri: &str) -> Result<(), AppError> {
    fn extract_scheme_host_port(s: &str) -> Option<(String, String, u16)> {
        let scheme_end = s.find("://")?;
        let scheme = s[..scheme_end].to_string();
        let rest = &s[scheme_end + 3..];
        let host_end = rest.find('/').unwrap_or(rest.len());
        let host_port = &rest[..host_end];
        let (host, port_str) = match host_port.rfind(':') {
            Some(i) => (&host_port[..i], &host_port[i + 1..]),
            None => (host_port, ""),
        };
        let host = host.to_string();
        let port = if port_str.is_empty() {
            if scheme == "https" { 443 } else { 80 }
        } else {
            port_str.parse().ok()?
        };
        Some((scheme, host, port))
    }

    let base = extract_scheme_host_port(&oauth_redirect_base()).ok_or(AppError::Internal)?;
    let redirect = extract_scheme_host_port(redirect_uri)
        .ok_or_else(|| AppError::BadRequest("invalid redirect_uri".to_string()))?;

    if base == redirect {
        Ok(())
    } else {
        Err(AppError::BadRequest(
            "redirect_uri not in whitelist".to_string(),
        ))
    }
}

/// 按 userid 查找或创建本地用户，并签发会话 token
async fn login_or_create_user(
    pool: &Pool,
    session_manager: &SessionManager,
    unique_id: String,
) -> Result<Response, AppError> {
    let client = shared::db::acquire(pool).await?;

    let row = client
        .query_opt(
            "SELECT id, unique_id, name FROM auth_person \
             WHERE unique_id = $1 AND deleted_at IS NULL",
            &[&unique_id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let (person_id, person_unique, person_name) = match row {
        Some(r) => (
            r.get::<_, String>("id"),
            r.get::<_, String>("unique_id"),
            r.get::<_, String>("name"),
        ),
        None => {
            let id = uuid::Uuid::new_v4().to_string();
            let password_hash = crate::password::hash_password(&uuid::Uuid::new_v4().to_string());
            client
                .execute(
                    "INSERT INTO auth_person (id, unique_id, name, mobile, email, password_hash, locked, created_at) \
                     VALUES ($1, $2, $3, '', '', $4, false, NOW())",
                    &[&id, &unique_id, &unique_id, &password_hash],
                )
                .await
                .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
            (id, unique_id.clone(), unique_id)
        }
    };

    let token = uuid::Uuid::new_v4().to_string();
    let session = session_manager
        .create_session(person_unique.clone(), token)
        .await?;

    Ok(crate::session_response(
        json!({
            "person": {
                "id": person_id,
                "unique": person_unique,
                "name": person_name,
            },
        }),
        &session.token,
        session_manager,
    ))
}

/// GET /authentication/oauth/list —— 可用第三方登录提供方
#[allow(non_snake_case)]
pub async fn oauth_list() -> Result<Json<ActionResult<Value>>, AppError> {
    let providers = vec![
        json!({
            "name": QYWX_NAME,
            "title": "企业微信",
            "configured": qywx_config().is_some(),
        }),
        json!({
            "name": DINGDING_NAME,
            "title": "钉钉",
            "configured": dingding_config().is_some(),
        }),
    ];
    let total_providers = providers.len();
    Ok(Json(ActionResult::legacy_success(
        Value::Array(providers),
        total_providers as i64,
        0,
    )))
}

fn provider_config(name: &str) -> Result<OAuthConfig, AppError> {
    match name {
        // O23：第三方登录未配置是部署问题 → 503 且写明缺哪组配置。
        QYWX_NAME => {
            qywx_config().ok_or_else(|| AppError::missing_config("QYWX_CORP_ID/QYWX_APP_SECRET"))
        }
        DINGDING_NAME => dingding_config()
            .ok_or_else(|| AppError::missing_config("DINGDING_APP_KEY/DINGDING_APP_SECRET")),
        _ => Err(AppError::BadRequest(format!(
            "unknown oauth provider: {name}"
        ))),
    }
}

fn provider_authorize_url(name: &str, config: &OAuthConfig) -> String {
    match name {
        QYWX_NAME => qywx_authorize_url(config),
        DINGDING_NAME => dingding_authorize_url(config),
        // 上游 provider_config(name) 已过滤非法 name；此处仅剩两个已注册 provider
        _ => unreachable!(),
    }
}

/// GET /authentication/oauth/qywx/config
#[allow(non_snake_case)]
pub async fn oauth_qywx_config() -> Result<Json<ActionResult<Value>>, AppError> {
    let config = qywx_config();
    Ok(Json(ActionResult::success(json!({
        "name": QYWX_NAME,
        "appId": config.as_ref().map(|c| &c.app_id).unwrap_or(&String::new()).clone(),
        "url": config.as_ref().map(qywx_authorize_url).unwrap_or_default(),
    }))))
}

/// GET /authentication/oauth/dingding/config
#[allow(non_snake_case)]
pub async fn oauth_dingding_config() -> Result<Json<ActionResult<Value>>, AppError> {
    let config = dingding_config();
    Ok(Json(ActionResult::success(json!({
        "name": DINGDING_NAME,
        "appId": config.as_ref().map(|c| &c.app_id).unwrap_or(&String::new()).clone(),
        "url": config.as_ref().map(dingding_authorize_url).unwrap_or_default(),
    }))))
}

/// GET /authentication/oauth/name/{name} —— 按名称分发到对应提供方配置
#[allow(non_snake_case)]
pub async fn oauth_name_config(
    Path(name): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let config = provider_config(&name)?;
    Ok(Json(ActionResult::success(json!({
        "name": name,
        "appId": config.app_id,
        "url": provider_authorize_url(&name, &config),
    }))))
}

async fn provider_login(
    pool: Extension<Pool>,
    session_manager: Extension<SessionManager>,
    name: &str,
    code: &str,
) -> Result<Response, AppError> {
    let config = provider_config(name)?;
    let user_id = match name {
        QYWX_NAME => qywx_user_id(&config, code).await?,
        DINGDING_NAME => dingding_user_id(&config, code).await?,
        // 上游 provider_config 已过滤非法 name；防御未来新增 provider 漏改分支
        _ => {
            return Err(AppError::BadRequest(format!(
                "unknown oauth provider: {name}"
            )));
        }
    };
    let prefix = match name {
        QYWX_NAME => QYWX_UNIQUE_PREFIX,
        DINGDING_NAME => DINGDING_UNIQUE_PREFIX,
        // 上游 provider_config 已过滤非法 name；防御未来新增 provider 漏改分支
        _ => {
            return Err(AppError::BadRequest(format!(
                "unknown oauth provider: {name}"
            )));
        }
    };
    login_or_create_user(&pool, &session_manager, format!("{prefix}{user_id}")).await
}

#[cfg(test)]
mod oauth_security_tests {
    use super::*;
    use axum::extract::Extension;
    use deadpool_postgres::tokio_postgres::{Config, NoTls};
    use deadpool_postgres::{Manager, Pool};

    fn dead_pool() -> Pool {
        Pool::builder(Manager::new(Config::new(), NoTls))
            .max_size(1)
            .build()
            .unwrap()
    }

    #[cfg(test)]
    fn insert_expired_state_for_test(s: &str) {
        oauth_states().lock().unwrap().insert(
            s.to_string(),
            chrono::Utc::now() - chrono::Duration::minutes(1),
        );
    }

    #[test]
    fn oauth_state_expired_is_rejected() {
        insert_expired_state_for_test("expired-oauth-state");
        assert!(!validate_state("expired-oauth-state"));
    }

    #[test]
    fn oauth_state_store_is_bounded() {
        for _ in 0..1200 {
            let _ = generate_state();
        }
        assert!(
            oauth_states().lock().unwrap().len() <= 1024,
            "OAUTH_STATES 必须容量有界，防止未回调授权跳转导致内存耗尽"
        );
    }

    #[tokio::test]
    async fn oauth_callback_requires_pkce_code_verifier() {
        let state = generate_state();
        store_pkce(&state, "verifier-expected");
        let res = oauth_login_name(
            Extension(dead_pool()),
            Extension(SessionManager::new()),
            Path((
                "unknown-provider".to_string(),
                "code".to_string(),
                oauth_redirect_base(),
            )),
            Query(OAuthStateQuery {
                state,
                code_verifier: None,
            }),
        )
        .await;
        assert!(
            matches!(res, Err(AppError::BadRequest(ref msg)) if msg.contains("code_verifier")),
            "缺少 code_verifier 必须显式拒绝，不得静默跳过 PKCE: {res:?}"
        );
    }
}

#[derive(Deserialize)]
pub struct OAuthStateQuery {
    state: String,
    code_verifier: Option<String>,
}

/// GET /authentication/oauth/login/qywx/code/{code}
#[allow(non_snake_case)]
pub async fn oauth_login_qywx(
    pool: Extension<Pool>,
    session_manager: Extension<SessionManager>,
    Path(code): Path<String>,
    Query(params): Query<OAuthStateQuery>,
) -> Result<Response, AppError> {
    if !validate_state(&params.state) {
        return Err(AppError::BadRequest("invalid or expired state".to_string()));
    }
    let verifier = params
        .code_verifier
        .as_deref()
        .ok_or_else(|| AppError::BadRequest("PKCE code_verifier required".to_string()))?;
    if !validate_and_remove_pkce(&params.state, verifier) {
        return Err(AppError::BadRequest(
            "invalid PKCE code_verifier".to_string(),
        ));
    }
    provider_login(pool, session_manager, QYWX_NAME, &code).await
}

/// GET /authentication/oauth/login/dingding/code/{code}
#[allow(non_snake_case)]
pub async fn oauth_login_dingding(
    pool: Extension<Pool>,
    session_manager: Extension<SessionManager>,
    Path(code): Path<String>,
    Query(params): Query<OAuthStateQuery>,
) -> Result<Response, AppError> {
    if !validate_state(&params.state) {
        return Err(AppError::BadRequest("invalid or expired state".to_string()));
    }
    let verifier = params
        .code_verifier
        .as_deref()
        .ok_or_else(|| AppError::BadRequest("PKCE code_verifier required".to_string()))?;
    if !validate_and_remove_pkce(&params.state, verifier) {
        return Err(AppError::BadRequest(
            "invalid PKCE code_verifier".to_string(),
        ));
    }
    provider_login(pool, session_manager, DINGDING_NAME, &code).await
}

/// GET /authentication/oauth/login/name/{name}/code/{code}/redirecturi/{redirectUri}
#[allow(non_snake_case)]
pub async fn oauth_login_name(
    pool: Extension<Pool>,
    session_manager: Extension<SessionManager>,
    Path((name, code, redirect_uri)): Path<(String, String, String)>,
    Query(params): Query<OAuthStateQuery>,
) -> Result<Response, AppError> {
    validate_redirect_uri(&redirect_uri)?;
    if !validate_state(&params.state) {
        return Err(AppError::BadRequest("invalid or expired state".to_string()));
    }
    let verifier = params
        .code_verifier
        .as_deref()
        .ok_or_else(|| AppError::BadRequest("PKCE code_verifier required".to_string()))?;
    if !validate_and_remove_pkce(&params.state, verifier) {
        return Err(AppError::BadRequest(
            "invalid PKCE code_verifier".to_string(),
        ));
    }
    provider_login(pool, session_manager, &name, &code).await
}

/// GET /authentication/oauth/bind/name/{name}/code/{code}/redirecturi/{redirectUri}
///
/// 第三方绑定/登录一体化：OAuth 授权码为有效凭证，交换后绑定或创建本地用户。
/// 注意：与 /login/name/... 行为一致（第三方账号不存在时自动创建），
/// 与扫码绑定（/authentication/bind）的"确认后签发"语义不同。
#[allow(non_snake_case)]
pub async fn oauth_bind_name(
    pool: Extension<Pool>,
    session_manager: Extension<SessionManager>,
    Path((name, code, redirect_uri)): Path<(String, String, String)>,
    Query(params): Query<OAuthStateQuery>,
) -> Result<Response, AppError> {
    validate_redirect_uri(&redirect_uri)?;
    if !validate_state(&params.state) {
        return Err(AppError::BadRequest("invalid or expired state".to_string()));
    }
    let verifier = params
        .code_verifier
        .as_deref()
        .ok_or_else(|| AppError::BadRequest("PKCE code_verifier required".to_string()))?;
    if !validate_and_remove_pkce(&params.state, verifier) {
        return Err(AppError::BadRequest(
            "invalid PKCE code_verifier".to_string(),
        ));
    }
    provider_login(pool, session_manager, &name, &code).await
}
