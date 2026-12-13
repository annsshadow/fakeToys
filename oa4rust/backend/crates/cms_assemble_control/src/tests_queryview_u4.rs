// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! queryview u4 端点测试。
//!
//! 三层（与 tests_u2.rs 同构）：
//!   1. 路由可达性：mock_pool 无法建连，无会话请求命中路由后应先被会话门拦住 → 401，
//!      断言 401 即证明路由已注册且动词正确（≠404/405）。
//!   2. 参数校验与门禁单元：分页越界、非对象请求体、超长 flag 在访问 DB 前 → 400；
//!      u4_require_owner 的本人/admin/越权/无归属语义用 mock pool 直接验证。
//!   3. 真库端到端：is_db_available 守卫，验证 属主 200 / 非属主 403 / execute 命中 /
//!      列表可见性，并在断言前清理夹具。

#[cfg(test)]
mod queryview_u4_tests {
    use crate::queryview_u4::{
        u4_body_object, u4_body_opt_i64, u4_body_opt_str, u4_require_owner, u4_require_session,
        u4_segment,
    };
    use axum::body::Body;
    use axum::extract::Extension;
    use axum::http::{Request, StatusCode};
    use serde_json::{json, Value};
    use shared::error::AppError;
    use shared::session::Session;
    use shared::testing::{is_db_available, mock_pool, test_pool};
    use tower::util::ServiceExt;

    fn session(person: &str) -> Session {
        let now = chrono::Utc::now().naive_utc();
        Session {
            token: format!("qvu4-token-{person}"),
            person_unique: person.to_string(),
            created_at: now,
            expires_at: now + chrono::Duration::hours(2),
        }
    }

    async fn request_json(
        app: axum::Router,
        method: &str,
        uri: &str,
        body: Option<Value>,
        session: Option<Session>,
    ) -> (StatusCode, Option<Value>) {
        let mut builder = Request::builder().method(method).uri(uri);
        if body.is_some() {
            builder = builder.header("content-type", "application/json");
        }
        if let Some(s) = session {
            builder = builder.extension(s);
        }
        let req = match body {
            Some(v) => builder.body(Body::from(v.to_string())).unwrap(),
            None => builder.body(Body::empty()).unwrap(),
        };
        let resp = app.oneshot(req).await.unwrap();
        let status = resp.status();
        let bytes = axum::body::to_bytes(resp.into_body(), usize::MAX)
            .await
            .unwrap();
        let value = if bytes.is_empty() {
            None
        } else {
            serde_json::from_slice(&bytes).ok()
        };
        (status, value)
    }

    /// 前端 queryViewApi / mobile queryviewApi 消费的 19 条新增路径。
    fn routes() -> Vec<(&'static str, &'static str, Option<Value>)> {
        vec![
            ("GET", "/queryview/list", None),
            ("GET", "/queryview/list/flag-1", None),
            ("GET", "/queryview/view/list/query/all", None),
            ("POST", "/queryview/view/list/paging/1/20", Some(json!({}))),
            ("GET", "/queryview/view/view-1", None),
            ("GET", "/queryview/flag/view-1", None),
            ("GET", "/queryview/execute/view-1/id-1", None),
            ("GET", "/queryview/execute/v2/view-1/id-1/1/20", None),
            ("POST", "/queryview/execute/view-1", Some(json!({}))),
            ("POST", "/queryview/execute/v2/view-1", Some(json!({}))),
            ("GET", "/queryview/bundle/view-1/id-1", None),
            ("GET", "/queryview/bundle/view-1", None),
            ("POST", "/queryview/bundle/v2/view-1", Some(json!({}))),
            ("GET", "/queryview/excel/view-1", None),
            ("POST", "/queryview/stat", Some(json!({}))),
            ("POST", "/queryview/statement", Some(json!({}))),
            ("POST", "/queryview/table/list/paging/1/20", Some(json!({}))),
            ("GET", "/queryview/table/row/table-1/row-1", None),
            (
                "POST",
                "/queryview/importmodel/list/q-1/m-1",
                Some(json!({})),
            ),
        ]
    }

