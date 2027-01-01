// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

use axum::response::{IntoResponse, Response};
use axum::{
    Json, Router,
    extract::Extension,
    extract::Path,
    http::HeaderMap,
    routing::{get, post},
};
use deadpool_postgres::Pool;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use shared::error::AppError;
use shared::middleware::extract_token_from_headers;
use shared::response::ActionResult;
use shared::session::SessionManager;
use std::sync::OnceLock;
use tokio::sync::mpsc;

// ──────────────────────────────────────────────────────────────────────────────
// 模板消息异步发送队列（plan002 U7a）
//
// handler 将发送任务入队后立即返回受理结果；后台 worker 串行消费并调用
// 微信 API。worker 未启动时 enqueue 返回 false，调用方降级为同步发送。
// v1 简化：失败仅记日志，不做重试/持久化。

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TemplateMessageTask {
    pub touser: String,
    pub template_id: String,
    pub content: String,
}

/// 微信模板消息的投递结果（业务层，不是传输层）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TemplateSendOutcome {
    pub errcode: i64,
    pub errmsg: String,
    pub msgid: Option<String>,
}

impl TemplateSendOutcome {
    /// 显式 `errcode == 0` 才算成功。模板发送的成功响应必定带 errcode，
    /// 缺字段按失败处理（-1），避免把畸形响应当成已投递。
    pub fn success(&self) -> bool {
        self.errcode == 0
    }
}

/// 把微信模板发送响应解析为投递结果。
pub fn interpret_template_send_response(resp: &Value) -> TemplateSendOutcome {
    let errcode = resp.get("errcode").and_then(|v| v.as_i64()).unwrap_or(-1);
    let errmsg = resp
        .get("errmsg")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let msgid = resp
        .get("msgid")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .map(|s| s.to_string());
    TemplateSendOutcome {
        errcode,
        errmsg,
        msgid,
    }
}

const TEMPLATE_QUEUE_CAPACITY: usize = 1024;

static TEMPLATE_QUEUE: OnceLock<mpsc::Sender<TemplateMessageTask>> = OnceLock::new();
static QUEUE_WORKER_STARTED: OnceLock<()> = OnceLock::new();

/// 入队一条模板消息发送任务。队列满或 worker 未启动时返回 false。
pub fn enqueue_template_message(task: TemplateMessageTask) -> bool {
    enqueue_template_message_with(TEMPLATE_QUEUE.get(), task)
}

/// 可注入队列的入队实现：None 代表 worker 未启动，供降级契约确定性断言。
fn enqueue_template_message_with(
    queue: Option<&mpsc::Sender<TemplateMessageTask>>,
    task: TemplateMessageTask,
) -> bool {
    match queue {
        Some(tx) => tx.try_send(task).is_ok(),
        None => false,
    }
}

/// 启动后台发送 worker（幂等：重复调用只启动一次）。
pub fn spawn_template_queue_worker() {
    let _ = QUEUE_WORKER_STARTED.set(());
    let (tx, mut rx) = mpsc::channel(TEMPLATE_QUEUE_CAPACITY);
    if TEMPLATE_QUEUE.set(tx).is_err() {
        // 已被其他调用方初始化：不重复 spawn
        return;
    }
    tokio::spawn(async move {
        while let Some(task) = rx.recv().await {
            match send_template_message(&task).await {
                Ok(outcome) if outcome.success() => tracing::info!(
                    touser = %task.touser,
                    template_id = %task.template_id,
                    errcode = outcome.errcode,
                    errmsg = %outcome.errmsg,
                    msgid = outcome.msgid.as_deref().unwrap_or(""),
                    success = true,
                    "wechat template message delivered"
                ),
                Ok(outcome) => tracing::warn!(
                    touser = %task.touser,
                    template_id = %task.template_id,
                    errcode = outcome.errcode,
                    errmsg = %outcome.errmsg,
                    success = false,
                    "wechat template message rejected"
                ),
                Err(e) => tracing::warn!(
                    touser = %task.touser,
                    template_id = %task.template_id,
                    success = false,
                    error = %e,
                    "wechat template message transport failure"
                ),
            }
        }
    });
}

