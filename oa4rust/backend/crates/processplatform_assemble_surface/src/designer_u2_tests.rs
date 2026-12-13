// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! designer_u2 端点测试（三层，与 tests_u2.rs 同构）：
//!   1. 路由可达性：无会话 → 401（证明路由已注册且动词正确，≠404/405）。
//!   2. 参数校验与归属门：分页越界 / 超长段在访问 DB 前 → 400；
//!      读归属档的本人、归一化、他人、空归属语义。
//!   3. 真库端到端：is_db_available 守卫，列表共享可见、详情属主 200 /
//!      非属主 403 / 不存在 404 / 软删后列表不可见且详情 404，并清理夹具。

#[cfg(test)]
#[allow(clippy::module_inception)]
mod designer_u2_tests {
    use crate::designer_u2::u4_require_process_owner;
    use axum::body::Body;
    use axum::http::{Request, StatusCode};
    use serde_json::Value;
    use shared::error::AppError;
    use shared::session::Session;
    use shared::testing::{is_db_available, mock_pool, test_pool, test_session};
    use tower::ServiceExt;

    fn session(person: &str) -> Session {
        test_session(person)
    }

    async fn request(
        app: axum::Router,
        uri: &str,
        session: Option<Session>,
    ) -> (StatusCode, Option<Value>) {
        let mut builder = Request::builder().method("GET").uri(uri);
        if let Some(s) = session {
            builder = builder.extension(s);
        }
        let resp = app
            .oneshot(builder.body(Body::empty()).unwrap())
            .await
            .unwrap();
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

    const ROUTES: [&str; 2] = [
        "/processplatform/assemble/designer/list/all",
        "/processplatform/assemble/designer/get/p-1",
    ];

    #[tokio::test]
    async fn designer_u2_routes_require_session() {
        let app = crate::router(mock_pool());
        for uri in ROUTES {
            let (status, _) = request(app.clone(), uri, None).await;
            assert_eq!(status, StatusCode::UNAUTHORIZED, "{uri} 应先过会话门");
        }
    }

    #[tokio::test]
    async fn designer_u2_validates_before_db() {
        let app = crate::router(mock_pool());
        let long = "x".repeat(201);
        let cases = [
            "/processplatform/assemble/designer/list/all?size=201".to_string(),
            format!("/processplatform/assemble/designer/list/{long}"),
            format!("/processplatform/assemble/designer/get/{long}"),
        ];
        for uri in cases {
            let (status, _) = request(app.clone(), &uri, Some(session("alice"))).await;
            assert_eq!(status, StatusCode::BAD_REQUEST, "{uri} 应在访问 DB 前 400");
        }
    }

    #[tokio::test]
    async fn designer_u2_with_session_reaches_db() {
        let app = crate::router(mock_pool());
        for uri in ROUTES {
            let (status, _) = request(app.clone(), uri, Some(session("alice"))).await;
            assert_eq!(
                status,
                StatusCode::SERVICE_UNAVAILABLE,
                "{uri} 过门后应到达 DB 访问（mock pool → 503，而非 404）"
            );
        }
    }

    #[tokio::test]
    async fn designer_u2_owner_gate_semantics() {
        let pool = mock_pool();
        let s = session("alice");
        assert!(
            u4_require_process_owner(&pool, &s, Some("Alice"))
                .await
                .is_ok(),
            "本人（大小写归一）应放行"
        );
        assert!(matches!(
            u4_require_process_owner(&pool, &s, Some("bob")).await,
            Err(AppError::Forbidden)
        ));
        assert!(matches!(
            u4_require_process_owner(&pool, &s, None).await,
            Err(AppError::Forbidden)
        ));
        assert!(matches!(
            u4_require_process_owner(&pool, &s, Some("  ")).await,
            Err(AppError::Forbidden)
        ));
    }

    #[tokio::test]
    async fn designer_u2_real_db_lifecycle() {
        if !is_db_available().await {
            return;
        }
        let id = "t12-designer-u2-flow";
        let cleanup = |client: deadpool_postgres::Client| async move {
            client
                .execute("DELETE FROM x_process_definition WHERE id = $1", &[&id])
                .await
                .unwrap();
        };
        let pool = test_pool();
        let client = pool.get().await.unwrap();
        client
            .execute("DELETE FROM x_process_definition WHERE id = $1", &[&id])
            .await
            .unwrap();
        client
            .execute(
                "INSERT INTO x_process_definition \
                 (id, name, category, process_definition, version, creator, status) \
                 VALUES ($1, $2, $3, $4, $5, $6, $7)",
                &[
                    &id,
                    &"T12 流程",
                    &"t12-u2",
                    &r#"{"begin":{"form":"form-t12"},"manualList":[]}"#.to_string(),
                    &1i32,
                    &"alice",
                    &"published",
                ],
            )
            .await
            .unwrap();
        drop(client);

        let app = crate::router(test_pool());
        let (status, body) = request(
            app.clone(),
            "/processplatform/assemble/designer/list/all",
            Some(session("alice")),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        let rows = body
            .as_ref()
            .and_then(|b| b.get("data"))
            .and_then(|d| d.as_array())
            .expect("列表应返回 data 数组");
        assert!(
            rows.iter()
                .any(|r| r.get("id").and_then(|v| v.as_str()) == Some(id)),
            "list/all 必须包含夹具流程"
        );

        // 列表是发起流程的共享目录：非属主也能看到。
        let (status, _) = request(
            app.clone(),
            "/processplatform/assemble/designer/list/all",
            Some(session("t12-bob-nonadmin")),
        )
        .await;
        assert_eq!(status, StatusCode::OK);

        let detail = format!("/processplatform/assemble/designer/get/{id}");
        let (status, body) = request(app.clone(), &detail, Some(session("alice"))).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(
            body.as_ref()
                .and_then(|b| b.pointer("/data/processDefinition/begin/form"))
                .and_then(|v| v.as_str()),
            Some("form-t12"),
            "详情必须解析 process_definition JSON"
        );

        let (status, _) = request(app.clone(), &detail, Some(session("t12-bob-nonadmin"))).await;
        assert_eq!(status, StatusCode::FORBIDDEN, "非属主读详情应 403");

        let (status, _) = request(
            app.clone(),
            "/processplatform/assemble/designer/get/t12-no-such-flow",
            Some(session("alice")),
        )
        .await;
        assert_eq!(status, StatusCode::NOT_FOUND);

        // 软删后：列表不可见、详情 404。
        let client = test_pool().get().await.unwrap();
        client
            .execute(
                "UPDATE x_process_definition SET deleted_at = NOW() WHERE id = $1",
                &[&id],
            )
            .await
            .unwrap();
        drop(client);
        let (status, body) = request(
            app.clone(),
            "/processplatform/assemble/designer/list/all",
            Some(session("alice")),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert!(
            !body
                .as_ref()
                .and_then(|b| b.get("data"))
                .and_then(|d| d.as_array())
                .map(|rows| rows
                    .iter()
                    .any(|r| r.get("id").and_then(|v| v.as_str()) == Some(id)))
                .unwrap_or(false),
            "软删流程不得出现在列表"
        );
        let (status, _) = request(app, &detail, Some(session("alice"))).await;
        assert_eq!(status, StatusCode::NOT_FOUND);

        let client = test_pool().get().await.unwrap();
        cleanup(client).await;
    }
}