    // ── 1. 路由可达性 ───────────────────────────────────────────

    #[tokio::test]
    async fn queryview_u4_routes_require_session() {
        let app = crate::router(mock_pool());
        for (method, uri, body) in routes() {
            let (status, _) = request_json(app.clone(), method, uri, body, None).await;
            assert_eq!(
                status,
                StatusCode::UNAUTHORIZED,
                "{method} {uri} 应已注册且先过会话门"
            );
        }
    }

    // ── 2. 参数校验与门禁单元 ────────────────────────────────────

    #[tokio::test]
    async fn queryview_u4_validates_before_db() {
        let app = crate::router(mock_pool());
        let s = session("alice");
        let cases = [
            ("POST", "/queryview/view/list/paging/1/201", Some(json!({}))),
            ("GET", "/queryview/execute/v2/view-1/id-1/1/201", None),
            ("POST", "/queryview/stat", Some(json!([1]))),
            ("POST", "/queryview/execute/view-1", Some(json!("x"))),
            ("POST", "/queryview/stat", Some(json!({"queryFlag": ""}))),
        ];
        for (method, uri, body) in cases {
            let (status, _) = request_json(app.clone(), method, uri, body, Some(s.clone())).await;
            assert_eq!(status, StatusCode::BAD_REQUEST, "{method} {uri}");
        }
        let long_flag = "a".repeat(256);
        let (status, _) = request_json(
            app.clone(),
            "GET",
            &format!("/queryview/table/row/{long_flag}/row-1"),
            None,
            Some(s),
        )
        .await;
        assert_eq!(
            status,
            StatusCode::BAD_REQUEST,
            "超长 flag 应在访问 DB 前拒绝"
        );
    }

    #[tokio::test]
    async fn queryview_u4_owner_gate_semantics() {
        let pool = mock_pool();
        let s = session("alice");

        assert!(matches!(
            u4_require_session(None),
            Err(AppError::Unauthorized)
        ));
        assert!(u4_require_session(Some(Extension(s.clone()))).is_ok());

        // 本人（归一化大小写/空白）直接放行，不依赖 DB。
        assert!(u4_require_owner(&pool, &s, Some("alice")).await.is_ok());
        assert!(u4_require_owner(&pool, &s, Some(" ALICE ")).await.is_ok());
        // 他人 → 403；无归属行在 is_admin fail-closed 下同样 403。
        assert!(matches!(
            u4_require_owner(&pool, &s, Some("bob")).await,
            Err(AppError::Forbidden)
        ));
        assert!(matches!(
            u4_require_owner(&pool, &s, None).await,
            Err(AppError::Forbidden)
        ));
        assert!(matches!(
            u4_require_owner(&pool, &s, Some("  ")).await,
            Err(AppError::Forbidden)
        ));
    }

    #[test]
    fn queryview_u4_segment_and_body_validation() {
        assert_eq!(u4_segment(" view-1 ", "view").unwrap(), "view-1");
        assert!(matches!(
            u4_segment("", "view"),
            Err(AppError::BadRequest(_))
        ));
        assert!(matches!(
            u4_segment("a\nb", "view"),
            Err(AppError::BadRequest(_))
        ));
        assert!(matches!(
            u4_segment(&"a".repeat(256), "view"),
            Err(AppError::BadRequest(_))
        ));

        let body = u4_body_object(json!({"name": "n", "page": 2})).unwrap();
        assert_eq!(
            u4_body_opt_str(&body, "name").unwrap().as_deref(),
            Some("n")
        );
        assert_eq!(u4_body_opt_i64(&body, "page").unwrap(), Some(2));
        assert!(matches!(
            u4_body_opt_i64(&body, "name"),
            Err(AppError::BadRequest(_))
        ));
        assert!(matches!(
            u4_body_object(json!([1])),
            Err(AppError::BadRequest(_))
        ));
    }