/// 队列 worker 与同步降级路径共用的发送实现。
///
/// 返回微信侧投递结果：传输/解码失败 → Err；微信业务失败（errcode≠0）→ Ok(outcome)，
/// 由调用方决定如何对外表达。
async fn send_template_message(task: &TemplateMessageTask) -> Result<TemplateSendOutcome, String> {
    let access_token = mpweixin_access_token()
        .await
        .map_err(|e| format!("access_token: {e}"))?;
    let client = mpweixin_client();
    let send_resp: Value = client
        .post(format!(
            "{}/cgi-bin/message/wxopen/template/send?access_token={}",
            mpweixin_api_base(),
            access_token
        ))
        .json(&serde_json::json!({
            "touser": task.touser,
            "template_id": task.template_id,
            "content": task.content,
        }))
        .send()
        .await
        .map_err(|e| format!("http: {e}"))?
        .json()
        .await
        .map_err(|e| format!("decode: {e}"))?;
    Ok(interpret_template_send_response(&send_resp))
}

// ──────────────────────────────────────────────────────────────────────────────
// mpweixin — 微信小程序 OAuth 登录
//
// 配置经环境变量注入（小程序 AppId/AppSecret 不落代码）：
//   MPWEXIN_APP_ID / MPWEXIN_APP_SECRET
//
// 流程：小程序端调用 wx.login() 获取临时 code →
// 前端携带 code 请求后端 login 端点 → 后端 code→openid 交换（真实 HTTP 调用）→
// 按 unique_id = 'mpwx_{openid}' 绑定或创建本地用户 → 签发会话 token。
//
// 绑定关系采用 unique_id 约定前缀：mpwx_{openid}。
// ──────────────────────────────────────────────────────────────────────────────

const MPWEXIN_UNIQUE_PREFIX: &str = "mpwx_";

static MPWEXIN_CLIENT: OnceLock<reqwest::Client> = OnceLock::new();

fn mpweixin_client() -> &'static reqwest::Client {
    MPWEXIN_CLIENT.get_or_init(reqwest::Client::new)
}

/// 微信 API 根地址。默认官方地址；可用 `MPWEXIN_API_BASE` 指向自建代理或测试桩。
fn mpweixin_api_base() -> String {
    std::env::var("MPWEXIN_API_BASE")
        .unwrap_or_else(|_| "https://api.weixin.qq.com".to_string())
        .trim_end_matches('/')
        .to_string()
}

fn mpweixin_config() -> Result<(String, String), AppError> {
    // O23：缺配置 → 503 并写明缺哪一项。
    let app_id =
        std::env::var("MPWEXIN_APP_ID").map_err(|_| AppError::missing_config("MPWEXIN_APP_ID"))?;
    let app_secret = std::env::var("MPWEXIN_APP_SECRET")
        .map_err(|_| AppError::missing_config("MPWEXIN_APP_SECRET"))?;
    Ok((app_id, app_secret))
}

/// 读取微信响应里的 errcode。**缺省不是失败**：`cgi-bin/token` 与
/// `sns/oauth2/access_token` 的成功响应都不带 `errcode`，只有出错时才带。
fn wechat_errcode(resp: &Value) -> Option<i64> {
    resp.get("errcode").and_then(|v| v.as_i64())
}

/// 微信业务失败（显式 errcode≠0）→ Err，带上 errcode/errmsg 便于定位。
fn ensure_wechat_ok(resp: &Value, context: &str) -> Result<(), AppError> {
    match wechat_errcode(resp) {
        Some(code) if code != 0 => {
            let errmsg = resp.get("errmsg").and_then(|v| v.as_str()).unwrap_or("");
            Err(AppError::internal_with_source(
                concat!(file!(), ":", line!()),
                format!("{context} errcode={code} errmsg={errmsg}"),
            ))
        }
        _ => Ok(()),
    }
}

/// 微信 code→openid 交换
async fn mpweixin_openid(code: &str) -> Result<String, AppError> {
    let (app_id, app_secret) = mpweixin_config()?;
    let client = mpweixin_client();
    let resp: Value = client
        .get(format!("{}/sns/oauth2/access_token", mpweixin_api_base()))
        .query(&[
            ("appid", app_id.as_str()),
            ("secret", app_secret.as_str()),
            ("code", code),
            ("grant_type", "authorization_code"),
        ])
        .send()
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .json()
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    ensure_wechat_ok(&resp, "wechat oauth access_token")?;
    resp.get("openid")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string())
        .ok_or_else(|| {
            AppError::internal_with_source(
                concat!(file!(), ":", line!()),
                "wechat oauth access_token response missing openid",
            )
        })
}

/// 获取微信 access_token（带缓存）
static WECHAT_ACCESS_TOKEN: OnceLock<std::sync::Mutex<(String, std::time::Instant)>> =
    std::sync::OnceLock::new();

fn wechat_token_cache() -> &'static std::sync::Mutex<(String, std::time::Instant)> {
    WECHAT_ACCESS_TOKEN.get_or_init(|| {
        std::sync::Mutex::new((
            String::new(),
            std::time::Instant::now() - std::time::Duration::from_secs(7000),
        ))
    })
}

