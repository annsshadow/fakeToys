// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

use axum::{Json, extract::Extension, http::HeaderMap};
use chrono::Utc;
use serde_json::Value;
use shared::error::AppError;
use shared::middleware::extract_token_from_headers;
use shared::response::ActionResult;
use shared::session::SessionManager;

/// POST /authentication/safe/logout —— 安全注销
///
/// 使当前用户所有 session 全部过期（批量注销）。
/// 从 Authorization header 提取 token，验证后批量移除该用户所有会话。
/// 同时写入 TokenThreshold 实体记录当前时间戳，用于多实例场景下的 token 失效广播。
pub async fn safe_logout(
    pool: Extension<deadpool_postgres::Pool>,
    session_manager: Extension<SessionManager>,
    headers: HeaderMap,
    Json(_payload): Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let token = extract_token_from_headers(&headers).ok_or(AppError::Unauthorized)?;

    let session = session_manager
        .validate_session(&token)
        .await
        .ok_or(AppError::Unauthorized)?;

    // 写入 TokenThreshold 记录当前时间戳。threshold_time/created_at 列是
    // TIMESTAMP（迁移 017）：此前按字符串绑定，tokio-postgres 报 WrongType
    // 且 `let _ =` 把错误吞掉——「全端登出使旧 token 失效」从未真正生效。
    // t951：写入失败必须上报（多实例失效广播依赖这一行），不能再返回成功。
    let now = Utc::now().naive_utc();
    let client = shared::db::acquire(&pool).await?;
    client
        .execute(
            "INSERT INTO auth_token_threshold (person_unique, threshold_time, created_at) \
             VALUES ($1, $2, $3) \
             ON CONFLICT (person_unique) DO UPDATE SET threshold_time = $2, updated_at = $3",
            &[&session.person_unique, &now, &now],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    // 移除该用户所有 session
    session_manager
        .remove_sessions_by_person(&session.person_unique)
        .await;

    // 多实例广播：通知所有实例使早于阈值的 session 失效
    session_manager
        .broadcast_logout(&session.person_unique)
        .await;

    Ok(Json(ActionResult::success(serde_json::json!({
        "message": "all sessions invalidated"
    }))))
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::extract::Extension;
    use axum::http::{HeaderMap, header};
    use serde_json::json;

    /// 连接参数可覆盖的连接池：用 `-c search_path=pg_catalog` 让业务表不可见，
    /// 从而在连接可用的前提下制造 execute 失败（区别于不可达的失败池）。
    fn pool_with_options(options: &str) -> deadpool_postgres::Pool {
        let url = std::env::var("TEST_DATABASE_URL")
            .or_else(|_| std::env::var("DATABASE_URL"))
            .unwrap_or_else(|_| "postgres://postgres:postgres@localhost:5432/postgres".into());
        let mut cfg = url
            .parse::<deadpool_postgres::tokio_postgres::Config>()
            .expect("DATABASE_URL 解析失败");
        cfg.options(options);
        let mgr = deadpool_postgres::Manager::new(cfg, deadpool_postgres::tokio_postgres::NoTls);
        deadpool_postgres::Pool::builder(mgr)
            .max_size(1)
            .build()
            .unwrap()
    }

    /// t951：TokenThreshold 写入失败必须向上传播（多实例失效广播依赖这一行）。
    /// 修前 `let _ =` 会静默吞掉并返回「all sessions invalidated」。
    #[tokio::test]
    async fn safe_logout_propagates_threshold_write_failure() {
        let pool = pool_with_options("-c search_path=pg_catalog");
        if pool.get().await.is_err() {
            eprintln!(
                "skipping safe_logout_propagates_threshold_write_failure: DATABASE_URL not reachable"
            );
            return;
        }

        let session_manager = SessionManager::new();
        session_manager
            .create_session("t951-person".to_string(), "t951-token".to_string())
            .await
            .unwrap();

        let mut headers = HeaderMap::new();
        headers.insert(header::AUTHORIZATION, "Bearer t951-token".parse().unwrap());

        let result = safe_logout(
            Extension(pool),
            Extension(session_manager),
            headers,
            Json(json!({})),
        )
        .await;

        assert!(
            result.is_err(),
            "TokenThreshold 写入失败必须向上传播，而不是返回 all sessions invalidated"
        );
    }
}