    // ── 3. 真库端到端 ───────────────────────────────────────────

    fn contains_id(body: &Value, id: &str) -> bool {
        body.get("data")
            .and_then(|d| d.as_array())
            .map(|rows| {
                rows.iter()
                    .any(|r| r.get("id").and_then(|v| v.as_str()) == Some(id))
            })
            .unwrap_or(false)
    }

    #[tokio::test]
    async fn queryview_view_lifecycle_real_db() {
        if !is_db_available().await {
            eprintln!("skip: PostgreSQL 不可用");
            return;
        }
        let pool = test_pool();
        let client = match pool.get().await {
            Ok(c) => c,
            Err(e) => {
                eprintln!("skip: 连接池不可用 {e}");
                return;
            }
        };
        let table_ready: bool = client
            .query_one(
                "SELECT to_regclass('public.x_query_view') IS NOT NULL AS ok",
                &[],
            )
            .await
            .map(|r| r.get("ok"))
            .unwrap_or(false);
        if !table_ready {
            eprintln!("skip: x_query_view 不存在（迁移未跑）");
            return;
        }
        let id = format!("qvu4-{}", uuid::Uuid::new_v4());
        let flag = format!("qvu4-flag-{}", uuid::Uuid::new_v4());
        let name = "u4 view".to_string();
        let content = r#"{"fields":["title"]}"#.to_string();
        let inserted = client
            .execute(
                "INSERT INTO x_query_view \
                 (id, name, query_type, view_flag, query_flag, creator, content, create_time) \
                 VALUES ($1, $2, 'data', $3, 'qvu4-query', 'alice', $4, NOW())",
                &[&id, &name, &flag, &content],
            )
            .await;
        drop(client);
        if let Err(e) = inserted {
            eprintln!("skip: 夹具写入失败 {e}");
            return;
        }

        let app = crate::router(pool.clone());
        let alice = session("alice");
        let bob = session("bob");
        let (detail_alice, detail_body) = request_json(
            app.clone(),
            "GET",
            &format!("/queryview/view/{id}"),
            None,
            Some(alice.clone()),
        )
        .await;
        let (detail_bob, _) = request_json(
            app.clone(),
            "GET",
            &format!("/queryview/view/{id}"),
            None,
            Some(bob.clone()),
        )
        .await;
        let (execute_alice, execute_body) = request_json(
            app.clone(),
            "GET",
            &format!("/queryview/execute/{flag}/{id}"),
            None,
            Some(alice.clone()),
        )
        .await;
        let (list_alice, list_alice_body) = request_json(
            app.clone(),
            "GET",
            "/queryview/list",
            None,
            Some(alice.clone()),
        )
        .await;
        let (list_bob, list_bob_body) =
            request_json(app.clone(), "GET", "/queryview/list", None, Some(bob)).await;

        // 先清理夹具，再断言，失败时也不留脏数据。
        if let Ok(c) = pool.get().await {
            let _ = c
                .execute("DELETE FROM x_query_view WHERE id = $1", &[&id])
                .await;
        }

        assert_eq!(detail_alice, StatusCode::OK);
        assert_eq!(detail_body.unwrap()["data"]["id"], id);
        assert_eq!(detail_bob, StatusCode::FORBIDDEN, "非属主读详情应 403");
        assert_eq!(execute_alice, StatusCode::OK);
        assert_eq!(execute_body.unwrap()["data"]["id"], id);
        assert_eq!(list_alice, StatusCode::OK);
        assert!(
            contains_id(&list_alice_body.unwrap(), &id),
            "属主列表应包含夹具"
        );
        assert_eq!(list_bob, StatusCode::OK);
        assert!(
            !contains_id(&list_bob_body.unwrap(), &id),
            "非属主列表不应包含夹具"
        );
    }
}