async fn mpweixin_access_token() -> Result<String, AppError> {
    let cache = wechat_token_cache();
    {
        let guard = cache.lock().unwrap();
        let (token, issued_at) = &*guard;
        if !token.is_empty() && issued_at.elapsed() < std::time::Duration::from_secs(7000) {
            return Ok(token.clone());
        }
    }

    let (app_id, app_secret) = mpweixin_config()?;
    let client = mpweixin_client();
    let resp: Value = client
        .get(format!("{}/cgi-bin/token", mpweixin_api_base()))
        .query(&[
            ("grant_type", "client_credential"),
            ("appid", app_id.as_str()),
            ("secret", app_secret.as_str()),
        ])
        .send()
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .json()
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    ensure_wechat_ok(&resp, "wechat cgi-bin/token")?;

    let token = resp
        .get("access_token")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string())
        .ok_or_else(|| {
            AppError::internal_with_source(
                concat!(file!(), ":", line!()),
                "wechat cgi-bin/token response missing access_token",
            )
        })?;

    {
        let mut guard = cache.lock().unwrap();
        *guard = (token.clone(), std::time::Instant::now());
    }

    Ok(token)
}

/// 按 openid 查找或创建本地用户，并签发会话
async fn mpweixin_login_or_create(
    pool: &Pool,
    session_manager: &SessionManager,
    openid: &str,
) -> Result<(Value, Option<String>), AppError> {
    let client = shared::db::acquire(pool).await?;

    let unique_id = format!("{MPWEXIN_UNIQUE_PREFIX}{openid}");

    let row = client
        .query_opt(
            "SELECT id, unique_id, name, mobile, email FROM auth_person \
             WHERE unique_id = $1 AND deleted_at IS NULL",
            &[&unique_id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(r) => {
            let person_id: String = r.get("id");
            let person_unique: String = r.get("unique_id");
            let person_name: String = r.get("name");
            let person_mobile: Option<String> = r.get("mobile");
            let person_email: Option<String> = r.get("email");

            let token = uuid::Uuid::new_v4().to_string();
            session_manager
                .create_session(person_unique.clone(), token.clone())
                .await?;

            Ok((
                serde_json::json!({
                    "person": {
                        "id": person_id,
                        "unique": person_unique,
                        "name": person_name,
                        "mobile": person_mobile.unwrap_or_default(),
                        "email": person_email.unwrap_or_default(),
                    },
                }),
                Some(token),
            ))
        }
        None => Ok((
            serde_json::json!({
                "unbind": true,
                "mpwxopenId": openid,
            }),
            None,
        )),
    }
}

/// GET /mpweixin/login/code/{code} —— 微信小程序 code 登录
pub async fn mpweixin_login(
    pool: Extension<Pool>,
    session_manager: Extension<SessionManager>,
    Path(code): Path<String>,
) -> Result<Response, AppError> {
    if code.is_empty() {
        return Ok(Json(ActionResult::<Value>::error("code is required")).into_response());
    }
    let openid = mpweixin_openid(&code).await?;
    let (result, session_token) =
        mpweixin_login_or_create(&pool, &session_manager, &openid).await?;
    match session_token {
        Some(token) => Ok(crate::session_response(result, &token, &session_manager)),
        None => Ok(Json(ActionResult::success(result)).into_response()),
    }
}

/// GET /mpweixin/bind/code/{code} —— 绑定 openid 到当前登录用户
pub async fn mpweixin_bind_code(
    pool: Extension<Pool>,
    session_manager: Extension<SessionManager>,
    headers: HeaderMap,
    Path(code): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let token = extract_token_from_headers(&headers).ok_or(AppError::Unauthorized)?;
    let session = session_manager
        .validate_session(&token)
        .await
        .ok_or(AppError::Unauthorized)?;

    let openid = mpweixin_openid(&code).await?;

    let client = shared::db::acquire(&pool).await?;
    client
        .execute(
            "UPDATE auth_person SET mpwxopenId = $1 WHERE unique_id = $2 AND deleted_at IS NULL",
            &[&openid, &session.person_unique],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    Ok(Json(ActionResult::success(
        serde_json::json!({ "value": true }),
    )))
}

/// GET /mpweixin/bind/openid/{openid} —— 直接绑定 openid 到当前用户
pub async fn mpweixin_bind_openid(
    pool: Extension<Pool>,
    session_manager: Extension<SessionManager>,
    headers: HeaderMap,
    Path(openid): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let token = extract_token_from_headers(&headers).ok_or(AppError::Unauthorized)?;
    let session = session_manager
        .validate_session(&token)
        .await
        .ok_or(AppError::Unauthorized)?;

    if openid.is_empty() {
        return Ok(Json(ActionResult::error("openid is required")));
    }

    let client = shared::db::acquire(&pool).await?;
    let affected = client
        .execute(
            "UPDATE auth_person SET mpwxopenId = $1 WHERE unique_id = $2 AND deleted_at IS NULL",
            &[&openid, &session.person_unique],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    if affected == 0 {
        return Ok(Json(ActionResult::error("user not found")));
    }

    Ok(Json(ActionResult::success(
        serde_json::json!({ "value": true }),
    )))
}

/// POST /mpweixin/menu/test/send/to/{person} —— 管理员测试发送模板消息
pub async fn mpweixin_test_send(
    pool: Extension<Pool>,
    session_manager: Extension<SessionManager>,
    headers: HeaderMap,
    Path(person): Path<String>,
    Json(req): Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let token = extract_token_from_headers(&headers).ok_or(AppError::Unauthorized)?;
    let session = session_manager
        .validate_session(&token)
        .await
        .ok_or(AppError::Unauthorized)?;

    if !shared::middleware::is_admin(&pool, &session.person_unique).await {
        return Ok(Json(ActionResult::error("forbidden")));
    }

    if person.is_empty() {
        return Ok(Json(ActionResult::error("person is required")));
    }

    let template_id = req
        .get("template_id")
        .and_then(|v| v.as_str())
        .ok_or_else(|| AppError::BadRequest("template_id is required".to_string()))?;

    let content = req
        .get("content")
        .and_then(|v| v.as_str())
        .ok_or_else(|| AppError::BadRequest("content is required".to_string()))?;

    // 异步队列优先：worker 已启动且入队成功时立即受理返回
    let task = TemplateMessageTask {
        touser: person.clone(),
        template_id: template_id.to_string(),
        content: content.to_string(),
    };
    if QUEUE_WORKER_STARTED.get().is_some() && enqueue_template_message(task.clone()) {
        return Ok(Json(ActionResult::success(serde_json::json!({
            "accepted": true,
            "queued": true,
        }))));
    }

    let outcome = send_template_message(&task)
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    if !outcome.success() {
        let errmsg = if outcome.errmsg.is_empty() {
            "unknown error"
        } else {
            outcome.errmsg.as_str()
        };
        tracing::warn!(
            touser = %task.touser,
            template_id = %task.template_id,
            errcode = outcome.errcode,
            errmsg = %errmsg,
            success = false,
            source = "sync",
            "wechat template message rejected"
        );
        return Ok(Json(ActionResult::error(format!(
            "WeChat template send failed: {}",
            errmsg
        ))));
    }

    tracing::info!(
        touser = %task.touser,
        template_id = %task.template_id,
        errcode = outcome.errcode,
        errmsg = %outcome.errmsg,
        msgid = outcome.msgid.as_deref().unwrap_or(""),
        success = true,
        source = "sync",
        "wechat template message delivered"
    );
    Ok(Json(ActionResult::success(serde_json::json!({
        "sent": true,
        "accepted": false,
        "msgid": outcome.msgid.unwrap_or_default(),
    }))))
}

pub fn router() -> Router {
    // 在运行时上下文内启动异步发送 worker（测试等无运行时场景自动跳过）
    if tokio::runtime::Handle::try_current().is_ok() {
        spawn_template_queue_worker();
    }
    Router::new()
        .route("/mpweixin/login/code/{code}", get(mpweixin_login))
        .route("/mpweixin/bind/code/{code}", get(mpweixin_bind_code))
        .route("/mpweixin/bind/openid/{openid}", get(mpweixin_bind_openid))
        .route(
            "/mpweixin/menu/test/send/to/{person}",
            post(mpweixin_test_send),
        )
}

#[cfg(test)]
mod delivery_outcome_tests {
    use super::*;

    #[test]
    fn template_send_response_maps_to_delivery_outcome() {
        let cases: Vec<(&str, Value, bool, i64, Option<&str>)> = vec![
            (
                "成功且带 msgid",
                serde_json::json!({"errcode": 0, "errmsg": "ok", "msgid": "m-1"}),
                true,
                0,
                Some("m-1"),
            ),
            (
                "业务拒绝",
                serde_json::json!({"errcode": 40001, "errmsg": "invalid credential"}),
                false,
                40001,
                None,
            ),
            (
                "缺少 errcode 视为失败",
                serde_json::json!({"errmsg": "ok"}),
                false,
                -1,
                None,
            ),
            (
                "成功但 msgid 为空串",
                serde_json::json!({"errcode": 0, "msgid": ""}),
                true,
                0,
                None,
            ),
            (
                "成功且无 msgid 字段",
                serde_json::json!({"errcode": 0}),
                true,
                0,
                None,
            ),
        ];
        assert!(cases.len() >= 5, "投递结果判据用例不得少于 5 条");

        for (name, resp, expect_success, expect_errcode, expect_msgid) in cases {
            let outcome = interpret_template_send_response(&resp);
            assert_eq!(
                outcome.success(),
                expect_success,
                "用例「{name}」success 判定不符"
            );
            assert_eq!(
                outcome.errcode, expect_errcode,
                "用例「{name}」errcode 不符"
            );
            assert_eq!(
                outcome.msgid.as_deref(),
                expect_msgid,
                "用例「{name}」msgid 不符"
            );
        }
    }
}

#[cfg(test)]
mod wechat_errcode_tests {
    use super::*;

    #[test]
    fn errcode_absent_means_success_and_explicit_failure_keeps_cause() {
        let cases: Vec<(&str, Value, bool)> = vec![
            (
                "token 成功响应不带 errcode（真实微信契约）",
                serde_json::json!({"access_token": "t", "expires_in": 7200}),
                true,
            ),
            (
                "oauth 成功响应不带 errcode 但带 openid",
                serde_json::json!({"access_token": "t", "openid": "o-1"}),
                true,
            ),
            (
                "显式 errcode=0",
                serde_json::json!({"errcode": 0, "errmsg": "ok"}),
                true,
            ),
            (
                "显式业务失败",
                serde_json::json!({"errcode": 40001, "errmsg": "invalid credential"}),
                false,
            ),
            (
                "errcode 类型异常（非整数）按缺省处理",
                serde_json::json!({"errcode": "40001"}),
                true,
            ),
        ];
        assert!(cases.len() >= 4, "errcode 判据用例不得少于 4 条");

        for (name, resp, expect_ok) in cases {
            let result = ensure_wechat_ok(&resp, "probe");
            assert_eq!(result.is_ok(), expect_ok, "用例「{name}」判定不符");
        }

        let err = ensure_wechat_ok(
            &serde_json::json!({"errcode": 40001, "errmsg": "invalid credential"}),
            "probe",
        )
        .unwrap_err();
        match err {
            AppError::InternalWithSource { cause, .. } => {
                assert!(cause.contains("errcode=40001"), "缺少 errcode：{cause}");
                assert!(cause.contains("invalid credential"), "缺少 errmsg：{cause}");
            }
            other => panic!("期望 InternalWithSource，实际 {other:?}"),
        }
    }

    #[test]
    fn wechat_errcode_distinguishes_absent_from_zero() {
        assert_eq!(
            wechat_errcode(&serde_json::json!({"access_token": "t"})),
            None
        );
        assert_eq!(wechat_errcode(&serde_json::json!({"errcode": 0})), Some(0));
        assert_eq!(
            wechat_errcode(&serde_json::json!({"errcode": 40001})),
            Some(40001)
        );
    }
}

#[cfg(test)]
mod queue_tests {
    use super::*;

    #[test]
    fn test_enqueue_before_worker_start_returns_false() {
        // worker 未启动（队列为 None）时入队必须失败，
        // 调用方据此降级为同步发送——这是降级契约的核心。
        let task = TemplateMessageTask {
            touser: "user-1".into(),
            template_id: "tpl-1".into(),
            content: "hello".into(),
        };
        assert!(!enqueue_template_message_with(None, task));
        let (tx, _rx) = mpsc::channel(1);
        assert!(enqueue_template_message_with(
            Some(&tx),
            TemplateMessageTask {
                touser: "user-2".into(),
                template_id: "tpl-2".into(),
                content: "world".into(),
            }
        ));
    }

    #[tokio::test]
    async fn test_enqueue_after_worker_start_succeeds() {
        spawn_template_queue_worker();
        let task = TemplateMessageTask {
            touser: "user-2".into(),
            template_id: "tpl-2".into(),
            content: "world".into(),
        };
        assert!(enqueue_template_message(task));
    }

    #[test]
    fn test_task_serialization_roundtrip() {
        let task = TemplateMessageTask {
            touser: "u".into(),
            template_id: "t".into(),
            content: "c".into(),
        };
        let v = serde_json::to_value(&task).unwrap();
        assert_eq!(v["touser"], "u");
        let back: TemplateMessageTask = serde_json::from_value(v).unwrap();
        assert_eq!(back.content, "c");
    }
}
